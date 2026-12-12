package ir.hamgam;

import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.ContactsContract;
import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ConcurrentHashMap;

/** Reads the SMS provider and resolves contact names. */
final class SmsStore {
    private SmsStore() {}

    private static final Uri SMS = Uri.parse("content://sms");
    private static final String[] COLS_BASE = {"_id", "thread_id", "address", "body", "date", "type"};
    private static final String[] COLS_SUB = {"_id", "thread_id", "address", "body", "date", "type", "sub_id"};
    private static volatile String[] cols;

    /** Columns to read: with the SIM's sub_id when this phone's provider has it. */
    private static String[] cols(Context c) {
        String[] k = cols;
        if (k != null) return k;
        k = COLS_BASE;
        try (Cursor cur = c.getContentResolver().query(SMS, COLS_SUB, null, null, "_id DESC LIMIT 1")) {
            if (cur != null) k = COLS_SUB;
        } catch (Exception ignored) {
        }
        cols = k;
        return k;
    }
    private static final int TYPE_INBOX = 1, TYPE_SENT = 2;
    private static final ConcurrentHashMap<String, String> names = new ConcurrentHashMap<>();

    static String query(Context c, long since, int limit) {
        JSONArray out = new JSONArray();
        if (!Perms.sms(c)) return out.toString();
        String sel = "date > ? AND (type = " + TYPE_INBOX + " OR type = " + TYPE_SENT + ")";
        String[] args = {String.valueOf(since)};
        Cursor cur = null;
        try {
            try {
                cur = c.getContentResolver().query(SMS, cols(c), sel, args, "date DESC LIMIT " + Math.max(1, limit));
            } catch (Exception limitRejected) {
                cur = c.getContentResolver().query(SMS, cols(c), sel, args, "date DESC");
            }
            if (cur != null) {
                while (out.length() < limit && cur.moveToNext()) out.put(row(c, cur));
            }
        } catch (Exception ignored) {
        } finally {
            if (cur != null) cur.close();
        }
        return out.toString();
    }

    static long latestSentId(Context c) {
        try (Cursor cur = c.getContentResolver().query(SMS, new String[]{"_id"}, "type = " + TYPE_SENT, null, "_id DESC LIMIT 1")) {
            if (cur != null && cur.moveToFirst()) return cur.getLong(0);
        } catch (Exception ignored) {
        }
        return -1;
    }

    static List<JSONObject> sentAfter(Context c, long id) {
        List<JSONObject> out = new ArrayList<>();
        try (Cursor cur = c.getContentResolver().query(SMS, cols(c), "type = " + TYPE_SENT + " AND _id > ?",
                new String[]{String.valueOf(id)}, "_id ASC LIMIT 20")) {
            if (cur != null) {
                while (cur.moveToNext()) out.add(row(c, cur));
            }
        } catch (Exception ignored) {
        }
        return out;
    }

    /**
     * Mark unread inbox rows from {@code addr} read. Since Android 4.4 only
     * the default SMS app may write the provider (others get a silent no-op
     * or a SecurityException), so this rarely changes anything; returns
     * whether any row was updated.
     */
    static boolean markRead(Context c, String addr) {
        if (c == null || addr == null || !Perms.sms(c)) return false;
        String want = key(addr);
        if (want.isEmpty()) return false;
        StringBuilder ids = new StringBuilder();
        try (Cursor cur = c.getContentResolver().query(SMS, new String[]{"_id", "address"}, "type = " + TYPE_INBOX + " AND read = 0", null, "_id DESC LIMIT 500")) {
            if (cur != null) {
                while (cur.moveToNext()) {
                    if (!want.equals(key(cur.getString(1)))) continue;
                    if (ids.length() > 0) ids.append(',');
                    ids.append(cur.getLong(0));
                }
            }
        } catch (Exception e) {
            return false;
        }
        if (ids.length() == 0) return false;
        try {
            android.content.ContentValues v = new android.content.ContentValues();
            v.put("read", 1);
            v.put("seen", 1);
            return c.getContentResolver().update(SMS, v, "_id IN (" + ids + ")", null) > 0;
        } catch (Exception e) {
            return false;
        }
    }

    /** Same grouping key as the laptop's normalize_addr: last 10 digits, or the lowercased name. */
    static String key(String addr) {
        if (addr == null) return "";
        StringBuilder d = new StringBuilder();
        boolean letters = false;
        for (int i = 0; i < addr.length(); i++) {
            char ch = addr.charAt(i);
            if (Character.isDigit(ch)) d.append(Character.getNumericValue(ch));
            else if (Character.isLetter(ch)) letters = true;
        }
        if (letters || d.length() < 7) return addr.trim().toLowerCase();
        return d.length() > 10 ? d.substring(d.length() - 10) : d.toString();
    }

    private static JSONObject row(Context c, Cursor cur) {
        JSONObject j = new JSONObject();
        try {
            String addr = nz(cur.getString(2));
            j.put("id", cur.getLong(0));
            j.put("thread", cur.getLong(1));
            j.put("addr", addr);
            String name = name(c, addr);
            if (!name.isEmpty()) j.put("name", name);
            j.put("body", nz(cur.getString(3)));
            j.put("time", cur.getLong(4));
            j.put("out", cur.getInt(5) == TYPE_SENT);
            if (cur.getColumnCount() > 6 && !cur.isNull(6)) {
                int sub = cur.getInt(6);
                if (sub > 0) j.put("sim", sub);
            }
        } catch (Exception ignored) {
        }
        return j;
    }

    /** Contact display name for a number, "" when unknown or not permitted. */
    static String name(Context c, String addr) {
        if (addr == null || addr.isEmpty() || !Perms.contacts(c)) return "";
        String cached = names.get(addr);
        if (cached != null) return cached;
        String name = "";
        try {
            Uri u = Uri.withAppendedPath(ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(addr));
            try (Cursor cur = c.getContentResolver().query(u, new String[]{ContactsContract.PhoneLookup.DISPLAY_NAME}, null, null, null)) {
                if (cur != null && cur.moveToFirst()) name = nz(cur.getString(0));
            }
        } catch (Exception ignored) {
        }
        names.put(addr, name);
        return name;
    }

    private static String nz(String s) {
        return s == null ? "" : s;
    }
}
