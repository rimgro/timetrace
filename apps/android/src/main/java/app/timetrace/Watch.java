package app.timetrace;

import static app.timetrace.Main.*;

import android.accessibilityservice.AccessibilityService;
import android.app.KeyguardManager;
import android.content.*;
import android.graphics.PixelFormat;
import android.os.*;
import android.view.*;
import android.view.accessibility.*;
import android.widget.*;
import java.time.LocalDate;
import java.util.*;

public class Watch extends AccessibilityService {
  static boolean active;
  final Handler handler = new Handler(Looper.getMainLooper());
  Diary db;
  String app = "", host = "";
  LocalDate day;
  long row, last, appUntil, siteUntil;
  int seconds;
  WindowManager windows;
  ScrollView overlay;
  LinearLayout chat;
  final Map<String, Integer> usage = new HashMap<>();
  final SharedPreferences.OnSharedPreferenceChangeListener changed =
      (prefs, key) -> {
        usage.clear();
        appUntil = siteUntil = 0;
        dismiss();
      };

  protected void onServiceConnected() {
    db = new Diary(this);
    db.prefs.registerOnSharedPreferenceChangeListener(changed);
    windows = getSystemService(WindowManager.class);
    active = true;
    handler.post(loop);
  }

  final Runnable loop =
      new Runnable() {
        public void run() {
          inspect();
          handler.postDelayed(this, 1000);
        }
      };

  public void onAccessibilityEvent(AccessibilityEvent e) {
    if (!active) return;
    if (overlay != null && e.getPackageName() != null) {
      String pkg = e.getPackageName().toString();
      if (!pkg.equals(app)
          && !pkg.equals(getPackageName())
          && !pkg.equals("com.android.systemui")
          && !pkg.equals("android")) {
        AccessibilityNodeInfo root = getRootInActiveWindow();
        if (root != null && pkg.contentEquals(String.valueOf(root.getPackageName()))) reset();
      }
    }
    if (overlay == null) inspect();
  }

  public void onInterrupt() {}

  public void onDestroy() {
    active = false;
    handler.removeCallbacksAndMessages(null);
    dismiss();
    if (db != null) {
      db.prefs.unregisterOnSharedPreferenceChangeListener(changed);
      db.close();
    }
    super.onDestroy();
  }

  String domain(AccessibilityNodeInfo root, String pkg) {
    if (!pkg.equals("com.android.chrome")) return "";
    for (AccessibilityNodeInfo node :
        root.findAccessibilityNodeInfosByViewId(pkg + ":id/url_bar")) {
      if (node.isFocused()) return "";
      if (node.getText() != null) return Diary.host(node.getText().toString());
    }
    // Chrome hides the toolbar while scrolling.
    return app.equals(pkg) ? host : "";
  }

  void reset() {
    app = host = "";
    appUntil = siteUntil = 0;
    row = seconds = 0;
    last = 0;
    dismiss();
  }

  void inspect() {
    if (!getSystemService(PowerManager.class).isInteractive()
        || getSystemService(KeyguardManager.class).isKeyguardLocked()) {
      reset();
      return;
    }
    if (overlay != null) return;
    AccessibilityNodeInfo root = getRootInActiveWindow();
    if (root == null || root.getPackageName() == null) {
      last = 0;
      return;
    }
    String pkg = root.getPackageName().toString();
    if (pkg.equals(getPackageName())
        || pkg.equals("com.android.systemui")
        || pkg.equals("android")) {
      reset();
      return;
    }
    String site = domain(root, pkg);
    long now = SystemClock.elapsedRealtime();
    LocalDate today = LocalDate.now();
    if (!today.equals(day)) {
      reset();
      usage.clear();
      day = today;
    }
    if (!app.equals(pkg) || !host.equals(site)) {
      if (!app.equals(pkg)) appUntil = 0;
      siteUntil = 0;
      app = pkg;
      host = site;
      row = seconds = 0;
      last = now;
    }
    if (last == 0) last = now;
    int elapsed = (int) Math.min(3, (now - last) / 1000);
    if (elapsed > 0) {
      last += elapsed * 1000L;
      seconds += elapsed;
      row = db.record(row, app, host, day, seconds);
    }
    String blocked = null;
    for (String rule : db.rules()) {
      if (!db.matches(rule, app, host)) continue;
      int limit = db.limit(rule);
      if (elapsed > 0 && usage.containsKey(rule)) usage.put(rule, usage.get(rule) + elapsed);
      int used = usage.computeIfAbsent(rule, db::used);
      if (limit < 0) {
        blocked = rule;
        break;
      }
      if (used >= limit * 60 && now >= (rule.startsWith("@") ? siteUntil : appUntil)) {
        if (blocked == null || rule.startsWith("@")) blocked = rule;
      }
    }
    if (blocked != null) ask(blocked);
  }

