package ir.hamgam;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.telephony.SmsManager;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Static callbacks the Rust core invokes (on its own threads). Each returns
 * null on success or a short error code. Keep signatures in sync with
 * crates/phone-core/src/android.rs.
 */
public final class Bridge {
    private Bridge() {}

    private static final AtomicInteger seq = new AtomicInteger();
    private static final LinkedList<String[]> recentFromLaptop = new LinkedList<>();
    static volatile Runnable uiListener;

    public static String sendSms(String addr, String body, int sim) {
        Context c = App.get();
        if (!Perms.sms(c)) return "no_permission";
        SmsManager sm = null;
        try {
            int sub = sim > 0 ? sim : SmsManager.getDefaultSmsSubscriptionId();
            if (android.os.Build.VERSION.SDK_INT >= 31) {
                sm = c.getSystemService(SmsManager.class);
                if (sm != null && sub != -1) sm = sm.createForSubscriptionId(sub);
            } else if (sub != -1) {
                sm = SmsManager.getSmsManagerForSubscriptionId(sub);
            }
        } catch (Exception ignored) {
        }
        if (sm == null) sm = SmsManager.getDefault();
        ArrayList<String> parts = sm.divideMessage(body);
        if (parts == null || parts.isEmpty()) return "empty";

        String action = "ir.hamgam.SMS_SENT." + seq.incrementAndGet();
        CountDownLatch latch = new CountDownLatch(parts.size());
        AtomicReference<String> err = new AtomicReference<>(null);
        BroadcastReceiver r = new BroadcastReceiver() {
            @Override
            public void onReceive(Context ctx, Intent i) {
                int code = getResultCode();
                if (code != Activity.RESULT_OK) err.compareAndSet(null, errName(code));
                latch.countDown();
            }
        };
        if (android.os.Build.VERSION.SDK_INT >= 33) c.registerReceiver(r, new IntentFilter(action), Context.RECEIVER_NOT_EXPORTED);
        else c.registerReceiver(r, new IntentFilter(action));
        ArrayList<PendingIntent> sent = new ArrayList<>();
        for (int i = 0; i < parts.size(); i++) {
            Intent it = new Intent(action).setPackage(c.getPackageName());
            sent.add(PendingIntent.getBroadcast(c, seq.incrementAndGet(), it, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_ONE_SHOT));
        }
        remember(addr, body);
        try {
            sm.sendMultipartTextMessage(addr, null, parts, sent, null);
            if (!latch.await(60, TimeUnit.SECONDS)) return "timeout";
            return err.get();
        } catch (Exception e) {
            return "send_failed";
        } finally {
            try { c.unregisterReceiver(r); } catch (Exception ignored) {}
        }
    }

    private static String errName(int code) {
        switch (code) {
            case SmsManager.RESULT_ERROR_NO_SERVICE: return "no_service";
            case SmsManager.RESULT_ERROR_RADIO_OFF: return "radio_off";
            case SmsManager.RESULT_ERROR_NULL_PDU: return "null_pdu";
            default: return "error_" + code;
        }
    }

    private static synchronized void remember(String addr, String body) {
        recentFromLaptop.add(new String[]{digits(addr), body, String.valueOf(System.currentTimeMillis())});
        while (recentFromLaptop.size() > 20) recentFromLaptop.removeFirst();
    }

    /** True for a "sent" row that the laptop itself just sent (so it is not echoed back). */
    static synchronized boolean wasSentByLaptop(String addr, String body) {
        long now = System.currentTimeMillis();
        String d = digits(addr);
        for (Iterator<String[]> it = recentFromLaptop.iterator(); it.hasNext(); ) {
            String[] e = it.next();
            if (now - Long.parseLong(e[2]) > 5 * 60_000) { it.remove(); continue; }
            if (e[0].endsWith(last10(d)) && e[1].equals(body)) { it.remove(); return true; }
        }
        return false;
    }

    private static String digits(String s) {
        StringBuilder b = new StringBuilder();
        for (char ch : s.toCharArray()) if (Character.isDigit(ch)) b.append(Character.getNumericValue(ch));
        return b.length() >= 7 ? b.toString() : s.trim().toLowerCase();
    }

    private static String last10(String d) {
        return d.length() > 10 ? d.substring(d.length() - 10) : d;
    }

    public static String replyNotification(String key, String text) {
        return NotifListener.reply(key, text);
    }

    public static String notificationAction(String key, int idx) {
        return NotifListener.action(key, idx);
    }

    /** Active SIMs: {"items":[{id,slot,name,carrier,color}],"default":subId}. */
    public static String sims() {
        Context c = App.get();
        JSONObject out = new JSONObject();
        JSONArray arr = new JSONArray();
        try {
            out.put("default", Math.max(0, SmsManager.getDefaultSmsSubscriptionId()));
            if (Perms.granted(c, android.Manifest.permission.READ_PHONE_STATE)) {
                android.telephony.SubscriptionManager sm = c.getSystemService(android.telephony.SubscriptionManager.class);
                java.util.List<android.telephony.SubscriptionInfo> list = sm == null ? null : sm.getActiveSubscriptionInfoList();
                if (list != null) {
                    for (android.telephony.SubscriptionInfo i : list) {
                        JSONObject o = new JSONObject();
                        o.put("id", i.getSubscriptionId());
                        o.put("slot", i.getSimSlotIndex());
                        o.put("name", i.getDisplayName() == null ? "" : i.getDisplayName().toString());
                        o.put("carrier", i.getCarrierName() == null ? "" : i.getCarrierName().toString());
                        o.put("color", i.getIconTint() & 0xFFFFFFFFL);
                        arr.put(o);
                    }
                }
            }
            out.put("items", arr);
        } catch (Exception e) {
            try {
                out.put("items", arr);
            } catch (Exception ignored) {
            }
        }
        return out.toString();
    }

