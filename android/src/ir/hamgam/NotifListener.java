package ir.hamgam;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.RemoteInput;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.drawable.Icon;
import android.media.MediaMetadata;
import android.media.session.MediaController;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.os.Parcelable;
import android.provider.Telephony;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;
import org.json.JSONArray;
import org.json.JSONObject;

import java.util.concurrent.ConcurrentHashMap;

/**
 * Receives every notification the system posts and forwards a compact JSON
 * copy to the core. Keeps the live StatusBarNotification so a reply from the
 * laptop can fire the original RemoteInput.
 */
public final class NotifListener extends NotificationListenerService {
    private static volatile NotifListener instance;
    private static final ConcurrentHashMap<String, StatusBarNotification> live = new ConcurrentHashMap<>();
    private static final ConcurrentHashMap<String, String> labels = new ConcurrentHashMap<>();
    private static volatile String smsPackage;
    /** MediaSession controllers of live media notifications, by key. */
    private static final ConcurrentHashMap<String, MediaController> media = new ConcurrentHashMap<>();
    private static final ConcurrentHashMap<String, MediaController.Callback> mediaCb = new ConcurrentHashMap<>();
    /** Last media signature pushed per key, to skip no-op callbacks. */
    private static final ConcurrentHashMap<String, String> mediaSig = new ConcurrentHashMap<>();
    /** Rate limit for chatty ongoing updates (downloads): last send per key. */
    private static final ConcurrentHashMap<String, Long> lastSent = new ConcurrentHashMap<>();
    private static final ConcurrentHashMap<String, Runnable> deferred = new ConcurrentHashMap<>();
    private static final long ONGOING_MIN_GAP_MS = 1500;
    private final Handler main = new Handler(Looper.getMainLooper());

    static boolean connected() {
        return instance != null;
    }

    @Override
    public void onListenerConnected() {
        instance = this;
        App.ensureService(this);
        smsPackage = Telephony.Sms.getDefaultSmsPackage(this);
        pushAll();
    }

    @Override
    public void onListenerDisconnected() {
        instance = null;
        live.clear();
        for (String k : media.keySet()) dropMedia(k);
    }

    /** Re-send the full set (after the service or the core restarts). */
    static void pushAllIfConnected() {
        NotifListener l = instance;
        if (l != null) l.pushAll();
    }

    private void pushAll() {
        if (!HamgamService.running) return;
        JSONArray arr = new JSONArray();
        live.clear();
        try {
            StatusBarNotification[] all = getActiveNotifications();
            if (all != null) {
                for (StatusBarNotification sbn : all) {
                    JSONObject j = toJson(sbn);
                    if (j != null) {
                        live.put(sbn.getKey(), sbn);
                        arr.put(j);
                    }
                }
            }
        } catch (Exception ignored) {
        }
        Native.resetNotifications(arr.toString());
    }

    @Override
    public void onNotificationPosted(StatusBarNotification sbn, RankingMap rankingMap) {
        if (!HamgamService.running) {
            App.ensureService(this);
            return; // the service pushes the full set once it is up
        }
        JSONObject j = toJson(sbn);
        if (j == null) return;
        try {
            Ranking r = new Ranking();
            if (rankingMap != null && rankingMap.getRanking(sbn.getKey(), r)) {
                if (r.getImportance() <= NotificationManager.IMPORTANCE_LOW) j.put("silent", true);
            }
        } catch (Exception ignored) {
        }
        final String key = sbn.getKey();
        boolean known = live.containsKey(key);
        live.put(key, sbn);
        if (known && j.optBoolean("ongoing")) {
            try {
                j.put("quiet", true);
            } catch (Exception ignored) {
            }
            // Coalesce rapid progress updates: send at most one per gap,
            // always ending on the latest.
            long now = SystemClock.elapsedRealtime();
            Long last = lastSent.get(key);
            if (last != null && now - last < ONGOING_MIN_GAP_MS) {
                final String payload = j.toString();
                Runnable old = deferred.remove(key);
                if (old != null) main.removeCallbacks(old);
                Runnable r = () -> {
                    deferred.remove(key);
                    if (live.containsKey(key) && HamgamService.running) {
                        lastSent.put(key, SystemClock.elapsedRealtime());
                        Native.postNotification(payload);
                    }
                };
                deferred.put(key, r);
                main.postDelayed(r, ONGOING_MIN_GAP_MS - (now - last));
                return;
            }
            lastSent.put(key, now);
        } else {
            lastSent.put(key, SystemClock.elapsedRealtime());
        }
        Native.postNotification(j.toString());
    }

