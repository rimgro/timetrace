package app.timetrace;

import static app.timetrace.Ui.*;

import android.accessibilityservice.AccessibilityService;
import android.app.KeyguardManager;
import android.content.*;
import android.graphics.PixelFormat;
import android.os.*;
import android.view.*;
import android.view.accessibility.*;
import android.widget.*;
import java.time.LocalDate;
import java.time.LocalTime;
import java.util.*;
import org.json.*;

public class Watch extends AccessibilityService {
  static boolean active;
  final Handler handler = new Handler(Looper.getMainLooper());
  Diary db;
  String app = "", host = "";
  LocalDate day;
  long row, last, appUntil, siteUntil;
  int seconds;
  WindowManager windows;
  LinearLayout overlay;
  Shots shots;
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
    shots = new Shots(this);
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

  long nextAnalysis;

  void inspect() {
    long wall = System.currentTimeMillis();
    if (wall >= nextAnalysis) {
      nextAnalysis = (wall / Journal.WINDOW + 1) * Journal.WINDOW;
      Journal journal = new Journal(db);
      if (journal.store.getBoolean("auto", false)) {
        journal.generate(LocalDate.now(), false, () -> {});
        if (LocalTime.now().getHour() == 0)
          journal.generate(LocalDate.now().minusDays(1), false, () -> {});
      }
    }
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
      if (limit < 0 && now < (rule.startsWith("@") ? siteUntil : appUntil)) continue;
      if (limit < 0) {
        blocked = rule;
        break;
      }
      if (used >= limit * 60 && now >= (rule.startsWith("@") ? siteUntil : appUntil)) {
        if (blocked == null || rule.startsWith("@")) blocked = rule;
      }
    }
    if (blocked != null) ask(blocked);
    else shots.tick(this, root, now);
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

  void bubble(String value, boolean mine) {
    LinearLayout line = row(chat);
    gap(chat, 8);
    line.setGravity(mine ? Gravity.END : Gravity.START);
    TextView t = text(line, value, 16);
    Context c = line.getContext();
    t.setMaxWidth(
        Math.min(dp(c, 420), (int) (getResources().getDisplayMetrics().widthPixels * .76)));
    t.setBackground(shape(c, mine ? ink(c) : panel(c), 21));
    t.setTextColor(mine ? panel(c) : ink(c));
    pad(t, 16, 12);
  }