    /** Contacts with phone numbers, most contacted first. */
    public static String contacts() {
        Context c = App.get();
        if (!Perms.contacts(c)) return "[]";
        java.util.LinkedHashMap<Long, JSONObject> byId = new java.util.LinkedHashMap<>();
        String[] proj = {
                android.provider.ContactsContract.CommonDataKinds.Phone.CONTACT_ID,
                android.provider.ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME,
                android.provider.ContactsContract.CommonDataKinds.Phone.NUMBER,
                android.provider.ContactsContract.CommonDataKinds.Phone.TYPE,
                android.provider.ContactsContract.CommonDataKinds.Phone.LABEL,
                android.provider.ContactsContract.CommonDataKinds.Phone.STARRED,
                android.provider.ContactsContract.CommonDataKinds.Phone.TIMES_CONTACTED,
        };
        try (android.database.Cursor cur = c.getContentResolver().query(android.provider.ContactsContract.CommonDataKinds.Phone.CONTENT_URI, proj, null, null,
                android.provider.ContactsContract.CommonDataKinds.Phone.DISPLAY_NAME + " COLLATE LOCALIZED ASC")) {
            if (cur == null) return "[]";
            android.content.res.Resources res = c.getResources();
            while (cur.moveToNext() && byId.size() < 5000) {
                long id = cur.getLong(0);
                String num = cur.getString(2);
                if (num == null || num.trim().isEmpty()) continue;
                JSONObject o = byId.get(id);
                if (o == null) {
                    o = new JSONObject();
                    String name = cur.getString(1);
                    o.put("name", name == null ? num : name);
                    o.put("nums", new JSONArray());
                    if (cur.getInt(5) != 0) o.put("starred", true);
                    int times = cur.isNull(6) ? 0 : cur.getInt(6);
                    if (times > 0) o.put("times", times);
                    byId.put(id, o);
                }
                JSONArray nums = o.getJSONArray("nums");
                String clean = num.replaceAll("[\\s-]", "");
                boolean dup = false;
                for (int k = 0; k < nums.length(); k++) {
                    if (nums.getJSONObject(k).optString("num").replaceAll("[\\s-]", "").equals(clean)) dup = true;
                }
                if (dup) continue;
                JSONObject n = new JSONObject();
                n.put("num", num.trim());
                CharSequence label = android.provider.ContactsContract.CommonDataKinds.Phone.getTypeLabel(res, cur.getInt(3), cur.getString(4));
                if (label != null) n.put("label", label.toString());
                nums.put(n);
            }
        } catch (Exception e) {
            return "[]";
        }
        JSONArray arr = new JSONArray();
        for (JSONObject o : byId.values()) arr.put(o);
        return arr.toString();
    }

    public static String mediaCommand(String key, String cmd, long pos) {
        return NotifListener.media(key, cmd, pos);
    }

    public static String dismissNotification(String key) {
        NotifListener.dismiss(key);
        return null;
    }

    public static String querySms(long since, int limit) {
        return SmsStore.query(App.get(), since, limit);
    }

    /** 96 px PNG of an app's launcher icon. */
    public static byte[] appIcon(String pkg) {
        if (Images.owns(pkg)) return Images.bytes(pkg);
        try {
            Drawable d = App.get().getPackageManager().getApplicationIcon(pkg);
            int size = 96;
            Bitmap b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888);
            Canvas cv = new Canvas(b);
            d.setBounds(0, 0, size, size);
            d.draw(cv);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            b.compress(Bitmap.CompressFormat.PNG, 100, out);
            b.recycle();
            return out.toByteArray();
        } catch (Exception e) {
            return null;
        }
    }

    /** Volume state JSON, or null when unavailable. */
    public static String volume() {
        return VolumeWatch.state();
    }

    /** level/mute: -1 = unchanged; ringer: "" = unchanged. */
    public static String setVolume(String stream, int level, int mute, String ringer) {
        return VolumeWatch.set(stream, level, mute, ringer);
    }

    /**
     * Best effort "mark read" for one SMS sender: the provider rows (only a
     * default SMS app may write them since 4.4, so this usually changes
     * nothing) and the SMS app's own "mark as read" notification action.
     */
    public static String smsMarkRead(String addr, String name) {
        boolean ok = SmsStore.markRead(App.get(), addr);
        if (NotifListener.markSmsRead(addr, name)) ok = true;
        return ok ? null : "unsupported";
    }

    public static void stateChanged() {
        VolumeWatch.refresh();
        HamgamService s = HamgamService.instance;
        if (s != null) s.refresh();
        Runnable r = uiListener;
        if (r != null) r.run();
    }
}
