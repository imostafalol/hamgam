package ir.hamgam;

import android.app.Application;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.Typeface;
import android.os.Build;
import android.provider.Settings;

public final class App extends Application {
    private static App instance;
    private static Typeface regular, bold;

    @Override
    public void onCreate() {
        super.onCreate();
        instance = this;
    }

    public static App get() {
        return instance;
    }

    static SharedPreferences prefs() {
        return instance.getSharedPreferences("hamgam", Context.MODE_PRIVATE);
    }

    /** User-facing switch; on by default. */
    static boolean enabled() {
        return prefs().getBoolean("enabled", true);
    }

    static void setEnabled(boolean on) {
        prefs().edit().putBoolean("enabled", on).apply();
    }

    static String deviceName() {
        String n = null;
        try {
            n = Settings.Global.getString(instance.getContentResolver(), Settings.Global.DEVICE_NAME);
        } catch (Exception ignored) {
        }
        if (n == null || n.trim().isEmpty()) n = Build.MANUFACTURER + " " + Build.MODEL;
        return n.trim();
    }

    /** Start the foreground service when the user has it enabled. Safe to call often. */
    static void ensureService(Context c) {
        if (!enabled()) return;
        if (HamgamService.running) return;
        try {
            Intent i = new Intent(c, HamgamService.class);
            if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(i);
            else c.startService(i);
        } catch (Exception e) {
            // Background start refused (battery optimization still on). The
            // activity or the next boot will start it.
        }
    }

    static Typeface font(boolean isBold) {
        if (regular == null) {
            try {
                regular = Typeface.createFromAsset(instance.getAssets(), "fonts/Vazirmatn-Regular.ttf");
                bold = Typeface.createFromAsset(instance.getAssets(), "fonts/Vazirmatn-Bold.ttf");
            } catch (Exception e) {
                regular = Typeface.DEFAULT;
                bold = Typeface.DEFAULT_BOLD;
            }
        }
        return isBold ? bold : regular;
    }
}