  void ask(String rule) {
    Context theme = new ContextThemeWrapper(this, R.style.Trace);
    overlay = column(theme);
    pad(overlay, 0, 0);
    overlay.setBackgroundColor(bg(theme));
    Main.insets(overlay);
    WindowManager.LayoutParams params =
        new WindowManager.LayoutParams(
            -1,
            -1,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_SECURE,
            PixelFormat.OPAQUE);
    params.softInputMode = WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE;
    LinearLayout top = row(overlay);
    pad(top, 18, 12);
    icon(top, getPackageName(), 32);
    flex(text(top, "Luna", 21));
    button(
        top,
        "На главный",
        () -> {
          performGlobalAction(GLOBAL_ACTION_HOME);
          reset();
        });
    ScrollView scroll = new ScrollView(theme);
    overlay.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
    LinearLayout body = column(theme);
    pad(body, 18, 4);
    scroll.addView(body);
    String target = rule.startsWith("@") ? host : db.label(app);
    String focus = db.prefs.getString("focus", "");
    int limit = db.limit(rule);
    int used = usage.get(rule);
    LinearLayout info = card(body);
    LinearLayout line = row(info);
    icon(line, app, 42);
    LinearLayout title = stack(line);
    flex(title);
    text(title, target, 21);
    text(
        title,
        "Сегодня  ·  " + Diary.duration(used) + (limit > 0 ? " из " + limit + " мин" : ""),
        14);
    if (limit > 0) bar(info, 1, CATS[2]);
    if (!focus.isEmpty()) {
      gap(info, 8);
      text(info, "В фокусе: " + focus, 15);
    }
    gap(body, 20);
    chat = stack(body);
    if (limit < 0) bubble("Доступ закрыт в настройках лимитов.", false);
    else {
      bubble(
          (limit > 0 ? "Время на сегодня закончилось. " : "")
              + "Зачем открываешь "
              + target
              + " и сколько минут нужно?",
          false);
      text(
          chat,
          "Через Slava API я получу переписку, приложение, фокус, лимит и потраченное время.",
          13);
      LinearLayout messages = chat;
      LinearLayout bottom = stack(overlay);
      pad(bottom, 16, 6);
      TextView status = text(bottom, "", 14);
      status.setVisibility(View.GONE);
      Button accept = primary(bottom, "", () -> {});
      accept.setVisibility(View.GONE);
      gap(bottom, 6);
      LinearLayout compose = row(bottom);
      EditText message = input(compose, "Ответить другу, 5 минут");
      message.setMaxLines(3);
      flex(message);
      gap(compose, 8);
      Button send = primary(compose, "↑", () -> {});
      send.setTextSize(21);
      send.setContentDescription("Отправить Luna");
      ArrayList<String> history = new ArrayList<>();
      Map<String, Object> data = new HashMap<>();
      data.put("target", target);
      data.put("focus", focus);
      data.put("usedSeconds", used);
      data.put("limitMinutes", limit);
      data.put("chat", history);
      LinearLayout current = overlay;
      Runnable down = () -> scroll.post(() -> scroll.scrollTo(0, body.getHeight()));
      scroll.addOnLayoutChangeListener(
          (v, a, b, c, d, e, f, g, h) -> {
            if (d != h) down.run();
          });
      send.setOnClickListener(
          v -> {
            String prompt = message.getText().toString().trim();
            if (prompt.isEmpty()) {
              message.setError("Напиши цель или предложи время");
              return;
            }
            int before = messages.getChildCount();
            bubble(prompt, true);
            history.add("Я: " + prompt);
            message.setText("");
            message.setEnabled(false);
            send.setEnabled(false);
            send.setAlpha(.45f);
            accept.setVisibility(View.GONE);
            status.setText("Luna печатает…");
            status.setVisibility(View.VISIBLE);
            down.run();
            java.util.function.Consumer<String> fail =
                error -> {
                  if (overlay != current) return;
                  history.remove(history.size() - 1);
                  messages.removeViews(before, messages.getChildCount() - before);
                  message.setEnabled(true);
                  message.setText(prompt);
                  message.setSelection(prompt.length());
                  send.setEnabled(true);
                  send.setAlpha(1);
                  status.setText(error + ". Попробуй ещё раз.");
                };
            Luna.ask(
                this,
                new JSONObject(data),
                answer -> {
                  if (overlay != current) return;
                  String reply = answer.optString("reply", "").trim();
                  int minutes = answer.optInt("minutes", -1);
                  if (reply.isEmpty() || minutes < 0 || minutes > 180) {
                    fail.accept("Некорректный ответ Luna");
                    return;
                  }
                  history.add("Luna: " + reply + " [" + minutes + " мин]");
                  message.setHint("Ответить Luna…");
                  message.setEnabled(true);
                  send.setEnabled(true);
                  send.setAlpha(1);
                  status.setVisibility(View.GONE);
                  bubble(reply, false);
                  if (minutes > 0) {
                    accept.setText("Открыть на " + minutes + " мин");
                    accept.setVisibility(View.VISIBLE);
                    accept.setOnClickListener(
                        x -> {
                          long until = SystemClock.elapsedRealtime() + minutes * 60000L;
                          if (rule.startsWith("@")) siteUntil = until;
                          else appUntil = until;
                          dismiss();
                        });
                  }
                  down.run();
                },
                fail);
          });
    }
    LinearLayout foot = stack(overlay);
    pad(foot, 16, 6);
    Button emergency =
        button(
            foot,
            "Экстренный пропуск · 5 мин",
            () -> {
              appUntil = SystemClock.elapsedRealtime() + 300000L;
              if (!host.isEmpty()) siteUntil = appUntil;
              dismiss();
            });
    surface(emergency, 0, 24);
    emergency.setTextColor(muted(theme));
    windows.addView(overlay, params);
  }
}
