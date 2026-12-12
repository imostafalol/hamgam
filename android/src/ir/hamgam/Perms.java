package ir.hamgam;

import android.Manifest;
import android.content.ComponentName;
import android.content.Context;
import android.content.pm.PackageManager;
import android.os.PowerManager;
import android.provider.Settings;

/** Permission checks in one place. */
final class Perms {
    private Perms() {}

    static boolean granted(Context c, String p) {
        return c.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED;
    }

    static boolean postNotifications(Context c) {
        if (android.os.Build.VERSION.SDK_INT < 33) return true;
        return granted(c, Manifest.permission.POST_NOTIFICATIONS);
    }

    static boolean sms(Context c) {
        return granted(c, Manifest.permission.READ_SMS) && granted(c, Manifest.permission.RECEIVE_SMS) && granted(c, Manifest.permission.SEND_SMS);
    }

    static boolean contacts(Context c) {
        return granted(c, Manifest.permission.READ_CONTACTS);
    }

    static boolean listener(Context c) {
        String flat = Settings.Secure.getString(c.getContentResolver(), "enabled_notification_listeners");
        if (flat == null) return false;
        ComponentName me = new ComponentName(c, NotifListener.class);
        for (String s : flat.split(":")) {
            ComponentName cn = ComponentName.unflattenFromString(s);
            if (me.equals(cn)) return true;
        }
        return false;
    }

    static boolean battery(Context c) {
        PowerManager pm = c.getSystemService(PowerManager.class);
        return pm != null && pm.isIgnoringBatteryOptimizations(c.getPackageName());
    }
}
