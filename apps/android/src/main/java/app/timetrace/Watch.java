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
  long row, last;
  Passes passes;
  final java.util.concurrent.ExecutorService reader =
      java.util.concurrent.Executors.newSingleThreadExecutor();
  boolean reading;
  int revision;
  int blockedWindow;
  int observedWindow = -1;
  final BlockGate gate = new BlockGate();
  final Runnable confirm =
      () -> {
        if (active && this.overlay == null) inspect();
      };
  boolean readAgain;
  String blockedRule;
  String launcher;
  final Runnable timeout = this::leave;

  int seconds;
  WindowManager windows;
  LinearLayout overlay;
  Shots shots;
  LinearLayout chat;
  final Map<String, Integer> usage = new HashMap<>();
  final SharedPreferences.OnSharedPreferenceChangeListener changed =
      (prefs, key) -> {
        if (key == null || !(key.startsWith("limit:") || key.startsWith("apps:"))) return;
        usage.clear();
        String rule = key.substring(key.indexOf(':') + 1);
        passes.revoke(rule, db.members(rule));
        dismiss();
      };

  protected void onServiceConnected() {
    db = new Diary(this);
    shots = new Shots(this);
    SharedPreferences balances = getSharedPreferences("passes", MODE_PRIVATE);
    passes =
        new Passes(
            balances.getAll(),
            (key, value) -> {
              if (value == 0) balances.edit().remove(key).apply();
              else balances.edit().putLong(key, value).apply();
            });
    db.prefs.registerOnSharedPreferenceChangeListener(changed);
    windows = getSystemService(WindowManager.class);
    ComponentName home =
        new Intent(Intent.ACTION_MAIN)
            .addCategory(Intent.CATEGORY_HOME)
            .resolveActivity(getPackageManager());
    launcher = home == null ? "" : home.getPackageName();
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
    String pkg = String.valueOf(e.getPackageName());
    if (e.getEventType() == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
        && pkg.equals("com.android.chrome")) {
      observedWindow = -1;
      gate.cancel();
    }
    boolean switched =
        e.getEventType() == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
            && ((!app.equals(pkg) && pkg.equals(launcher))
                || ("com.android.systemui".equals(pkg)
                    && String.valueOf(e.getClassName())
                        .toLowerCase(Locale.ROOT)
                        .contains("recents")));
    boolean removed =
        Build.VERSION.SDK_INT >= 28
            && e.getEventType() == AccessibilityEvent.TYPE_WINDOWS_CHANGED
            && (e.getWindowChanges() & AccessibilityEvent.WINDOWS_CHANGE_REMOVED) != 0;
    if (switched || (removed && overlay != null && e.getWindowId() == blockedWindow)) {
      if (overlay != null) passes.leave(app, SystemClock.elapsedRealtime());
      reset();
    } else if (overlay == null
        && (removed || e.getEventType() == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED)) {
      // Discard any foreground read that started before the transition.
      revision++;
    }
    inspect();
  }

  public void onInterrupt() {
    if (overlay != null) leave();
  }

  public boolean onUnbind(Intent intent) {
    pausePass();
    active = false;
    handler.removeCallbacksAndMessages(null);
    dismiss();
    return super.onUnbind(intent);
  }

  public void onDestroy() {
    pausePass();
    active = false;
    handler.removeCallbacksAndMessages(null);
    dismiss();
    if (db != null) {
      db.prefs.unregisterOnSharedPreferenceChangeListener(changed);
      db.close();
    }
    reader.shutdownNow();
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
    return null;
  }

  void pausePass() {
    if (passes != null) passes.foreground("", "", SystemClock.elapsedRealtime());
  }

  void reset() {
    pausePass();
    app = host = "";
    observedWindow = -1;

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
    if (overlay != null && granted(blockedRule)) {
      dismiss();
      return;
    }
    if (reading) {
      readAgain = true;
      return;
    }
    reading = true;
    int version = revision;
    String previous = host;
    int previousWindow = observedWindow;
    boolean sitePrompt = blockedRule != null && blockedRule.startsWith("@");
    int target = blockedWindow;
    boolean watching = overlay != null;
    // A busy foreground app can stall accessibility IPC for seconds. Never block the overlay on it.
    reader.execute(
        () -> {
          try {
            if (watching) {
              // The focused window may be our own editor. Inspect the application below it instead.
              for (AccessibilityWindowInfo win : getWindows()) {
                if (win.getType() != AccessibilityWindowInfo.TYPE_APPLICATION
                    || win.isInPictureInPictureMode()) continue;
                if (win.getId() == target) {
                  if (!sitePrompt) return;
                  // A redirect may finish while our editor has focus.
                  AccessibilityNodeInfo underlying = win.getRoot();
                  if (underlying == null) return;
                  String address = domain(underlying, "com.android.chrome");
                  if (address == null || address.equals(previous)) return;
                  handler.post(
                      () -> {
                        if (version == revision && overlay != null) {
                          reset();
                          inspect();
                        }
                      });
                  return;
                }
                break;
              }
              handler.post(
                  () -> {
                    if (version == revision && overlay != null) {
                      passes.leave(app, SystemClock.elapsedRealtime());
                      reset();
                    }
                  });
              return;
            }
            AccessibilityNodeInfo root = getRootInActiveWindow();
            if (root == null
                || root.getPackageName() == null
                || !foregroundWindow(root.getWindowId())) {
              handler.post(
                  () -> {
                    if (version == revision) {
                      last = 0;
                      gate.cancel();
                      pausePass();
                    }
                  });
              return;
            }
            String pkg = root.getPackageName().toString();
            int window = root.getWindowId();
            String address = domain(root, pkg);
            String site = address != null ? address : window == previousWindow ? previous : "";
            boolean capture =
                shots.enabled()
                    && shots.includes(pkg)
                    && (!shots.all() || getPackageManager().getLaunchIntentForPackage(pkg) != null);
            if (capture) {
              AccessibilityNodeInfo focus = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
              if (focus != null && focus.isPassword()) capture = false;
            }
            boolean eligible = capture;
            handler.post(
                () -> {
                  if (active && version == revision && overlay == null)
                    observe(pkg, site, window, eligible, address != null);
                });
          } catch (RuntimeException e) {
            android.util.Log.w("Timetrace", "Window unavailable", e);
            handler.post(
                () -> {
                  if (version == revision) reset();
                });
          } finally {
            handler.post(
                () -> {
                  reading = false;
                  if (readAgain && active) {
                    readAgain = false;
                    inspect();
                  }
                });
          }
        });
  }

  boolean foregroundWindow(int id) {
    for (AccessibilityWindowInfo window : getWindows()) {
      if (window.getId() == id)
        return window.getType() == AccessibilityWindowInfo.TYPE_APPLICATION
            && window.isFocused()
            && !window.isInPictureInPictureMode();
    }
    return false;
  }

  boolean granted(String rule) {
    return rule != null && passes.allows(app, Passes.scope(rule));
  }

  void observe(String pkg, String site, int window, boolean eligible, boolean addressVisible) {
    if (pkg.equals(getPackageName())
        || pkg.equals("com.android.systemui")
        || pkg.equals("android")
        || !getSystemService(PowerManager.class).isInteractive()
        || getSystemService(KeyguardManager.class).isKeyguardLocked()) {
      reset();
      return;
    }
    long now = SystemClock.elapsedRealtime();
    if (passes.leaving(pkg, now)) return;
    LocalDate today = LocalDate.now();
    if (!today.equals(day)) {
      reset();
      usage.clear();
      day = today;
    }
    observedWindow = window;
    if (!app.equals(pkg) || !host.equals(site)) {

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
    passes.foreground(app, host, now);
    String blocked = null;
    for (String rule : db.rules()) {
      if (!db.matches(rule, app, host)) continue;
      int limit = db.limit(rule);
      if (elapsed > 0 && usage.containsKey(rule)) usage.put(rule, usage.get(rule) + elapsed);
      int used = usage.computeIfAbsent(rule, db::used);
      if (granted(rule)) continue;
      if (limit < 0) {
        blocked = rule;
        break;
      }
      if (used >= limit * 60) {
        if (blocked == null || rule.startsWith("@")) blocked = rule;
      }
    }
    // A cached host is useful for accounting, but is not evidence to open a new prompt.
    if (blocked != null && blocked.startsWith("@") && !addressVisible) {
      gate.cancel();
      return;
    }
    if (gate.ready(window, app, host, blocked, granted(blocked), now)) {
      pausePass();
      blockedWindow = window;
      blockedRule = blocked;
      ask(blocked);
    } else if (blocked != null) {
      handler.removeCallbacks(confirm);
      handler.postDelayed(confirm, BlockGate.settle(blocked));
    } else if (eligible) shots.tick(this, window, now);
  }

  void leave() {
    if (overlay == null) return;
    passes.leave(app, SystemClock.elapsedRealtime());
    reset();
    performGlobalAction(GLOBAL_ACTION_HOME);
  }

  void dismiss() {
    revision++;
    gate.cancel();
    blockedRule = null;
    handler.removeCallbacks(confirm);
    handler.removeCallbacks(timeout);
    LinearLayout current = overlay;
    if (current == null) return;
    overlay = null;
    chat = null;
    row = seconds = 0;
    last = 0;
    current.setVisibility(View.GONE);
    try {
      windows.removeView(current);
    } catch (IllegalArgumentException alreadyDetached) {
      android.util.Log.d("Timetrace", "Window already detached");
    }
  }

  void armTimeout() {
    handler.removeCallbacks(timeout);
    handler.postDelayed(timeout, 180000);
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
    overlay =
        new LinearLayout(theme) {
          public boolean dispatchKeyEvent(KeyEvent event) {
            if (event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
              if (event.getAction() == KeyEvent.ACTION_UP && overlay == this) leave();
              return true;
            }
            return super.dispatchKeyEvent(event);
          }

          public boolean dispatchTouchEvent(MotionEvent event) {
            if (event.getActionMasked() == MotionEvent.ACTION_DOWN) armTimeout();
            return super.dispatchTouchEvent(event);
          }
        };
    overlay.setOrientation(LinearLayout.VERTICAL);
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
    flex(text(top, "Лимит", 21));
    button(top, "На главный", this::leave);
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
        title, "Сегодня: " + Diary.duration(used) + (limit > 0 ? " из " + limit + " мин" : ""), 14);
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
              + "Что нужно сделать и сколько времени займёт?",
          false);
      text(chat, "Slava API получит чат, название приложения, цель, лимит и время.", 13);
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
      send.setContentDescription("Отправить");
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
            status.setText("Жду ответа…");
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
                    fail.accept("Не удалось прочитать ответ");
                    return;
                  }
                  history.add("Помощник: " + reply + " [" + minutes + " мин]");
                  message.setHint("Ответить…");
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
                          if (overlay != current) return;
                          passes.grant(app, Passes.scope(rule), minutes * 60000L);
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
            "Экстренный пропуск на 5 минут",
            () -> {
              passes.grant(app, "", 300000L);
              if (!host.isEmpty())
                for (String r : db.rules())
                  if (r.startsWith("@") && db.matches(r, app, host))
                    passes.grant(app, Passes.scope(r), 300000L);
              dismiss();
            });
    surface(emergency, 0, 24);
    emergency.setTextColor(muted(theme));
    try {
      windows.addView(overlay, params);
      armTimeout();
    } catch (WindowManager.BadTokenException e) {
      dismiss();
    }
  }
}
