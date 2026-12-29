package app.timetrace;

import static app.timetrace.Ui.*;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.AccessibilityService.*;
import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.graphics.*;
import android.hardware.HardwareBuffer;
import android.os.*;
import android.view.*;
import android.view.accessibility.*;
import android.widget.*;
import java.io.*;
import java.time.*;
import java.time.format.DateTimeFormatter;
import java.util.*;
import java.util.concurrent.*;

final class Shots {
  static final ExecutorService io = Executors.newSingleThreadExecutor();
  final SharedPreferences prefs;
  final File dir;
  long last;
  boolean pending;

  Shots(Context c) {
    prefs = c.getSharedPreferences("capture", 0);
    dir = new File(c.getNoBackupFilesDir(), "frames");
  }

  int interval() {
    return prefs.getInt("seconds", 20);
  }

  Set<String> apps() {
    return prefs.getStringSet("apps", Collections.emptySet());
  }

  boolean enabled() {
    return prefs.getBoolean("enabled", false);
  }

  void tick(Watch w, AccessibilityNodeInfo root, long now) {
    if (Build.VERSION.SDK_INT < 34
        || pending
        || (last != 0 && now - last < interval() * 1000L)
        || w.row <= 0
        || !enabled()
        || !apps().contains(w.app)) return;
    AccessibilityNodeInfo focus = root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT);
    if (focus != null && focus.isPassword()) return;
    int window = root.getWindowId();
    String pkg = w.app;
    long session = w.row, stamp = System.currentTimeMillis();
    int generation = prefs.getInt("generation", 0);
    pending = true;
    last = now;
    try {
      w.takeScreenshotOfWindow(
          window,
          w.getMainExecutor(),
          new TakeScreenshotCallback() {
            public void onFailure(int code) {
              pending = false;
              prefs
                  .edit()
                  .putString(
                      "error",
                      code == AccessibilityService.ERROR_TAKE_SCREENSHOT_SECURE_WINDOW
                          ? "Последнее окно защищено от снимков."
                          : "Снимок не получен (код "
                              + code
                              + "). Проверь доступ в специальных возможностях.")
                  .apply();
            }

            public void onSuccess(ScreenshotResult result) {
              pending = false;
              HardwareBuffer buffer = result.getHardwareBuffer();
              AccessibilityNodeInfo current = w.getRootInActiveWindow();
              if (w.overlay != null
                  || w.row != session
                  || current == null
                  || current.getWindowId() != window
                  || !pkg.equals(String.valueOf(current.getPackageName()))
                  || w.getSystemService(KeyguardManager.class).isKeyguardLocked()
                  || !w.getSystemService(PowerManager.class).isInteractive()) {
                buffer.close();
                return;
              }
              io.execute(
                  () -> {
                    try (HardwareBuffer b = buffer) {
                      if (!enabled()
                          || generation != prefs.getInt("generation", 0)
                          || !apps().contains(pkg)) return;
                      Bitmap hardware = Bitmap.wrapHardwareBuffer(b, result.getColorSpace());
                      if (hardware == null) throw new IOException("Missing bitmap");
                      Bitmap raw = hardware.copy(Bitmap.Config.ARGB_8888, false);
                      hardware.recycle();
                      if (raw == null) throw new IOException("Missing pixels");
                      float scale = Math.min(1f, 1440f / Math.max(raw.getWidth(), raw.getHeight()));
                      Bitmap image =
                          Bitmap.createScaledBitmap(
                              raw,
                              Math.max(1, Math.round(raw.getWidth() * scale)),
                              Math.max(1, Math.round(raw.getHeight() * scale)),
                              true);
                      save(image, stamp, session);
                      prefs.edit().remove("error").apply();
                      if (image != raw) image.recycle();
                      raw.recycle();
                    } catch (IOException | RuntimeException e) {
                      prefs
                          .edit()
                          .putString("error", "Не удалось записать кадр. Проверь свободное место.")
                          .apply();
                      android.util.Log.w("Timetrace", "Frame unavailable", e);
                    }
                  });
            }
          });
    } catch (RuntimeException e) {
      pending = false;
      prefs.edit().putString("error", "Перезапусти Timetrace в специальных возможностях.").apply();
    }
  }

  void save(Bitmap image, long stamp, long session) throws IOException {
    dir.mkdirs();
    File temp = new File(dir, "pending");
    try {
      try (FileOutputStream out = new FileOutputStream(temp)) {
        if (!image.compress(Bitmap.CompressFormat.JPEG, 78, out)) throw new IOException("JPEG");
      }
      if (!temp.renameTo(new File(dir, stamp + "_" + session + ".jpg")))
        throw new IOException("Rename");
    } finally {
      if (temp.exists()) temp.delete();
    }
    long total = 0;
    File[] all = files();
    for (int i = all.length - 1; i >= 0; i--) {
      File f = all[i];
      total += f.length();
      if (total > 512L * 1024 * 1024) f.delete();
    }
  }

  File[] files() {
    File[] all = dir.listFiles((d, n) -> n.endsWith(".jpg"));
    if (all == null) return new File[0];
    Arrays.sort(all);
    return all;
  }

  static long time(File f) {
    return Long.parseLong(f.getName().split("_")[0]);
  }

  static String clock(File f) {
    return Instant.ofEpochMilli(time(f))
        .atZone(ZoneId.systemDefault())
        .format(DateTimeFormatter.ofPattern("HH:mm:ss"));
  }

  static void load(ImageView v, File f, int sample) {
    v.setTag(f);
    io.execute(
        () -> {
          if (v.getTag() != f) return;
          BitmapFactory.Options opt = new BitmapFactory.Options();
          opt.inSampleSize = sample;
          Bitmap b = BitmapFactory.decodeFile(f.getPath(), opt);
          v.post(
              () -> {
                if (v.getTag() == f) v.setImageBitmap(b);
              });
        });
  }

  static void strip(Main m, LinearLayout box, List<File> list) {
    if (list == null || list.isEmpty()) return;
    gap(box, 10);
    LinearLayout line = row(box);
    for (int i = 0; i < Math.min(4, list.size()); i++) {
      int index = i;
      File f = list.get(i);
      if (i > 0) gap(line, 6);
      LinearLayout item = stack(line);
      flex(item);
      ImageView v =
          new ImageView(m) {
            boolean requested;

            protected void onDraw(Canvas canvas) {
              if (!requested) {
                requested = true;
                load(this, f, 8);
              }
              super.onDraw(canvas);
            }
          };
      v.setBackground(shape(m, bg(m), 12));
      v.setClipToOutline(true);
      v.setScaleType(ImageView.ScaleType.CENTER_CROP);
      v.setContentDescription("Кадр в " + clock(f));
      item.addView(v, -1, dp(m, 105));
      text(item, i == 3 && list.size() > 4 ? "+" + (list.size() - 3) : clock(f), 11)
          .setGravity(Gravity.CENTER);
      item.setOnClickListener(x -> viewer(m, list, index));
    }
    for (int i = list.size(); i < 4; i++) flex(stack(line));
  }

  static void viewer(Main m, List<File> source, int pos) {
    List<File> frames = new ArrayList<>(source);
    Dialog d = new Dialog(m, android.R.style.Theme_Material_NoActionBar);
    d.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
    LinearLayout box = column(d.getContext());
    box.setBackgroundColor(Color.BLACK);
    LinearLayout top = row(box);
    TextView title = text(top, "", 16);
    title.setTextColor(Color.WHITE);
    flex(title);
    button(top, "Закрыть", d::dismiss).setTextColor(Color.WHITE);
    ImageView image = new ImageView(m);
    box.addView(image, new LinearLayout.LayoutParams(-1, 0, 1));
    LinearLayout controls = row(box);
    int[] at = {pos};
    Button prev = button(controls, "Назад", () -> {});
    gap(controls, 8);
    Button del = button(controls, "Удалить", () -> {});
    gap(controls, 8);
    Button next = button(controls, "Далее", () -> {});
    for (Button b : new Button[] {prev, del, next}) {
      flex(b);
      pad(b, 2, 8);
      b.setTextColor(Color.WHITE);
    }
    Runnable refresh =
        () -> {
          File f = frames.get(at[0]);
          load(image, f, 1);
          title.setText(clock(f) + "   ·   " + (at[0] + 1) + " / " + frames.size());
          prev.setEnabled(at[0] > 0);
          next.setEnabled(at[0] + 1 < frames.size());
          prev.setAlpha(prev.isEnabled() ? 1 : .35f);
          next.setAlpha(next.isEnabled() ? 1 : .35f);
        };
    prev.setOnClickListener(
        v -> {
          at[0]--;
          refresh.run();
        });
    next.setOnClickListener(
        v -> {
          at[0]++;
          refresh.run();
        });
    del.setOnClickListener(
        v -> {
          if (!frames.get(at[0]).delete()) {
            m.toast("Не удалось удалить кадр");
            return;
          }
          frames.remove(at[0]);
          d.setOnDismissListener(x -> m.show(0));
          if (frames.isEmpty()) d.dismiss();
          else {
            at[0] = Math.min(at[0], frames.size() - 1);
            refresh.run();
          }
        });
    image.setOnTouchListener(
        new View.OnTouchListener() {
          float start;

          public boolean onTouch(View v, MotionEvent e) {
            if (e.getAction() == 0) start = e.getX();
            if (e.getAction() == 1 && Math.abs(start - e.getX()) > dp(m, 48)) {
              Button b = start > e.getX() ? next : prev;
              if (b.isEnabled()) b.performClick();
            }
            return true;
          }
        });
    refresh.run();
    d.setContentView(box);
    Main.insets(box);
    d.show();
  }

  void settings(Main m) {
    LinearLayout box = card(m.page);
    text(box, "Снимки экрана", 18);
    if (Build.VERSION.SDK_INT < 34) {
      text(box, "Для съёмки отдельного окна нужен Android 14 или новее.", 14);
      return;
    }
    text(
        box,
        "Сервис снимает окно выбранного приложения, пока экран разблокирован. В кадр могут попасть"
            + " переписки. Фото хранятся только здесь, до 512 МБ. Старые кадры удаляются первыми."
            + " Luna их не получает.",
        14);
    Switch toggle = new Switch(m);
    toggle.setText("Автозахват");
    toggle.setChecked(enabled());
    pad(toggle, 0, 12);
    box.addView(toggle, -1, -2);
    toggle.setOnCheckedChangeListener(
        (v, on) -> {
          if (on && apps().isEmpty()) {
            toggle.setChecked(false);
            choose(m, true);
            return;
          }
          prefs.edit().putBoolean("enabled", on).apply();
        });
    LinearLayout times = row(box);
    for (int s : new int[] {10, 20, 60, 300}) {
      if (s != 10) gap(times, 5);
      String label = s < 60 ? s + " с" : s / 60 + " мин";
      Runnable set =
          () -> {
            prefs.edit().putInt("seconds", s).apply();
            m.show(3);
          };
      Button b = s == interval() ? primary(times, label, set) : button(times, label, set);
      pad(b, 1, 6);
      flex(b);
    }
    gap(box, 10);
    button(box, "Выбрать приложения  ·  " + apps().size(), () -> choose(m, false));
    gap(box, 10);
    TextView stats = text(box, "", 13);
    io.execute(
        () -> {
          File[] frames = files();
          long bytes = 0;
          for (File frame : frames) bytes += frame.length();
          String info =
              frames.length == 0
                  ? "Пока нет снимков"
                  : String.format(
                      Locale.getDefault(),
                      "Снимков: %d  ·  %.1f МБ\nПоследний кадр: %s",
                      frames.length,
                      bytes / 1048576d,
                      clock(frames[frames.length - 1]));
          m.runOnUiThread(() -> stats.setText(info));
        });
    if (enabled() && prefs.contains("error")) text(box, prefs.getString("error", ""), 14);
    gap(box, 8);
    button(
        box,
        "Удалить все снимки",
        () ->
            dialog(
                new AlertDialog.Builder(m)
                    .setTitle("Удалить все снимки?")
                    .setMessage("Записи дневника сохранятся.")
                    .setNegativeButton("Отмена", null)
                    .setPositiveButton(
                        "Удалить",
                        (d, w) -> {
                          prefs
                              .edit()
                              .putInt("generation", prefs.getInt("generation", 0) + 1)
                              .apply();
                          io.execute(
                              () -> {
                                boolean ok = true;
                                for (File f : files()) ok &= f.delete();
                                File tmp = new File(dir, "pending");
                                if (tmp.exists()) ok &= tmp.delete();
                                String msg = ok ? "Снимки удалены" : "Не все снимки удалены";
                                boolean cleared = ok;
                                m.runOnUiThread(
                                    () -> {
                                      m.toast(msg);
                                      if (cleared) stats.setText("Пока нет снимков");
                                    });
                              });
                        })));
  }

  void choose(Main m, boolean enable) {
    PackageManager pm = m.getPackageManager();
    List<ResolveInfo> list =
        pm.queryIntentActivities(
            new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0);
    list.sort(new ResolveInfo.DisplayNameComparator(pm));
    Map<String, String> labels = new LinkedHashMap<>();
    for (ResolveInfo info : list) {
      String p = info.activityInfo.packageName;
      if (!p.equals(m.getPackageName()) && !p.equals("com.android.settings"))
        labels.put(p, info.loadLabel(pm).toString());
    }
    String[] keys = labels.keySet().toArray(new String[0]);
    boolean[] checked = new boolean[keys.length];
    Set<String> selected = new HashSet<>(apps());
    for (int i = 0; i < keys.length; i++) checked[i] = selected.contains(keys[i]);
    dialog(
        new AlertDialog.Builder(m)
            .setTitle("Снимать только эти окна")
            .setMultiChoiceItems(
                labels.values().toArray(new String[0]),
                checked,
                (d, i, on) -> {
                  if (on) selected.add(keys[i]);
                  else selected.remove(keys[i]);
                })
            .setNegativeButton("Отмена", null)
            .setPositiveButton(
                "Сохранить",
                (d, w) -> {
                  prefs
                      .edit()
                      .putStringSet("apps", selected)
                      .putBoolean("enabled", !selected.isEmpty() && (enable || enabled()))
                      .apply();
                  m.show(3);
                }));
  }
}
