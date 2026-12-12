package ir.hamgam;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ComponentName;
import android.content.Intent;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONObject;

/** Single screen: status, permissions, pairing, paired laptops. */
public final class MainActivity extends Activity {
    private final Handler main = new Handler(Looper.getMainLooper());
    private LinearLayout root;
    private boolean visible;
    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            render();
        }
    };

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        Window w = getWindow();
        w.setStatusBarColor(Ui.BG_TOP);
        w.setNavigationBarColor(Ui.BG_BOTTOM);
        w.getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);

        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.setBackground(new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, new int[]{Ui.BG_TOP, Ui.BG_BOTTOM}));
        scroll.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        int p = Ui.dp(this, 18);
        root.setPadding(p, Ui.dp(this, 22), p, Ui.dp(this, 28));
        scroll.addView(root, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
        setContentView(scroll);
    }

    @Override
    protected void onResume() {
        super.onResume();
        visible = true;
        Bridge.uiListener = () -> main.post(this::render);
        App.ensureService(this);
        render();
    }

    @Override
    protected void onPause() {
        visible = false;
        Bridge.uiListener = null;
        main.removeCallbacks(tick);
        super.onPause();
    }

    private JSONObject status() {
        try {
            return HamgamService.running ? new JSONObject(Native.status()) : new JSONObject();
        } catch (Exception e) {
            return new JSONObject();
        }
    }

    private void render() {
        if (!visible) return;
        main.removeCallbacks(tick);
        root.removeAllViews();
        JSONObject s = status();
        header(s);
        statusCard(s);
        permissionsCard();
        pairCard(s);
        devicesCard(s);
        footer(s);
        if (s.optJSONObject("pairing") != null) main.postDelayed(tick, 1000);
    }

    // ---------------- sections ----------------

    private void header(JSONObject s) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        ImageView icon = new ImageView(this);
        icon.setImageResource(R.mipmap.ic_launcher);
        int sz = Ui.dp(this, 46);
        row.addView(icon, new LinearLayout.LayoutParams(sz, sz));
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.setPadding(Ui.dp(this, 12), 0, Ui.dp(this, 12), 0);
        col.addView(Ui.text(this, "همگام", 22, Ui.FG, true));
        col.addView(Ui.text(this, "اعلان‌ها و پیامک‌های گوشی، روی لپ‌تاپ", 13, Ui.MUTED, false));
        row.addView(col, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.bottomMargin = Ui.dp(this, 18);
        root.addView(row, lp);
    }

    private String connectedName(JSONObject s) {
        JSONArray peers = s.optJSONArray("peers");
        if (peers == null) return null;
        for (int i = 0; i < peers.length(); i++) {
            JSONObject p = peers.optJSONObject(i);
            if (p != null && p.optBoolean("connected")) return p.optString("name");
        }
        return null;
    }

    private void statusCard(JSONObject s) {
        LinearLayout card = Ui.card(this);
        boolean on = App.enabled();
        String conn = connectedName(s);
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        TextView pill;
        if (!on) pill = Ui.pill(this, "خاموش", Ui.MUTED, Ui.SUBTLE);
        else if (conn != null) pill = Ui.pill(this, "● وصل", Ui.OK, Ui.OK_SOFT);
        else pill = Ui.pill(this, "در انتظار", Ui.WARN, Ui.WARN_SOFT);
        LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        plp.gravity = Gravity.START;
        col.addView(pill, plp);
        col.addView(Ui.space(this, 10));
        String title = !on ? "همگام‌سازی خاموش است" : conn != null ? "وصل به " + conn : "منتظر لپ‌تاپ";
        col.addView(Ui.text(this, title, 18, Ui.FG, true));
        String hint = !on ? "برای دیدن اعلان‌ها روی لپ‌تاپ روشنش کنید."
                : conn != null ? "اعلان‌ها و پیامک‌ها همین حالا روی لپ‌تاپ دیده می‌شوند."
                : "هات‌اسپات را روشن کنید و برنامه‌ی همگام را روی لپ‌تاپ باز کنید.";
        col.addView(Ui.text(this, hint, 13.5f, Ui.MUTED, false));
        row.addView(col, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        Switch sw = new Switch(this);
        sw.setChecked(on);
        sw.setContentDescription("روشن یا خاموش کردن همگام‌سازی");
        sw.setOnCheckedChangeListener((v, checked) -> {
            App.setEnabled(checked);
            if (checked) App.ensureService(this);
            else stopService(new Intent(this, HamgamService.class));
            main.postDelayed(this::render, 300);
        });
        row.addView(sw);
        card.addView(row);
        root.addView(card);
    }

    private void permissionsCard() {
        boolean n = Perms.postNotifications(this), l = Perms.listener(this), sms = Perms.sms(this),
                c = Perms.contacts(this), bat = Perms.battery(this);
        LinearLayout card = Ui.card(this);
        if (n && l && sms && bat) {
            LinearLayout row = new LinearLayout(this);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.addView(Ui.pill(this, "✓", Ui.OK, Ui.OK_SOFT));
            TextView t = Ui.text(this, c ? "همه‌ی مجوزها داده شده است" : "مجوزهای اصلی آماده است", 14.5f, Ui.FG, true);
            t.setPadding(Ui.dp(this, 10), 0, Ui.dp(this, 10), 0);
            row.addView(t, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
            boolean ph = Perms.granted(this, Manifest.permission.READ_PHONE_STATE);
            if (!c || !ph) {
                TextView b = Ui.button(this, !c ? "مخاطبین" : "سیم‌کارت‌ها", false);
                b.setOnClickListener(v -> requestPermissions(new String[]{Manifest.permission.READ_CONTACTS, Manifest.permission.READ_PHONE_STATE}, 3));
                row.addView(b);
            }
            card.addView(row);
            root.addView(card);
            return;
        }
        card.addView(Ui.text(this, "راه‌اندازی", 17, Ui.FG, true));
        card.addView(Ui.text(this, "این چند مورد لازم است تا همه‌چیز کار کند.", 13, Ui.MUTED, false));
        card.addView(Ui.space(this, 8));
        permRow(card, "دسترسی به اعلان‌ها", "برای خواندن اعلان‌ها و پاسخ‌دادن از لپ‌تاپ", l, v -> openListenerSettings());
        if (!l) {
            TextView hint = Ui.text(this, "اگر گزینه غیرفعال بود: اطلاعات برنامه ← منوی ⋮ بالا ← «اجازه دادن به تنظیمات محدودشده»، بعد دوباره همین‌جا را بزنید.", 12.5f, Ui.WARN, false);
            hint.setBackground(Ui.round(Ui.WARN_SOFT, Ui.dp(this, 14)));
            int p = Ui.dp(this, 10);
            hint.setPadding(p, p, p, p);
            hint.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + getPackageName()))));
            card.addView(hint);
        }
        permRow(card, "پیامک", "خواندن، دریافت و ارسال پیامک", sms, v -> requestPermissions(new String[]{
                Manifest.permission.RECEIVE_SMS, Manifest.permission.READ_SMS, Manifest.permission.SEND_SMS, Manifest.permission.READ_CONTACTS, Manifest.permission.READ_PHONE_STATE}, 1));
        permRow(card, "نمایش اعلان", "برای اعلان وضعیت اتصال", n, v -> requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, 2));
        permRow(card, "بدون محدودیت باتری", "تا اندروید اتصال را در حالت خواب قطع نکند", bat, v -> {
            try {
                startActivity(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:" + getPackageName())));
            } catch (Exception e) {
                startActivity(new Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS));
            }
        });
        permRow(card, "مخاطبین و سیم‌کارت (اختیاری)", "نام مخاطب، انتخاب از دفترچه و ارسال با سیم‌کارت دلخواه", c && Perms.granted(this, Manifest.permission.READ_PHONE_STATE),
                v -> requestPermissions(new String[]{Manifest.permission.READ_CONTACTS, Manifest.permission.READ_PHONE_STATE}, 3));
        root.addView(card);
    }

    private void permRow(LinearLayout card, String title, String desc, boolean ok, View.OnClickListener grant) {
        LinearLayout row = new LinearLayout(this);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(0, Ui.dp(this, 10), 0, Ui.dp(this, 10));
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.addView(Ui.text(this, title, 15, Ui.FG, true));
        col.addView(Ui.text(this, desc, 12.5f, Ui.MUTED, false));
        row.addView(col, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        if (ok) {
            row.addView(Ui.pill(this, "✓ داده شد", Ui.OK, Ui.OK_SOFT));
        } else {
            TextView b = Ui.button(this, "اجازه", true);
            b.setOnClickListener(grant);
            row.addView(b);
        }
        card.addView(row);
    }

    private void openListenerSettings() {
        try {
            Intent i = new Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS);
            i.putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, new ComponentName(this, NotifListener.class).flattenToString());
            startActivity(i);
        } catch (Exception e) {
            startActivity(new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS));
        }
    }

    private void pairCard(JSONObject s) {
        if (!HamgamService.running) return;
        LinearLayout card = Ui.card(this);
        JSONObject pairing = s.optJSONObject("pairing");
        if (pairing != null) {
            card.addView(Ui.text(this, "این کد را در لپ‌تاپ وارد کنید", 15, Ui.FG, true));
            String code = pairing.optString("code");
            TextView big = Ui.text(this, Ui.fa(code.length() == 6 ? code.substring(0, 3) + "  " + code.substring(3) : code), 44, Ui.PRIMARY, true);
            big.setGravity(Gravity.CENTER);
            big.setTextDirection(View.TEXT_DIRECTION_LTR);
            big.setTextAlignment(View.TEXT_ALIGNMENT_CENTER);
            big.setBackground(Ui.round(Ui.PRIMARY_SOFT, Ui.dp(this, 20)));
            big.setPadding(0, Ui.dp(this, 14), 0, Ui.dp(this, 16));
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            lp.topMargin = Ui.dp(this, 12);
            lp.bottomMargin = Ui.dp(this, 10);
            card.addView(big, lp);
            long left = pairing.optLong("left");
            card.addView(Ui.text(this, Ui.fa(String.format(java.util.Locale.US, "%d:%02d", left / 60, left % 60)) + " تا پایان اعتبار · فقط یک بار قابل استفاده", 12.5f, Ui.MUTED, false));
            card.addView(Ui.space(this, 10));
            TextView cancel = Ui.button(this, "انصراف", false);
            cancel.setOnClickListener(v -> { Native.cancelPairing(); render(); });
            card.addView(cancel);
        } else {
            card.addView(Ui.text(this, "جفت کردن لپ‌تاپ", 17, Ui.FG, true));
            card.addView(Ui.text(this, "لپ‌تاپ را به هات‌اسپات همین گوشی وصل کنید، برنامه‌ی همگام را باز کنید و کدی را که اینجا نشان داده می‌شود وارد کنید.", 13, Ui.MUTED, false));
            if ("pair_failed".equals(s.optString("error"))) {
                TextView e = Ui.text(this, "کد اشتباه وارد شد. یک کد تازه بگیرید و دوباره امتحان کنید.", 13, Ui.DANGER, true);
                e.setPadding(0, Ui.dp(this, 8), 0, 0);
                card.addView(e);
            }
            card.addView(Ui.space(this, 12));
            TextView b = Ui.button(this, "نمایش کد جفت‌سازی", true);
            b.setOnClickListener(v -> { Native.startPairing(); render(); });
            card.addView(b);
        }
        root.addView(card);
    }

    private void devicesCard(JSONObject s) {
        JSONArray peers = s.optJSONArray("peers");
        if (peers == null || peers.length() == 0) return;
        LinearLayout card = Ui.card(this);
        card.addView(Ui.text(this, "لپ‌تاپ‌های جفت‌شده", 17, Ui.FG, true));
        for (int i = 0; i < peers.length(); i++) {
            JSONObject p = peers.optJSONObject(i);
            if (p == null) continue;
            LinearLayout row = new LinearLayout(this);
            row.setGravity(Gravity.CENTER_VERTICAL);
            row.setPadding(0, Ui.dp(this, 12), 0, 0);
            boolean on = p.optBoolean("connected");
            TextView dot = Ui.text(this, "●", 14, on ? Ui.OK : 0xFFC5C9D3, false);
            row.addView(dot);
            LinearLayout col = new LinearLayout(this);
            col.setOrientation(LinearLayout.VERTICAL);
            col.setPadding(Ui.dp(this, 10), 0, Ui.dp(this, 10), 0);
            col.addView(Ui.text(this, p.optString("name"), 15, Ui.FG, true));
            col.addView(Ui.text(this, on ? "وصل است" : "قطع", 12.5f, Ui.MUTED, false));
            row.addView(col, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
            TextView rm = Ui.button(this, "حذف", false);
            String id = p.optString("id"), name = p.optString("name");
            rm.setContentDescription("حذف " + name);
            rm.setOnClickListener(v -> new AlertDialog.Builder(this)
                    .setTitle("حذف «" + name + "»؟")
                    .setMessage("این لپ‌تاپ دیگر اعلان‌ها را نمی‌گیرد تا دوباره جفت شود.")
                    .setPositiveButton("حذف", (d, w) -> { Native.unpair(id); render(); })
                    .setNegativeButton("انصراف", null)
                    .show());
            row.addView(rm);
            card.addView(row);
        }
        root.addView(card);
    }

    private void footer(JSONObject s) {
        String fp = s.optString("fp");
        if (fp.isEmpty()) return;
        TextView t = Ui.text(this, "شناسه " + fp.substring(0, Math.min(8, fp.length())), 11.5f, Ui.MUTED, false);
        t.setGravity(Gravity.CENTER);
        t.setTextAlignment(View.TEXT_ALIGNMENT_CENTER);
        t.setPadding(0, Ui.dp(this, 6), 0, 0);
        root.addView(t, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        if (Perms.sms(this) && HamgamService.running) {
            // Restart the service so the SMS observer registers.
            stopService(new Intent(this, HamgamService.class));
            main.postDelayed(() -> App.ensureService(this), 400);
        }
        main.postDelayed(this::render, 500);
    }
}