    @Override
    public void onNotificationRemoved(StatusBarNotification sbn) {
        String key = sbn.getKey();
        Runnable r = deferred.remove(key);
        if (r != null) main.removeCallbacks(r);
        lastSent.remove(key);
        dropMedia(key);
        if (live.remove(key) != null && HamgamService.running) {
            Native.removeNotification(key);
        }
    }

    // ---------- media sessions ----------

    private void watchMedia(final String key, MediaSession.Token token) {
        MediaController c = media.get(key);
        if (c != null && c.getSessionToken().equals(token)) return;
        dropMedia(key);
        try {
            c = new MediaController(this, token);
        } catch (Exception e) {
            return;
        }
        MediaController.Callback cb = new MediaController.Callback() {
            @Override
            public void onPlaybackStateChanged(PlaybackState state) {
                repush(key);
            }

            @Override
            public void onMetadataChanged(MediaMetadata metadata) {
                repush(key);
            }

            @Override
            public void onSessionDestroyed() {
                dropMedia(key);
            }
        };
        c.registerCallback(cb, main);
        media.put(key, c);
        mediaCb.put(key, cb);
    }

    private static void dropMedia(String key) {
        MediaController c = media.remove(key);
        MediaController.Callback cb = mediaCb.remove(key);
        mediaSig.remove(key);
        mediaSig.remove(key + "#pos");
        if (c != null && cb != null) {
            try {
                c.unregisterCallback(cb);
            } catch (Exception ignored) {
            }
        }
    }

    /** Playback changed: resend the notification quietly, only on a real change. */
    private void repush(String key) {
        StatusBarNotification sbn = live.get(key);
        MediaController c = media.get(key);
        if (sbn == null || c == null || !HamgamService.running) return;
        // Players tick every second; the laptop extrapolates position, so
        // only a state/track/capability change or a real seek goes out. The
        // check reads the controller only: no images, no JSON.
        PlaybackState st = c.getPlaybackState();
        MediaMetadata md = c.getMetadata();
        int state = st == null ? -1 : st.getState();
        long acts = st == null ? 0 : st.getActions();
        String sig = state + "|" + acts + "|" + (md == null ? "" : str(md.getText(MediaMetadata.METADATA_KEY_TITLE)) + "|"
                + str(md.getText(MediaMetadata.METADATA_KEY_ARTIST)) + "|" + md.getLong(MediaMetadata.METADATA_KEY_DURATION)
                + "|" + System.identityHashCode(md));
        long now = SystemClock.elapsedRealtime();
        long pos = 0;
        float speed = 0f;
        if (st != null) {
            speed = state == PlaybackState.STATE_PLAYING ? (st.getPlaybackSpeed() == 0 ? 1f : st.getPlaybackSpeed()) : 0f;
            pos = st.getPosition() + (st.getLastPositionUpdateTime() > 0 ? (long) ((now - st.getLastPositionUpdateTime()) * speed) : 0);
        }
        if (sig.equals(mediaSig.get(key))) {
            String p = mediaSig.get(key + "#pos");
            if (p != null) {
                String[] a = p.split(",");
                try {
                    long guess = Long.parseLong(a[0]) + (long) ((now - Long.parseLong(a[1])) * Float.parseFloat(a[2]));
                    if (Math.abs(guess - pos) < 2500) return;
                } catch (Exception ignored) {
                }
            }
        }
        mediaSig.put(key, sig);
        mediaSig.put(key + "#pos", pos + "," + now + "," + speed);
        JSONObject j = toJson(sbn);
        if (j == null) return;
        try {
            j.put("quiet", true);
        } catch (Exception ignored) {
        }
        Native.postNotification(j.toString());
    }

