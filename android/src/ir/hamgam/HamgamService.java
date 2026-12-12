package ir.hamgam;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.database.ContentObserver;
import android.net.Uri;
import android.os.BatteryManager;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.IBinder;
import android.os.Looper;
import org.json.JSONObject;

/**
 * Keeps the process (and the Rust server inside it) alive while the screen is
 * off. Everything is event-driven: no timers, no polling, no wake locks.
 */
public final class HamgamService extends Service {
    static volatile boolean running;
    static final String CHANNEL = "status";
    static final int NOTIF_ID = 1;

    private HandlerThread worker;
    private Handler handler;
    private Handler main;
    private BroadcastReceiver batteryReceiver;
    private ContentObserver smsObserver;
    private int lastLevel = -1;
    private boolean lastCharging;
    private long lastSentSmsId = -1;
    private String lastShown = "";

    @Override
    public void onCreate() {
        super.onCreate();
        main = new Handler(Looper.getMainLooper());
        worker = new HandlerThread("hamgam-worker");
        worker.start();
        handler = new Handler(worker.getLooper());
        createChannel();
        startForegroundCompat(buildNotification(getString(R.string.status_waiting)));
        running = true;

        boolean ok = Native.start(getFilesDir().getAbsolutePath(), App.deviceName());
        if (!ok) {
            startForegroundCompat(buildNotification(getString(R.string.status_error)));
        }

        // Battery: the broadcast fires on every tiny change; forward only
        // whole-percent or plug changes.
        batteryReceiver = new BroadcastReceiver() {
            @Override
            public void onReceive(Context c, Intent i) {
                int level = i.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
                int scale = i.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
                int status = i.getIntExtra(BatteryManager.EXTRA_STATUS, -1);
                boolean charging = status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL;
                if (level < 0 || scale <= 0) return;
                int pct = Math.round(level * 100f / scale);
                if (pct != lastLevel || charging != lastCharging) {
                    lastLevel = pct;
                    lastCharging = charging;
                    Native.battery(pct, charging);
                }
            }
        };
        registerReceiver(batteryReceiver, new IntentFilter(Intent.ACTION_BATTERY_CHANGED), null, handler);

        // Messages typed on the phone itself: forward new "sent" rows.
        if (Perms.sms(this)) {
            lastSentSmsId = SmsStore.latestSentId(this);
            smsObserver = new ContentObserver(handler) {
                @Override
                public void onChange(boolean selfChange, Uri uri) {
                    forwardNewSent();
                }
            };
            try {
                getContentResolver().registerContentObserver(Uri.parse("content://sms"), true, smsObserver);
            } catch (Exception ignored) {
                smsObserver = null;
            }
        }

        NotifListener.pushAllIfConnected();
    }

    private void forwardNewSent() {
        try {
            for (JSONObject m : SmsStore.sentAfter(this, lastSentSmsId)) {
                lastSentSmsId = Math.max(lastSentSmsId, m.optLong("id"));
                if (!Bridge.wasSentByLaptop(m.optString("addr"), m.optString("body"))) {
                    Native.smsReceived(m.toString());
                }
            }
        } catch (Exception ignored) {
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        running = false;
        instance = null;
        try { unregisterReceiver(batteryReceiver); } catch (Exception ignored) {}
        if (smsObserver != null) getContentResolver().unregisterContentObserver(smsObserver);
        VolumeWatch.stop();
        Native.stop();
        worker.quitSafely();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    /** Called (via Bridge) whenever the core's status may have changed. */
    void refresh() {
        main.post(() -> {
            String text;
            try {
                JSONObject s = new JSONObject(Native.status());
                text = Ui.statusLine(this, s);
            } catch (Exception e) {
                text = getString(R.string.status_waiting);
            }
            if (!text.equals(lastShown)) {
                lastShown = text;
                getSystemService(NotificationManager.class).notify(NOTIF_ID, buildNotification(text));
            }
        });
    }

    private void createChannel() {
        if (android.os.Build.VERSION.SDK_INT < 26) return;
        NotificationChannel ch = new NotificationChannel(CHANNEL, getString(R.string.channel_status), NotificationManager.IMPORTANCE_MIN);
        ch.setShowBadge(false);
        ch.setSound(null, null);
        ch.enableVibration(false);
        getSystemService(NotificationManager.class).createNotificationChannel(ch);
    }

    private Notification buildNotification(String text) {
        PendingIntent open = PendingIntent.getActivity(this, 0, new Intent(this, MainActivity.class),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification.Builder nb = android.os.Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, CHANNEL)
                : new Notification.Builder(this).setPriority(Notification.PRIORITY_MIN);
        if (android.os.Build.VERSION.SDK_INT >= 31) nb.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        return nb
                .setSmallIcon(R.drawable.ic_stat)
                .setContentTitle(getString(R.string.app_name))
                .setContentText(text)
                .setContentIntent(open)
                .setOngoing(true)
                .setShowWhen(false)
                .setCategory(Notification.CATEGORY_SERVICE)
                .build();
    }

    private void startForegroundCompat(Notification n) {
        if (android.os.Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIF_ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE);
        } else {
            startForeground(NOTIF_ID, n);
        }
    }

    static HamgamService instance;

    {
        instance = this;
    }
}
