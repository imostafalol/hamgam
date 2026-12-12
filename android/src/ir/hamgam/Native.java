package ir.hamgam;

/** Calls into the Rust core (libhamgam.so). Payloads are JSON strings. */
public final class Native {
    private Native() {}

    static {
        System.loadLibrary("hamgam");
    }

    public static native boolean start(String dataDir, String deviceName);
    public static native void stop();
    public static native void postNotification(String json);
    public static native void removeNotification(String key);
    public static native void resetNotifications(String jsonArray);
    public static native void smsReceived(String json);
    public static native void battery(int level, boolean charging);
    /** Volume state JSON {streams:[{id,level,max,muted}], ringer}. */
    public static native void volume(String json);
    public static native String startPairing();
    public static native void cancelPairing();
    public static native String status();
    public static native boolean unpair(String id);
    public static native int connectedCount();
}
