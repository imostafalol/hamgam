package ir.hamgam;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Start after reboot and after an app update (both allow a foreground start). */
public final class BootReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent intent) {
        String a = intent.getAction();
        if (Intent.ACTION_BOOT_COMPLETED.equals(a) || Intent.ACTION_MY_PACKAGE_REPLACED.equals(a)) {
            App.ensureService(c);
        }
    }
}