  void dismiss() {
    if (overlay != null) {
      windows.removeViewImmediate(overlay);
      overlay = null;
      chat = null;
      row = seconds = 0;
      last = 0;
    }
  }

  void ask(String rule) {
    Context theme = new ContextThemeWrapper(this, android.R.style.Theme_Material_Light_NoActionBar);
    overlay = new ScrollView(theme);
    chat = column(theme);
    overlay.addView(chat);
    overlay.setFillViewport(true);
    WindowManager.LayoutParams params =
        new WindowManager.LayoutParams(
            -1,
            -1,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_SECURE,
            PixelFormat.OPAQUE);
    params.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE;
    windows.addView(overlay, params);
    String target = rule.startsWith("@") ? host : db.label(app);
    text(chat, "TIMETRACE   /   ПАУЗА", 15);
    text(chat, target, 30);
    String focus = db.prefs.getString("focus", "");
    if (!focus.isEmpty()) text(chat, "Сейчас в фокусе: " + focus, 18);
    int limit = db.limit(rule);
    text(
        chat,
        db.title(rule)
            + "  ·  сегодня "
            + Diary.duration(usage.get(rule))
            + (limit > 0 ? " из " + limit + " мин" : ""),
        16);
    button(
        chat,
        "На главный экран",
        () -> {
          performGlobalAction(GLOBAL_ACTION_HOME);
          reset();
        });
    if (limit < 0) {
      text(chat, "Доступ закрыт в настройках лимитов.", 18);
      return;
    }
    text(
        chat,
        (limit > 0 ? "Время закончилось. " : "") + "Точно хочешь открыть " + target + "?",
        21);
    Button yes = button(chat, "Да, хочу", () -> {});
    yes.setOnClickListener(
        v -> {
          yes.setEnabled(false);
          text(chat, "Зачем заходишь? Что хочешь успеть?", 19);
          EditText reason = input(chat, "Например, ответить другу");
          Button send = button(chat, "Ответить", () -> {});
          send.setOnClickListener(
              w -> {
                String s = reason.getText().toString().trim().toLowerCase(Locale.ROOT);
                if (s.length() < 3) {
                  reason.setError("Напиши цель");
                  return;
                }
                reason.setEnabled(false);
                send.setVisibility(View.GONE);
                int offer =
                    s.matches(".*(ответ|напис|сообщ|личк|лс).*")
                        ? 3
                        : s.matches(".*(видео|урок|звон|созвон).*") ? 15 : 5;
                text(chat, "Предлагаю " + offer + " мин. Сколько тебе нужно?", 18);
                EditText request = input(chat, "Минуты");
                request.setInputType(2);
                request.setText("" + offer);
                request.selectAll();
                TextView pass = text(chat, "🎟   " + target + "   ·   " + offer + " мин", 22);
                Button accept = button(chat, "Взять пропуск на " + offer + " мин", () -> {});
                int[] agreed = {offer};
                button(
                    chat,
                    "Договориться о другом времени",
                    () -> {
                      int n;
                      try {
                        n = Integer.parseInt(request.getText().toString());
                      } catch (Exception e) {
                        n = 0;
                      }
                      if (n < 1 || n > 180) {
                        request.setError("1–180 мин");
                        return;
                      }
                      agreed[0] = n;
                      pass.setText("Договорились!\n🎟   " + target + "   ·   " + n + " мин");
                      accept.setText("Взять пропуск на " + n + " мин");
                    });
                accept.setOnClickListener(
                    x -> {
                      long until = SystemClock.elapsedRealtime() + agreed[0] * 60000L;
                      if (rule.startsWith("@")) siteUntil = until;
                      else appUntil = until;
                      dismiss();
                    });
                overlay.post(
                    () -> {
                      if (overlay != null) overlay.fullScroll(View.FOCUS_DOWN);
                    });
              });
        });
  }
}
