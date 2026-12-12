package ir.hamgam;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.Icon;
import android.os.Build;

import java.io.ByteArrayOutputStream;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Notification images (avatars, pictures, album art, action glyphs) for the
 * laptop. A notification only carries an image id; the laptop asks for the
 * bytes once (IconReq) and caches them, so a repost costs nothing on the air.
 * Ids are content hashes, so the same art is never sent twice.
 */
final class Images {
    private static final int MAX = 48;
    private static final Map<String, Bitmap> cache = new LinkedHashMap<String, Bitmap>(64, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(Map.Entry<String, Bitmap> e) {
            return size() > MAX;
        }
    };

    /** Same Bitmap object (e.g. one MediaMetadata) -> id, without rehashing. */
    private static final java.util.WeakHashMap<Bitmap, String> memo = new java.util.WeakHashMap<>();

    private Images() {}

    static boolean owns(String id) {
        return id != null && id.startsWith("img.");
    }

    /** Scale `b` to fit `size`, hash it, keep it, and return its id. */
    static String put(Bitmap b, int size) {
        if (b == null || b.isRecycled() || b.getWidth() <= 0 || b.getHeight() <= 0) return "";
        synchronized (memo) {
            String known = memo.get(b);
            if (known != null && known.endsWith("@" + size)) {
                String id = known.substring(0, known.lastIndexOf('@'));
                synchronized (cache) {
                    if (cache.containsKey(id)) return id;
                }
            }
        }
        try {
            Bitmap s = scale(b, size);
            int w = s.getWidth(), h = s.getHeight();
            int[] px = new int[w * h];
            s.getPixels(px, 0, w, 0, 0, w, h);
            long hash = 0xcbf29ce484222325L;
            for (int p : px) {
                hash ^= p;
                hash *= 0x100000001b3L;
            }
            String id = "img." + Long.toHexString(hash) + "." + w + "x" + h;
            synchronized (cache) {
                if (!cache.containsKey(id)) cache.put(id, s);
                else if (s != b) s.recycle();
            }
            synchronized (memo) {
                memo.put(b, id + "@" + size);
            }
            return id;
        } catch (Throwable t) {
            return "";
        }
    }

    /** Render an Icon (resource, bitmap or adaptive) to an id. */
    static String put(Context ctx, Icon icon, int size, boolean glyph) {
        if (icon == null) return "";
        try {
            Drawable d = icon.loadDrawable(ctx);
            if (d == null) return "";
            if (glyph) {
                d = d.mutate();
                d.setTint(Color.WHITE);
            }
            return put(render(d, size), size);
        } catch (Throwable t) {
            return "";
        }
    }

    /** Bytes for an id: JPEG for opaque pictures, PNG otherwise. */
    static byte[] bytes(String id) {
        Bitmap b;
        synchronized (cache) {
            b = cache.get(id);
        }
        if (b == null || b.isRecycled()) return null;
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        boolean photo = !b.hasAlpha() && Math.max(b.getWidth(), b.getHeight()) > 128;
        b.compress(photo ? Bitmap.CompressFormat.JPEG : Bitmap.CompressFormat.PNG, photo ? 84 : 100, out);
        return out.toByteArray();
    }

    private static Bitmap scale(Bitmap b, int size) {
        int w = b.getWidth(), h = b.getHeight();
        if (Build.VERSION.SDK_INT >= 26 && b.getConfig() == Bitmap.Config.HARDWARE) {
            b = b.copy(Bitmap.Config.ARGB_8888, false);
        }
        if (Math.max(w, h) <= size) return b;
        float k = (float) size / Math.max(w, h);
        return Bitmap.createScaledBitmap(b, Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k)), true);
    }

    private static Bitmap render(Drawable d, int size) {
        int w = d.getIntrinsicWidth() > 0 ? d.getIntrinsicWidth() : size;
        int h = d.getIntrinsicHeight() > 0 ? d.getIntrinsicHeight() : size;
        float k = (float) size / Math.max(w, h);
        w = Math.max(1, Math.round(w * k));
        h = Math.max(1, Math.round(h * k));
        Bitmap b = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(b);
        d.setBounds(0, 0, w, h);
        d.draw(c);
        return b;
    }
}
