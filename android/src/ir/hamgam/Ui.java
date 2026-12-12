package ir.hamgam;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;
import org.json.JSONArray;
import org.json.JSONObject;

/** Design tokens and small view helpers (soft glass, Vazirmatn, Persian digits). */
final class Ui {
    private Ui() {}

    // tokens
    static final int BG_TOP = 0xFFEDEFF6, BG_BOTTOM = 0xFFF6F2FA;
    static final int CARD = 0xE6FFFFFF, CARD_STROKE = 0xFFFFFFFF;
    static final int FG = 0xFF15171C, MUTED = 0xFF6B7180, SUBTLE = 0xFFEEF0F5;
    static final int PRIMARY = 0xFF2F6BFF, PRIMARY_SOFT = 0xFFE6EDFF;
    static final int OK = 0xFF16A36A, OK_SOFT = 0xFFE3F6EE;
    static final int WARN = 0xFFC77700, WARN_SOFT = 0xFFFFF2DC;
    static final int DANGER = 0xFFD93A3A, DANGER_SOFT = 0xFFFDE8E8;

    static int dp(Context c, float v) {
        return Math.round(TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, v, c.getResources().getDisplayMetrics()));
    }

    static GradientDrawable round(int color, float radiusPx) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(radiusPx);
        return g;
    }

    static LinearLayout card(Context c) {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        GradientDrawable g = round(CARD, dp(c, 26));
        g.setStroke(dp(c, 1), CARD_STROKE);
        l.setBackground(g);
        l.setElevation(dp(c, 2));
        int p = dp(c, 18);
        l.setPadding(p, p, p, p);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.bottomMargin = dp(c, 14);
        l.setLayoutParams(lp);
        return l;
    }

    static TextView text(Context c, String s, float sp, int color, boolean bold) {
        TextView t = new TextView(c);
        t.setText(s);
        t.setTextSize(TypedValue.COMPLEX_UNIT_SP, sp);
        t.setTextColor(color);
        t.setTypeface(App.font(bold));
        t.setTextDirection(View.TEXT_DIRECTION_FIRST_STRONG_RTL);
        t.setTextAlignment(View.TEXT_ALIGNMENT_VIEW_START);
        t.setLineSpacing(0, 1.15f);
        return t;
    }

    static TextView pill(Context c, String s, int fg, int bg) {
        TextView t = text(c, s, 12.5f, fg, true);
        t.setBackground(round(bg, dp(c, 999)));
        t.setPadding(dp(c, 12), dp(c, 5), dp(c, 12), dp(c, 6));
        t.setGravity(Gravity.CENTER);
        return t;
    }

    static TextView button(Context c, String s, boolean primary) {
        TextView b = text(c, s, 15, primary ? Color.WHITE : PRIMARY, true);
        GradientDrawable shape = round(primary ? PRIMARY : PRIMARY_SOFT, dp(c, 999));
        b.setBackground(new RippleDrawable(ColorStateList.valueOf(0x33FFFFFF), shape, null));
        b.setGravity(Gravity.CENTER);
        b.setPadding(dp(c, 18), dp(c, 12), dp(c, 18), dp(c, 13));
        b.setClickable(true);
        b.setFocusable(true);
        return b;
    }

    static View space(Context c, int dpH) {
        View v = new View(c);
        v.setLayoutParams(new LinearLayout.LayoutParams(1, dp(c, dpH)));
        return v;
    }

    /** ASCII digits to Persian digits for display. */
    static String fa(String s) {
        StringBuilder b = new StringBuilder(s.length());
        for (char ch : s.toCharArray()) {
            if (ch >= '0' && ch <= '9') b.append((char) ('۰' + (ch - '0')));
            else b.append(ch);
        }
        return b.toString();
    }

    /** One line for the foreground notification. */
    static String statusLine(Context c, JSONObject s) {
        JSONArray peers = s.optJSONArray("peers");
        if (s.optJSONObject("pairing") != null) return "در انتظار جفت‌سازی با لپ‌تاپ";
        if (peers == null || peers.length() == 0) return "هنوز لپ‌تاپی جفت نشده";
        for (int i = 0; i < peers.length(); i++) {
            JSONObject p = peers.optJSONObject(i);
            if (p != null && p.optBoolean("connected")) return "وصل به " + p.optString("name");
        }
        return c.getString(R.string.status_waiting);
    }
}
