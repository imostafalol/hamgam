package ir.hamgam;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.database.ContentObserver;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.HandlerThread;
import android.provider.Settings;
import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Phone volume for the laptop: reads/sets AudioManager streams and pushes
 * changes. Event-driven and only armed while a laptop is connected: a
 * Settings.System observer plus the volume/ringer broadcasts, debounced so a
 * held volume key sends one update per ~150 ms.
 */
final class VolumeWatch {
    private VolumeWatch() {}

    static final String[] IDS = {"music", "ring", "notif", "alarm", "call"};
    private static final int[] STREAMS = {
            AudioManager.STREAM_MUSIC, AudioManager.STREAM_RING, AudioManager.STREAM_NOTIFICATION,
            AudioManager.STREAM_ALARM, AudioManager.STREAM_VOICE_CALL,
    };
    /** Hidden but long-standing broadcasts (AudioManager.VOLUME_CHANGED_ACTION / STREAM_MUTE_CHANGED_ACTION). */
    private static final String VOLUME_CHANGED = "android.media.VOLUME_CHANGED_ACTION";
    private static final String MUTE_CHANGED = "android.media.STREAM_MUTE_CHANGED_ACTION";
    private static final long DEBOUNCE_MS = 150;

    private static Handler handler;
    private static boolean armed;
    private static ContentObserver observer;
    private static BroadcastReceiver receiver;
    private static String lastSent = "";

    private static final Runnable push = () -> {
        if (!armed) return;
        String s = state();
        if (s != null && !s.equals(lastSent)) {
            lastSent = s;
            Native.volume(s);
        }
    };

    private static final Runnable sync = VolumeWatch::syncArmed;

    private static synchronized Handler handler() {
        if (handler == null) {
            HandlerThread t = new HandlerThread("hamgam-volume");
            t.start();
            handler = new Handler(t.getLooper());
        }
        return handler;
    }

    private static AudioManager audio() {
        Context c = App.get();
        return c == null ? null : (AudioManager) c.getSystemService(Context.AUDIO_SERVICE);
    }

    private static int index(String id) {
        for (int i = 0; i < IDS.length; i++) if (IDS[i].equals(id)) return i;
        return -1;
    }

    /** {"streams":[{id,level,max,muted}],"ringer":"normal|vibrate|silent"} or null. */
    static String state() {
        AudioManager am = audio();
        if (am == null) return null;
        try {
            JSONObject out = new JSONObject();
            JSONArray arr = new JSONArray();
            for (int i = 0; i < IDS.length; i++) {
                JSONObject o = new JSONObject();
                o.put("id", IDS[i]);
                o.put("level", am.getStreamVolume(STREAMS[i]));
                o.put("max", am.getStreamMaxVolume(STREAMS[i]));
                boolean muted = false;
                if (Build.VERSION.SDK_INT >= 23) {
                    try {
                        muted = am.isStreamMute(STREAMS[i]);
                    } catch (Exception ignored) {
                    }
                }
                o.put("muted", muted);
                arr.put(o);
            }
            out.put("streams", arr);
            switch (am.getRingerMode()) {
                case AudioManager.RINGER_MODE_SILENT: out.put("ringer", "silent"); break;
                case AudioManager.RINGER_MODE_VIBRATE: out.put("ringer", "vibrate"); break;
                default: out.put("ringer", "normal");
            }
            return out.toString();
        } catch (Exception e) {
            return null;
        }
    }

