package app.timetrace;

import android.app.*;
import android.content.*;
import android.content.res.*;
import android.graphics.*;
import android.graphics.drawable.*;
import android.os.Build;
import android.view.*;
import android.widget.*;

final class Ui {
  static final int[] CATS = {0xff8b7cf6, 0xff6a9dff, 0xffff6b61, 0xff8a8676, 0xff9aa3ad};

  static int dp(Context c, int n) {
    return Math.round(n * c.getResources().getDisplayMetrics().density);
  }

  static boolean dark(Context c) {
    return (c.getResources().getConfiguration().uiMode & 48) == 32;
  }

  static int ink(Context c) {
    return dark(c) ? 0xffefeff1 : 0xff222225;
  }

  static int muted(Context c) {
    return dark(c) ? 0xffb3b3bd : 0xff666670;
  }

  static int bg(Context c) {
    return dark(c) ? 0xff151519 : 0xfff4f4f5;
  }

  static int panel(Context c) {
    return dark(c) ? 0xff1c1c21 : Color.WHITE;
  }

  static int accent(Context c) {
    return Build.VERSION.SDK_INT >= 31
        ? c.getColor(
            dark(c) ? android.R.color.system_accent1_200 : android.R.color.system_accent1_700)
        : dark(c) ? 0xffb8aaff : 0xff6849bf;
  }

  static int tint(Context c) {
    return accent(c) & 0xffffff | (dark(c) ? 0x38000000 : 0x20000000);
  }

  static GradientDrawable shape(Context c, int color, int r) {
    GradientDrawable d = new GradientDrawable();
    d.setColor(color);
    d.setCornerRadius(dp(c, r));
    return d;
  }

  static void surface(View v, int color, int radius) {
    Context c = v.getContext();
    v.setBackground(
        new RippleDrawable(
            ColorStateList.valueOf(ink(c) & 0xffffff | 0x22000000),
            shape(c, color, radius),
            shape(c, Color.WHITE, radius)));
  }

  static void pad(View v, int x, int y) {
    int a = dp(v.getContext(), x), b = dp(v.getContext(), y);
    v.setPadding(a, b, a, b);
  }

  static void flex(View v) {
    v.setLayoutParams(new LinearLayout.LayoutParams(0, -2, 1));
  }

  static void gap(LinearLayout l, int n) {
    int d = dp(l.getContext(), n);
    l.addView(new Space(l.getContext()), d, d);
  }

  static LinearLayout column(Context c) {
    LinearLayout l = new LinearLayout(c);
    l.setOrientation(1);
    pad(l, 18, 18);
    return l;
  }

  static LinearLayout stack(LinearLayout l) {
    LinearLayout a = column(l.getContext());
    pad(a, 0, 0);
    l.addView(a, -1, -2);
    return a;
  }

  static LinearLayout row(LinearLayout l) {
    LinearLayout r = stack(l);
    r.setOrientation(0);
    r.setGravity(Gravity.CENTER_VERTICAL);
    return r;
  }

  static LinearLayout card(LinearLayout l) {
    gap(l, 10);
    LinearLayout a = stack(l);
    surface(a, panel(a.getContext()), 23);
    pad(a, 16, 14);
    return a;
  }

  static TextView text(LinearLayout l, String s, int size) {
    Context c = l.getContext();
    TextView t = new TextView(c);
    t.setText(s);
    t.setTextSize(size);
    t.setTextColor(size <= 14 ? muted(c) : ink(c));
    t.setLineSpacing(0, 1.08f);
    if (size >= 18) t.setTypeface(Typeface.create("sans-serif-medium", 0));
    pad(t, 0, 3);
    l.addView(t, -2, -2);
    return t;
  }

  static void heading(LinearLayout l, String s) {
    gap(l, 14);
    text(l, s, 20);
  }

  static Button button(LinearLayout l, String s, Runnable action) {
    Context c = l.getContext();
    Button b = new Button(c);
    b.setAllCaps(false);
    b.setStateListAnimator(null);
    b.setTextSize(15);
    b.setText(s);
    b.setTextColor(accent(c));
    b.setMinWidth(0);
    b.setMinHeight(dp(c, 48));
    surface(b, tint(c), 25);
    pad(b, 14, 9);
    b.setOnClickListener(v -> action.run());
    l.addView(b, l.getOrientation() == 1 ? -1 : -2, -2);
    return b;
  }

  static Button primary(LinearLayout l, String s, Runnable action) {
    Button b = button(l, s, action);
    Context c = l.getContext();
    surface(b, ink(c), 26);
    b.setTextColor(panel(c));
    return b;
  }

  static EditText input(LinearLayout l, String hint) {
    Context c = l.getContext();
    EditText e = new EditText(c);
    e.setHint(hint);
    e.setTextSize(16);
    e.setTextColor(ink(c));
    e.setHintTextColor(muted(c));
    e.setBackground(shape(c, tint(c), 18));
    pad(e, 16, 13);
    l.addView(e, -1, -2);
    return e;
  }

  static void icon(LinearLayout l, String pkg, int size) {
    Context c = l.getContext();
    ImageView v = new ImageView(c);
    try {
      v.setImageDrawable(c.getPackageManager().getApplicationIcon(pkg));
    } catch (Exception e) {
      v.setImageResource(R.drawable.trace);
    }
    l.addView(v, dp(c, size), dp(c, size));
    gap(l, 12);
  }

  static void bar(LinearLayout l, float part, int color) {
    Context c = l.getContext();
    gap(l, 8);
    FrameLayout track = new FrameLayout(c);
    track.setBackground(shape(c, tint(c), 6));
    l.addView(track, -1, dp(c, 6));
    View fill = new View(c);
    GradientDrawable d = shape(c, color, 6);
    ClipDrawable clip = new ClipDrawable(d, Gravity.LEFT, ClipDrawable.HORIZONTAL);
    fill.setBackground(clip);
    clip.setLevel(Math.min(10000, Math.round(part * 10000)));
    track.addView(fill, -1, -1);
  }

  static AlertDialog dialog(AlertDialog.Builder builder) {
    AlertDialog d = builder.create();
    Context c = d.getContext();
    d.getWindow().setBackgroundDrawable(shape(c, panel(c), 28));
    d.show();
    for (int i = -1; i >= -3; i--) {
      Button b = d.getButton(i);
      if (b != null) {
        b.setAllCaps(false);
        b.setTextColor(accent(c));
      }
    }
    return d;
  }
}
