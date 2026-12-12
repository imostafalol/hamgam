package ir.hamgam;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.provider.Telephony;
import android.telephony.SmsMessage;
import org.json.JSONObject;

import java.util.LinkedHashMap;
import java.util.Map;

/** Incoming SMS straight from the radio, multipart messages joined. */
public final class SmsReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent intent) {
        if (!Telephony.Sms.Intents.SMS_RECEIVED_ACTION.equals(intent.getAction())) return;
        if (!HamgamService.running) {
            // Not connected anyway; the laptop pulls history on its next connect.
            App.ensureService(c);
            return;
        }
        SmsMessage[] parts = Telephony.Sms.Intents.getMessagesFromIntent(intent);
        int sub = intent.getIntExtra("android.telephony.extra.SUBSCRIPTION_INDEX", intent.getIntExtra("subscription", -1));
        if (parts == null) return;
        Map<String, StringBuilder> bodies = new LinkedHashMap<>();
        Map<String, Long> times = new LinkedHashMap<>();
        for (SmsMessage p : parts) {
            if (p == null) continue;
            String addr = p.getDisplayOriginatingAddress();
            if (addr == null) addr = "";
            StringBuilder b = bodies.get(addr);
            if (b == null) {
                b = new StringBuilder();
                bodies.put(addr, b);
                times.put(addr, p.getTimestampMillis());
            }
            String body = p.getMessageBody();
            if (body != null) b.append(body);
        }
        for (Map.Entry<String, StringBuilder> e : bodies.entrySet()) {
            try {
                JSONObject j = new JSONObject();
                j.put("addr", e.getKey());
                String name = SmsStore.name(c, e.getKey());
                if (!name.isEmpty()) j.put("name", name);
                j.put("body", e.getValue().toString());
                Long t = times.get(e.getKey());
                j.put("time", t == null || t <= 0 ? System.currentTimeMillis() : t);
                j.put("out", false);
                if (sub > 0) j.put("sim", sub);
                Native.smsReceived(j.toString());
            } catch (Exception ignored) {
            }
        }
    }
}