    /**
     * level: absolute index or -1; mute: 1/0 or -1; ringer: "" for none.
     * Returns null or an error code. Never shows the phone's volume UI.
     */
    static String set(String stream, int level, int mute, String ringer) {
        AudioManager am = audio();
        if (am == null) return "no_audio";
        try {
            if (stream != null && !stream.isEmpty()) {
                int i = index(stream);
                if (i < 0) return "bad_stream";
                int st = STREAMS[i];
                if (mute == 1) {
                    am.adjustStreamVolume(st, AudioManager.ADJUST_MUTE, 0);
                } else if (mute == 0) {
                    am.adjustStreamVolume(st, AudioManager.ADJUST_UNMUTE, 0);
                }
                if (level >= 0) {
                    int max = am.getStreamMaxVolume(st);
                    int min = 0;
                    if (Build.VERSION.SDK_INT >= 28) {
                        try {
                            min = am.getStreamMinVolume(st);
                        } catch (Exception ignored) {
                        }
                    }
                    int v = Math.max(min, Math.min(max, level));
                    if (v > 0 && mute != 1 && am.isStreamMute(st)) am.adjustStreamVolume(st, AudioManager.ADJUST_UNMUTE, 0);
                    am.setStreamVolume(st, v, 0);
                }
            }
            if (ringer != null && !ringer.isEmpty()) {
                int mode;
                switch (ringer) {
                    case "normal": mode = AudioManager.RINGER_MODE_NORMAL; break;
                    case "vibrate": mode = AudioManager.RINGER_MODE_VIBRATE; break;
                    case "silent": mode = AudioManager.RINGER_MODE_SILENT; break;
                    default: return "bad_ringer";
                }
                am.setRingerMode(mode);
                if (am.getRingerMode() != mode) return "not_applied";
            }
            return null;
        } catch (SecurityException e) {
            // Changing into/out of Do Not Disturb needs notification policy access.
            return "dnd_access";
        } catch (Exception e) {
            return "failed";
        }
    }

    /** Arm or disarm to match whether any laptop is connected. Safe from any thread. */
    static void refresh() {
        Handler h = handler();
        h.removeCallbacks(sync);
        h.post(sync);
    }

    static void stop() {
        Handler h = handler();
        h.post(() -> disarm());
    }

    private static void syncArmed() {
        boolean want;
        try {
            want = HamgamService.running && Native.connectedCount() > 0;
        } catch (Throwable t) {
            want = false;
        }
        if (want && !armed) arm();
        else if (!want && armed) disarm();
    }

    private static void arm() {
        Context c = App.get();
        if (c == null) return;
        Handler h = handler();
        armed = true;
        lastSent = "";
        observer = new ContentObserver(h) {
            @Override
            public void onChange(boolean selfChange, Uri uri) {
                // Settings.System also carries brightness etc.; react only to
                // volume_* (per output device on newer Android) and ringer keys.
                String k = uri == null ? null : uri.getLastPathSegment();
                if (k == null || k.startsWith("volume") || k.contains("ringer") || k.startsWith("mute")) schedule();
            }
        };
        try {
            c.getContentResolver().registerContentObserver(Settings.System.CONTENT_URI, true, observer);
        } catch (Exception e) {
            observer = null;
        }
        receiver = new BroadcastReceiver() {
            @Override
            public void onReceive(Context ctx, Intent i) {
                schedule();
            }
        };
        IntentFilter f = new IntentFilter();
        f.addAction(VOLUME_CHANGED);
        f.addAction(MUTE_CHANGED);
        f.addAction(AudioManager.RINGER_MODE_CHANGED_ACTION);
        try {
            if (Build.VERSION.SDK_INT >= 33) c.registerReceiver(receiver, f, null, h, Context.RECEIVER_EXPORTED);
            else c.registerReceiver(receiver, f, null, h);
        } catch (Exception e) {
            receiver = null;
        }
        // The session already got the state at connect; this only catches
        // a change that raced the arming.
        schedule();
    }

    private static void disarm() {
        Context c = App.get();
        armed = false;
        Handler h = handler();
        h.removeCallbacks(push);
        if (c == null) return;
        if (observer != null) {
            try { c.getContentResolver().unregisterContentObserver(observer); } catch (Exception ignored) {}
            observer = null;
        }
        if (receiver != null) {
            try { c.unregisterReceiver(receiver); } catch (Exception ignored) {}
            receiver = null;
        }
    }

    private static void schedule() {
        Handler h = handler();
        h.removeCallbacks(push);
        h.postDelayed(push, DEBOUNCE_MS);
    }
}