    private static JSONObject mediaJson(MediaController c, String title, String text) throws Exception {
        JSONObject o = new JSONObject();
        MediaMetadata md = c.getMetadata();
        PlaybackState st = c.getPlaybackState();
        String t = title, a = text, al = "";
        long dur = 0;
        String art = "";
        if (md != null) {
            String mt = str(md.getText(MediaMetadata.METADATA_KEY_TITLE));
            if (!mt.isEmpty()) t = mt;
            String ma = str(md.getText(MediaMetadata.METADATA_KEY_ARTIST));
            if (ma.isEmpty()) ma = str(md.getText(MediaMetadata.METADATA_KEY_ALBUM_ARTIST));
            if (!ma.isEmpty()) a = ma;
            al = str(md.getText(MediaMetadata.METADATA_KEY_ALBUM));
            dur = Math.max(0, md.getLong(MediaMetadata.METADATA_KEY_DURATION));
            Bitmap b = md.getBitmap(MediaMetadata.METADATA_KEY_ART);
            if (b == null) b = md.getBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART);
            if (b == null) b = md.getBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON);
            if (b != null) art = Images.put(b, 512);
        }
        o.put("title", clip(t, 300));
        o.put("artist", clip(a, 300));
        o.put("album", clip(al, 300));
        if (!art.isEmpty()) o.put("art", art);
        String state = "none";
        long pos = 0;
        float speed = 1f;
        long acts = 0;
        if (st != null) {
            switch (st.getState()) {
                case PlaybackState.STATE_PLAYING: state = "playing"; break;
                case PlaybackState.STATE_BUFFERING:
                case PlaybackState.STATE_CONNECTING: state = "buffering"; break;
                case PlaybackState.STATE_STOPPED:
                case PlaybackState.STATE_NONE: state = "stopped"; break;
                default: state = "paused";
            }
            speed = st.getPlaybackSpeed() == 0 ? 1f : st.getPlaybackSpeed();
            pos = st.getPosition();
            if (st.getState() == PlaybackState.STATE_PLAYING && st.getLastPositionUpdateTime() > 0) {
                pos += (long) ((SystemClock.elapsedRealtime() - st.getLastPositionUpdateTime()) * speed);
            }
            if (dur > 0) pos = Math.min(pos, dur);
            acts = st.getActions();
        }
        o.put("state", state);
        o.put("pos", Math.max(0, pos));
        o.put("dur", dur);
        o.put("speed", speed);
        o.put("next", (acts & PlaybackState.ACTION_SKIP_TO_NEXT) != 0);
        o.put("prev", (acts & PlaybackState.ACTION_SKIP_TO_PREVIOUS) != 0);
        o.put("seek", (acts & PlaybackState.ACTION_SEEK_TO) != 0 && dur > 0);
        return o;
    }

    /** Active media session of a package, via the listener's access. */
    private MediaSession.Token sessionFor(String pkg) {
        try {
            android.media.session.MediaSessionManager m = getSystemService(android.media.session.MediaSessionManager.class);
            if (m == null) return null;
            for (MediaController c : m.getActiveSessions(new android.content.ComponentName(this, NotifListener.class))) {
                if (pkg.equals(c.getPackageName())) return c.getSessionToken();
            }
        } catch (Exception ignored) {
        }
        return null;
    }

    /** Two or more transport-looking action labels (play/pause/next/previous). */
    private static boolean looksLikePlayer(Notification n) {
        if (n.actions == null || n.actions.length < 2) return false;
        int hits = 0;
        for (Notification.Action a : n.actions) {
            if (a == null || a.title == null) continue;
            String t = a.title.toString().toLowerCase(java.util.Locale.ROOT);
            if (t.contains("play") || t.contains("pause") || t.contains("next") || t.contains("prev") || t.contains("skip")
                    || t.contains("پخش") || t.contains("توقف") || t.contains("بعدی") || t.contains("قبلی")) hits++;
        }
        return hits >= 2;
    }

    static String media(String key, String cmd, long pos) {
        MediaController c = media.get(key);
        if (c == null) {
            StatusBarNotification sbn = live.get(key);
            NotifListener l = instance;
            if (sbn == null || l == null) return "gone";
            Object tok = sbn.getNotification().extras.getParcelable(Notification.EXTRA_MEDIA_SESSION);
            if (!(tok instanceof MediaSession.Token)) tok = l.sessionFor(sbn.getPackageName());
            if (!(tok instanceof MediaSession.Token)) return "no_media";
            try {
                c = new MediaController(l, (MediaSession.Token) tok);
            } catch (Exception e) {
                return "no_media";
            }
        }
        MediaController.TransportControls tc = c.getTransportControls();
        try {
            switch (cmd) {
                case "play": tc.play(); break;
                case "pause": tc.pause(); break;
                case "toggle": {
                    PlaybackState st = c.getPlaybackState();
                    if (st != null && st.getState() == PlaybackState.STATE_PLAYING) tc.pause();
                    else tc.play();
                    break;
                }
                case "next": tc.skipToNext(); break;
                case "prev": tc.skipToPrevious(); break;
                case "seek": tc.seekTo(Math.max(0, pos)); break;
                case "stop": tc.stop(); break;
                default: return "bad_cmd";
            }
            return null;
        } catch (Exception e) {
            return "failed";
        }
    }

    /** Null when this notification should not be mirrored. */
    private JSONObject toJson(StatusBarNotification sbn) {
        String pkg = sbn.getPackageName();
        Notification n = sbn.getNotification();
        if (pkg.equals(getPackageName())) return null;
        // SMS is mirrored straight from the radio; skip the SMS app's copy.
        if (pkg.equals(smsPackage)) return null;
        if ((n.flags & Notification.FLAG_GROUP_SUMMARY) != 0) return null;
        boolean ongoing = (n.flags & Notification.FLAG_ONGOING_EVENT) != 0 || (n.flags & Notification.FLAG_FOREGROUND_SERVICE) != 0;
        Bundle ex = n.extras;
        if (ex == null) ex = new Bundle();
        Object tok = ex.getParcelable(Notification.EXTRA_MEDIA_SESSION);
        MediaSession.Token token = tok instanceof MediaSession.Token ? (MediaSession.Token) tok : null;
        String template = ex.getString(Notification.EXTRA_TEMPLATE, "");
        // Players with custom-layout notifications carry no token: find the
        // app's active session instead (only for player-looking ones).
        if (token == null && (template.contains("MediaStyle") || Notification.CATEGORY_TRANSPORT.equals(n.category) || looksLikePlayer(n))) token = sessionFor(pkg);
        int pmax = ex.getInt(Notification.EXTRA_PROGRESS_MAX, 0);
        boolean pind = ex.getBoolean(Notification.EXTRA_PROGRESS_INDETERMINATE, false);
        String style;
        if (token != null || template.contains("MediaStyle") || looksLikePlayer(n)) style = "media";
        else if (Notification.CATEGORY_CALL.equals(n.category) || template.contains("CallStyle")) style = "call";
        else if (template.contains("MessagingStyle")) style = "messaging";
        else if (template.contains("BigPictureStyle")) style = "bigpicture";
        else if (pmax > 0 || pind) style = "progress";
        else if (template.contains("InboxStyle")) style = "inbox";
        else if (template.contains("BigTextStyle")) style = "bigtext";
        else style = "";
        // Ongoing system/service chatter ("X is running") is noise; keep the
        // ongoing ones that carry something to see or control.
        if (ongoing && style.isEmpty()) return null;
        String title = str(ex.getCharSequence(Notification.EXTRA_TITLE));
        String text = str(ex.getCharSequence(Notification.EXTRA_TEXT));
        String big = str(ex.getCharSequence(Notification.EXTRA_BIG_TEXT));
        CharSequence[] lines = ex.getCharSequenceArray(Notification.EXTRA_TEXT_LINES);
        if (big.isEmpty() && lines != null && lines.length > 0) {
            StringBuilder b = new StringBuilder();
            for (CharSequence l : lines) {
                if (b.length() > 0) b.append('\n');
                b.append(l);
            }
            big = b.toString();
        }
        if (title.isEmpty() && text.isEmpty() && big.isEmpty() && token == null) return null;
        try {
            JSONObject j = new JSONObject();
            j.put("key", sbn.getKey());
            j.put("pkg", pkg);
            j.put("app", label(pkg));
            j.put("title", clip(title, 300));
            j.put("text", clip(text, 2000));
            if (!big.isEmpty() && !big.equals(text)) j.put("big", clip(big, 4000));
            String sub = str(ex.getCharSequence(Notification.EXTRA_SUB_TEXT));
            if (!sub.isEmpty()) j.put("sub", clip(sub, 200));
            String conv = str(ex.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE));
            if (!conv.isEmpty()) j.put("conv", clip(conv, 200));
            j.put("time", n.when > 0 ? n.when : sbn.getPostTime());
            j.put("ongoing", ongoing);
            j.put("clearable", sbn.isClearable());
            j.put("icon", pkg);
            if (!style.isEmpty()) j.put("style", style);
            if (n.category != null) j.put("category", n.category);
            if (n.color != Notification.COLOR_DEFAULT && n.color != 0) j.put("color", n.color & 0xFFFFFFFFL);
            String large = "";
            Icon li = n.getLargeIcon();
            if (li != null) large = Images.put(this, li, 160, false);
            if (large.isEmpty()) {
                Object lb = ex.getParcelable(Notification.EXTRA_LARGE_ICON);
                if (lb instanceof Bitmap) large = Images.put((Bitmap) lb, 160);
            }
            if (!large.isEmpty()) j.put("large", large);
            if ("bigpicture".equals(style)) {
                String pic = "";
                Object pb = ex.getParcelable(Notification.EXTRA_PICTURE);
                if (pb instanceof Bitmap) pic = Images.put((Bitmap) pb, 720);
                if (pic.isEmpty() && Build.VERSION.SDK_INT >= 31) {
                    Object pi = ex.getParcelable(Notification.EXTRA_PICTURE_ICON);
                    if (pi instanceof Icon) pic = Images.put(this, (Icon) pi, 720, false);
                }
                if (!pic.isEmpty()) j.put("picture", pic);
            }
            if (pmax > 0 || pind) {
                JSONObject pr = new JSONObject();
                pr.put("max", pmax);
                pr.put("cur", ex.getInt(Notification.EXTRA_PROGRESS, 0));
                pr.put("ind", pind);
                j.put("progress", pr);
            }
            if (token != null) {
                watchMedia(sbn.getKey(), token);
                MediaController mc = media.get(sbn.getKey());
                if (mc != null) j.put("media", mediaJson(mc, title, text));
                if (title.isEmpty() && mc != null) j.put("title", clip(j.getJSONObject("media").optString("title"), 300));
            }

            JSONArray actions = new JSONArray();
            if (n.actions != null) {
                for (int i = 0; i < n.actions.length; i++) {
                    Notification.Action a = n.actions[i];
                    if (a == null) continue;
                    RemoteInput[] ri = a.getRemoteInputs();
                    if (ri != null && ri.length > 0 && freeForm(ri)) {
                        if (!j.has("reply")) {
                            j.put("reply", true);
                            j.put("reply_label", str(a.title));
                        }
                    } else if (a.actionIntent != null) {
                        JSONObject o = new JSONObject();
                        o.put("idx", i);
                        o.put("title", clip(str(a.title), 60));
                        String ic = Images.put(pkgContext(pkg), a.getIcon(), 48, true);
                        if (!ic.isEmpty()) o.put("icon", ic);
                        if (Build.VERSION.SDK_INT >= 28 && a.getSemanticAction() > 0) o.put("sem", a.getSemanticAction());
                        if (o.optString("title").isEmpty() && ic.isEmpty()) continue;
                        actions.put(o);
                    }
                }
            }
            if (actions.length() > 0) j.put("actions", actions);

            Parcelable[] msgs = ex.getParcelableArray(Notification.EXTRA_MESSAGES);
            if (msgs != null && msgs.length > 0) {
                JSONArray arr = new JSONArray();
                int start = Math.max(0, msgs.length - 15);
                for (int i = start; i < msgs.length; i++) {
                    if (!(msgs[i] instanceof Bundle)) continue;
                    Bundle m = (Bundle) msgs[i];
                    JSONObject o = new JSONObject();
                    o.put("text", clip(str(m.getCharSequence("text")), 2000));
                    o.put("time", m.getLong("time"));
                    CharSequence sender = m.getCharSequence("sender");
                    if (sender == null && android.os.Build.VERSION.SDK_INT >= 28) {
                        Object p = m.getParcelable("sender_person");
                        if (p instanceof android.app.Person) sender = ((android.app.Person) p).getName();
                    }
                    o.put("from", str(sender));
                    arr.put(o);
                }
                if (arr.length() > 0) j.put("messages", arr);
            }
            return j;
        } catch (Exception e) {
            return null;
        }
    }

    private static boolean freeForm(RemoteInput[] ri) {
        for (RemoteInput r : ri) if (r.getAllowFreeFormInput()) return true;
        return false;
    }

    private final ConcurrentHashMap<String, android.content.Context> pkgCtx = new ConcurrentHashMap<>();

    /** Context of the posting app, so its resource icons resolve. */
    private android.content.Context pkgContext(String pkg) {
        android.content.Context c = pkgCtx.get(pkg);
        if (c != null) return c;
        try {
            c = createPackageContext(pkg, 0);
        } catch (Exception e) {
            c = this;
        }
        pkgCtx.put(pkg, c);
        return c;
    }

    private String label(String pkg) {
        String l = labels.get(pkg);
        if (l != null) return l;
        try {
            PackageManager pm = getPackageManager();
            ApplicationInfo ai = pm.getApplicationInfo(pkg, 0);
            l = pm.getApplicationLabel(ai).toString();
        } catch (Exception e) {
            l = pkg;
        }
        labels.put(pkg, l);
        return l;
    }

    // ---------- actions from the laptop (called on a core thread) ----------

    static String reply(String key, String text) {
        StatusBarNotification sbn = live.get(key);
        NotifListener l = instance;
        if (sbn == null || l == null) return "gone";
        Notification.Action[] acts = sbn.getNotification().actions;
        if (acts == null) return "no_reply";
        for (Notification.Action a : acts) {
            RemoteInput[] ri = a == null ? null : a.getRemoteInputs();
            if (ri == null || ri.length == 0 || !freeForm(ri)) continue;
            Intent intent = new Intent();
            Bundle results = new Bundle();
            for (RemoteInput r : ri) results.putCharSequence(r.getResultKey(), text);
            RemoteInput.addResultsToIntent(ri, intent, results);
            try {
                a.actionIntent.send(l, 0, intent);
                return null;
            } catch (PendingIntent.CanceledException e) {
                return "canceled";
            }
        }
        return "no_reply";
    }

    static String action(String key, int idx) {
        StatusBarNotification sbn = live.get(key);
        NotifListener l = instance;
        if (sbn == null || l == null) return "gone";
        Notification.Action[] acts = sbn.getNotification().actions;
        if (acts == null || idx < 0 || idx >= acts.length || acts[idx] == null) return "no_action";
        try {
            acts[idx].actionIntent.send();
            return null;
        } catch (PendingIntent.CanceledException e) {
            return "canceled";
        }
    }

    /**
     * Fire the default SMS app's own "mark as read" action on its
     * notification for this sender (semantic action 2 on API 28+, else a
     * title match). True when an action was sent.
     */
    static boolean markSmsRead(String addr, String name) {
        NotifListener l = instance;
        if (l == null) return false;
        String pkg = Telephony.Sms.getDefaultSmsPackage(l);
        if (pkg == null) pkg = smsPackage;
        if (pkg == null) return false;
        smsPackage = pkg;
        String want = SmsStore.key(addr);
        String nm = name == null ? "" : name.trim();
        boolean sent = false;
        StatusBarNotification[] all;
        try {
            all = l.getActiveNotifications();
        } catch (Exception e) {
            return false;
        }
        if (all == null) return false;
        for (StatusBarNotification sbn : all) {
            if (!pkg.equals(sbn.getPackageName())) continue;
            Notification n = sbn.getNotification();
            if (n == null || n.actions == null || (n.flags & Notification.FLAG_GROUP_SUMMARY) != 0) continue;
            Bundle ex = n.extras;
            String title = ex == null ? "" : str(ex.getCharSequence(Notification.EXTRA_TITLE));
            String conv = ex == null ? "" : str(ex.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE));
            boolean match = false;
            for (String t : new String[]{title, conv}) {
                if (t.isEmpty()) continue;
                if (!nm.isEmpty() && (t.equals(nm) || t.contains(nm))) match = true;
                else if (!want.isEmpty() && want.equals(SmsStore.key(t))) match = true;
            }
            if (!match) continue;
            Notification.Action pick = null;
            for (Notification.Action a : n.actions) {
                if (a == null || a.actionIntent == null) continue;
                if (Build.VERSION.SDK_INT >= 28 && a.getSemanticAction() == Notification.Action.SEMANTIC_ACTION_MARK_AS_READ) { pick = a; break; }
                if (pick == null && looksLikeMarkRead(str(a.title))) pick = a;
            }
            if (pick == null) continue;
            try {
                pick.actionIntent.send();
                sent = true;
            } catch (Exception ignored) {
            }
        }
        return sent;
    }

    private static boolean looksLikeMarkRead(String t) {
        String s = t.toLowerCase();
        if (s.contains("unread") || s.contains("نشده") || s.contains("نخوانده")) return false;
        return s.contains("mark as read") || s.contains("mark read") || s.equals("read") || s.contains("خوانده") || s.contains("خواندم");
    }

    static void dismiss(String key) {
        NotifListener l = instance;
        if (l != null) {
            try {
                l.cancelNotification(key);
            } catch (Exception ignored) {
            }
        }
    }

    private static String str(CharSequence c) {
        return c == null ? "" : c.toString().trim();
    }

    private static String clip(String s, int max) {
        return s.length() <= max ? s : s.substring(0, max) + "…";
    }
}
