package app.timetrace;

import static app.timetrace.Ui.*;

import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.database.Cursor;
import android.graphics.*;
import android.os.*;
import android.provider.Settings;
import android.view.*;
import android.widget.*;
import java.io.File;
import java.time.*;
import java.time.format.DateTimeFormatter;
import java.util.*;

public class Main extends Activity {
  Diary db;
  Shots shots;
  LinearLayout page;
  LocalDate date = LocalDate.now();
  int tab;
  boolean raw = true;
  static final Locale RU = new Locale("ru");
  static final String[] tabs = {"Дневник", "Неделя", "Лимиты", "Настройки"};

  protected void onCreate(Bundle b) {
    super.onCreate(b);
    db = new Diary(this);
    shots = new Shots(this);
    getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
    if (b != null) {
      tab = b.getInt("tab");
      date = LocalDate.parse(b.getString("date"));
      raw = b.getBoolean("raw");
    }
  }

  protected void onSaveInstanceState(Bundle b) {
    super.onSaveInstanceState(b);
    b.putInt("tab", tab);
    b.putString("date", date.toString());
    b.putBoolean("raw", raw);
  }

  protected void onResume() {
    super.onResume();
    show(tab);
  }

  protected void onDestroy() {
    db.close();
    super.onDestroy();
  }

  static void insets(View root) {
    if (Build.VERSION.SDK_INT >= 35) {
      int p = root.getPaddingLeft();
      root.setOnApplyWindowInsetsListener(
          (v, i) -> {
            Insets a =
                i.getInsets(
                    WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout()
                        | WindowInsets.Type.ime());
            v.setPadding(p + a.left, p + a.top, p + a.right, p + a.bottom);
            return i;
          });
    }
  }

  void show(int n) {
    tab = n;
    LinearLayout root = column(this);
    pad(root, 0, 0);
    insets(root);
    root.setBackgroundColor(bg(this));
    ScrollView scroll = new ScrollView(this);
    root.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
    page = column(this);
    scroll.addView(page);
    LinearLayout nav = row(root);
    nav.setBackgroundColor(panel(this));
    pad(nav, 4, 8);
    for (int i = 0; i < 4; i++) destination(nav, i);
    setContentView(root);
    LinearLayout header = row(page);
    text(header, tabs[n], 30);
    gap(header, 8);
    flex(stack(header));
    if (n == 0) {
      Button today =
          button(
              header,
              "Сегодня",
              () -> {
                date = LocalDate.now();
                show(0);
              });
      today.setVisibility(date.equals(LocalDate.now()) ? View.GONE : View.VISIBLE);
    }
    if (!Watch.active) {
      LinearLayout help = card(page);
      text(help, "Учёт времени выключен", 18);
      text(
          help,
          "В специальных возможностях включи Timetrace. Сервис видит активное приложение и адрес"
              + " Chrome, сохраняет домен и время. Снимки включаются отдельно.",
          14);
      gap(help, 8);
      primary(
          help,
          "Включить учёт",
          () -> startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)));
    }
    if (n == 3) {
      shots.settings(this);
      new Journal(db).settings(this);
      key();
      return;
    }
    if (n == 2) {
      focus();
      limits();
      return;
    }
    if (n == 0) day();
    else week();
  }

  void destination(LinearLayout nav, int i) {
    LinearLayout item = stack(nav);
    flex(item);
    item.setGravity(Gravity.CENTER);
    boolean on = i == tab;
    int color = on ? accent(this) : muted(this);
    View glyph =
        new View(this) {
          protected void onDraw(Canvas c) {
            float d = getWidth() / 64f;
            c.scale(d, d);
            c.translate(20, 5);
            Paint p = new Paint(1);
            p.setColor(color);
            p.setStrokeWidth(2);
            p.setStrokeCap(Paint.Cap.ROUND);
            p.setStyle(Paint.Style.STROKE);
            switch (i) {
              case 0:
                c.drawRoundRect(4, 3, 20, 21, 4, 4, p);
                c.drawLine(9, 4, 9, 20, p);
                c.drawLine(13, 9, 16, 9, p);
                break;
              case 1:
                for (int j = 0; j < 3; j++) {
                  p.setStrokeWidth(4);
                  c.drawLine(5 + j * 7, new int[] {13, 5, 9}[j], 5 + j * 7, 19, p);
                }
                break;
              case 2:
                c.drawCircle(12, 12, 9, p);
                c.drawLine(12, 7, 12, 12, p);
                c.drawLine(12, 12, 16, 14, p);
                break;
              default:
                for (int j = 0; j < 2; j++) {
                  int y = 7 + 10 * j, x = 8 + 8 * j;
                  c.drawLine(3, y, x - 3, y, p);
                  c.drawLine(x + 3, y, 21, y, p);
                  c.drawCircle(x, y, 3, p);
                }
            }
          }
        };
    item.addView(glyph, dp(this, 64), dp(this, 34));
    if (on) glyph.setBackground(shape(this, tint(this), 18));
    text(item, tabs[i], 12).setTextColor(color);
    item.setSelected(on);
    item.setOnClickListener(v -> show(i));
  }

  void focus() {
    String focus = db.prefs.getString("focus", "");
    LinearLayout box = card(page);
    text(box, "В фокусе", 13);
    text(box, focus.isEmpty() ? "Задать цель на сегодня  +" : focus, 18);
    box.setOnClickListener(
        v -> {
          LinearLayout l = column(this);
          text(l, "Что сейчас важно?", 21);
          gap(l, 8);
          EditText e = input(l, "Моя цель");
          e.setText(focus);
          dialog(
              new AlertDialog.Builder(this)
                  .setView(l)
                  .setNegativeButton("Отмена", null)
                  .setPositiveButton(
                      "Сохранить",
                      (d, w) -> {
                        db.prefs.edit().putString("focus", e.getText().toString().trim()).apply();
                        show(tab);
                      }));
        });
  }

  static class Session {
    long id, start;
    String app, host;
    int sec;

    Session(Cursor c) {
      start = c.getLong(0);
      app = c.getString(1);
      host = c.getString(2);
      sec = c.getInt(3);
      id = c.getLong(4);
    }
  }

  void day() {
    gap(page, 10);
    LinearLayout nav = row(page);
    button(
            nav,
            "‹",
            () -> {
              date = date.minusDays(1);
              show(0);
            })
        .setContentDescription("Предыдущий день");
    TextView label = text(nav, date.format(DateTimeFormatter.ofPattern("EEE, d MMMM", RU)), 18);
    flex(label);
    label.setGravity(Gravity.CENTER);
    label.setOnClickListener(
        v -> {
          DatePickerDialog picker =
              new DatePickerDialog(
                  this,
                  (d, y, m, a) -> {
                    date = LocalDate.of(y, m + 1, a);
                    show(0);
                  },
                  date.getYear(),
                  date.getMonthValue() - 1,
                  date.getDayOfMonth());
          picker.getDatePicker().setMaxDate(System.currentTimeMillis());
          picker.show();
        });
    Button next =
        button(
            nav,
            "›",
            () -> {
              date = date.plusDays(1);
              show(0);
            });
    next.setContentDescription("Следующий день");
    next.setEnabled(date.isBefore(LocalDate.now()));
    if (!next.isEnabled()) next.setAlpha(.35f);
    List<Session> entries = new ArrayList<>();
    Map<String, Integer> totals = new HashMap<>();
    int[] hours = new int[24];
    int sum = 0;
    try (Cursor c = db.day(date)) {
      while (c.moveToNext()) {
        Session s = new Session(c);
        entries.add(s);
        totals.merge(s.app, s.sec, Integer::sum);
        sum += s.sec;
        ZonedDateTime t = Instant.ofEpochMilli(s.start).atZone(ZoneId.systemDefault());
        for (int left = s.sec; left > 0; ) {
          int part = Math.min(left, 3600 - t.toLocalTime().toSecondOfDay() % 3600);
          hours[t.getHour()] += part;
          t = t.plusSeconds(part);
          left -= part;
        }
      }
    }
    summary(hours, sum, false);
    if (date.equals(LocalDate.now())) focus();
    gap(page, 16);
    LinearLayout modes = row(page);
    flex(
        (raw
            ? primary(modes, "Хронология", () -> {})
            : button(
                modes,
                "Хронология",
                () -> {
                  raw = true;
                  show(0);
                })));
    gap(modes, 6);
    flex(
        (!raw
            ? primary(modes, "Сводка Luna", () -> {})
            : button(
                modes,
                "Сводка Luna",
                () -> {
                  raw = false;
                  show(0);
                })));
    if (entries.isEmpty()) {
      LinearLayout empty = card(page);
      text(empty, "Пока нет записей", 19);
      text(
          empty,
          date.equals(LocalDate.now())
              ? "Здесь появятся приложения, время и снимки экрана. Автозахват можно включить в"
                    + " настройках."
              : "За этот день нет сохранённых сессий.",
          15);
      return;
    }
    LinearLayout feed = stack(page);
    LocalDate current = date;
    Shots.io.execute(
        () -> {
          Map<Long, List<File>> frames = new HashMap<>();
          List<File> ordered = new ArrayList<>();
          long from = current.atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli(),
              until =
                  current
                      .plusDays(1)
                      .atStartOfDay(ZoneId.systemDefault())
                      .toInstant()
                      .toEpochMilli();
          for (File f : shots.files()) {
            long ts = Shots.time(f);
            if (ts < from || ts >= until) continue;
            ordered.add(f);
            String name = f.getName();
            long id = Long.parseLong(name.substring(name.indexOf('_') + 1, name.indexOf('.')));
            frames.computeIfAbsent(id, k -> new ArrayList<>()).add(f);
          }
          runOnUiThread(
              () -> {
                if (isDestroyed() || feed.getParent() != page) return;
                if (raw) timeline(feed, entries, frames, 0);
                else new Journal(db).render(this, current, ordered);
              });
        });
    if (raw) ranking(totals, sum);
  }

  void timeline(LinearLayout feed, List<Session> entries, Map<Long, List<File>> frames, int start) {
    int end = Math.min(entries.size(), start + 24);
    for (int i = start; i < end; i++) {
      Session s = entries.get(i);
      LinearLayout box = card(feed), line = row(box);
      icon(line, s.app, 36);
      LinearLayout titles = stack(line);
      flex(titles);
      text(titles, s.host.isEmpty() ? db.label(s.app) : s.host, 16)
          .setTypeface(Typeface.DEFAULT_BOLD);
      text(
          titles,
          Instant.ofEpochMilli(s.start)
                  .atZone(ZoneId.systemDefault())
                  .format(DateTimeFormatter.ofPattern("HH:mm:ss"))
              + (s.host.isEmpty() ? "" : "  ·  Chrome"),
          13);
      text(line, Diary.duration(s.sec), 14).setTextColor(accent(this));
      Shots.strip(this, box, frames.get(s.id));
    }
    if (end < entries.size()) {
      gap(feed, 10);
      Button more = button(feed, "Ещё записи  ·  " + (entries.size() - end), () -> {});
      more.setOnClickListener(
          v -> {
            feed.removeView(v);
            timeline(feed, entries, frames, end);
          });
    }
  }

  void summary(int[] values, int sum, boolean week) {
    LinearLayout box = card(page);
    text(box, week ? "За последние 7 дней" : "Экранное время", 14);
    text(box, Diary.duration(sum), 32);
    gap(box, 10);
    LinearLayout graph = row(box);
    int max = Math.max(1, Arrays.stream(values).max().orElse(0));
    for (int i = 0; i < values.length; i++) {
      int j = i;
      LinearLayout cell = stack(graph);
      flex(cell);
      cell.setGravity(Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
      int h = 3 + Math.round(61f * values[i] / max);
      gap(cell, 64 - h);
      View bar = new View(this);
      bar.setBackground(shape(this, values[i] == 0 ? tint(this) : accent(this), 6));
      cell.addView(bar, dp(this, week ? 20 : 7), dp(this, h));
      if (week) {
        LocalDate d = LocalDate.now().minusDays(6 - i);
        text(cell, d.format(DateTimeFormatter.ofPattern("EE", RU)), 12);
        cell.setOnClickListener(
            v -> {
              date = d;
              show(0);
            });
      } else cell.setOnClickListener(v -> toast(j + ":00  ·  " + Diary.duration(values[j])));
    }
    if (!week) {
      LinearLayout axis = row(box);
      for (String s : new String[] {"00", "06", "12", "18"}) flex(text(axis, s, 12));
    }
  }

  void week() {
    int[] values = new int[7];
    Map<String, Integer> totals = new HashMap<>();
    for (int i = 0; i < 7; i++) {
      try (Cursor c = db.day(LocalDate.now().minusDays(6 - i))) {
        while (c.moveToNext()) {
          values[i] += c.getInt(3);
          totals.merge(c.getString(1), c.getInt(3), Integer::sum);
        }
      }
    }
    int sum = Arrays.stream(values).sum();
    summary(values, sum, true);
    LinearLayout box = card(page);
    for (int i = 6; i >= 0; i--) {
      LocalDate d = LocalDate.now().minusDays(6 - i);
      LinearLayout line = row(box);
      pad(line, 0, 10);
      flex(text(line, d.format(DateTimeFormatter.ofPattern("EEEE, d MMM", RU)), 16));
      text(line, Diary.duration(values[i]) + "   ›", 15);
      line.setOnClickListener(
          v -> {
            date = d;
            show(0);
          });
    }
    ranking(totals, sum);
  }

  void ranking(Map<String, Integer> totals, int sum) {
    if (totals.isEmpty()) return;
    heading(page, "Приложения");
    LinearLayout box = card(page);
    totals.entrySet().stream()
        .sorted(Map.Entry.<String, Integer>comparingByValue().reversed())
        .forEach(
            e -> {
              LinearLayout line = row(box);
              icon(line, e.getKey(), 30);
              flex(text(line, db.label(e.getKey()), 16));
              text(line, Diary.duration(e.getValue()), 14);
              bar(box, (float) e.getValue() / sum, accent(this));
              gap(box, 12);
            });
  }

  void key() {
    gap(page, 12);
    button(
        page,
        "GPT-6 Luna · ключ Slava API",
        () -> {
          EditText key = new EditText(this);
          key.setInputType(129);
          key.setHint("Оставь пустым для встроенного ключа");
          dialog(
              new AlertDialog.Builder(this)
                  .setTitle("Ключ Slava API")
                  .setView(key)
                  .setPositiveButton(
                      "Сохранить",
                      (d, w) ->
                          getSharedPreferences("luna", 0)
                              .edit()
                              .putString("key", key.getText().toString().trim())
                              .apply())
                  .setNegativeButton("Отмена", null));
        });
  }

  void limits() {
    heading(page, "Дневные лимиты");
    gap(page, 8);
    primary(page, "＋  Приложение или группа", () -> edit(null, false));
    gap(page, 8);
    button(page, "＋  Сайт в Chrome", () -> edit(null, true));
    for (String r : db.rules()) {
      int m = db.limit(r), used = db.used(r);
      LinearLayout box = card(page), line = row(box);
      if (r.startsWith(":")) icon(line, r.substring(1), 32);
      flex(text(line, db.title(r), 18));
      text(line, "Изменить", 13).setTextColor(accent(this));
      text(
          box,
          Diary.duration(used)
              + "   ·   "
              + (m < 0 ? "Доступ закрыт" : m == 0 ? "Вопрос при входе" : "из " + m + " мин"),
          14);
      if (m > 0) bar(box, used / (60f * m), used >= 60 * m ? CATS[2] : accent(this));
      box.setOnClickListener(v -> edit(r, r.startsWith("@")));
    }
  }

  void edit(String old, boolean site) {
    LinearLayout box = column(this);
    ScrollView scroll = new ScrollView(this);
    scroll.addView(box);
    text(box, site ? "Сайт в Chrome" : "Приложения", 22);
    gap(box, 10);
    EditText name = input(box, site ? "example.com" : "Название группы");
    if (old != null) name.setText(db.title(old));
    if (!site && old != null && old.startsWith(":")) name.setEnabled(false);
    text(
        box,
        "Минут в день до вопроса агента. 0 — при каждом входе. Общий бюджет на все выбранные"
            + " приложения.",
        15);
    EditText minutes = input(box, "Минуты");
    minutes.setInputType(2);
    minutes.setText("" + (old == null ? 30 : Math.max(0, db.limit(old))));
    CheckBox hard = new CheckBox(this);
    hard.setText("Блокировать без чата с Luna");
    hard.setChecked(old != null && db.limit(old) < 0);
    box.addView(hard);
    Set<String> selected = new HashSet<>();
    if (old != null) selected.addAll(db.members(old));
    if (!site && (old == null || old.startsWith("#"))) {
      PackageManager pm = getPackageManager();
      List<ResolveInfo> apps =
          pm.queryIntentActivities(
              new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0);
      apps.sort(new ResolveInfo.DisplayNameComparator(pm));
      Set<String> seen = new HashSet<>();
      for (ResolveInfo info : apps) {
        String p = info.activityInfo.packageName;
        if (!seen.add(p) || p.equals(getPackageName()) || p.equals("com.android.settings"))
          continue;
        CheckBox b = new CheckBox(this);
        b.setText(info.loadLabel(pm));
        b.setChecked(selected.contains(p));
        b.setOnCheckedChangeListener(
            (v, on) -> {
              if (on) selected.add(p);
              else selected.remove(p);
            });
        box.addView(b);
      }
    }
    AlertDialog.Builder builder =
        new AlertDialog.Builder(this)
            .setView(scroll)
            .setPositiveButton("Сохранить", null)
            .setNegativeButton("Отмена", null);
    if (old != null)
      builder.setNeutralButton(
          "Удалить",
          (d, w) -> {
            remove(old).apply();
            show(2);
          });
    AlertDialog dialog = dialog(builder);
    dialog
        .getButton(-1)
        .setOnClickListener(
            v -> {
              String s = name.getText().toString().trim();
              int m;
              try {
                m = hard.isChecked() ? -1 : Integer.parseInt(minutes.getText().toString());
              } catch (Exception e) {
                minutes.setError("0–1440");
                return;
              }
              if (m > 1440) {
                minutes.setError("0–1440");
                return;
              }
              if (!site && selected.isEmpty()) {
                toast("Выбери приложение");
                return;
              }
              String r =
                  site
                      ? "@" + Diary.host(s)
                      : selected.size() == 1 && (old == null || old.startsWith(":"))
                          ? ":" + selected.iterator().next()
                          : "#" + s;
              if (r.length() == 1) {
                toast("Введи " + (site ? "домен" : "название группы"));
                return;
              }
              if (!r.equals(old) && db.rules().contains(r)) {
                toast("Такое правило уже есть");
                return;
              }
              remove(old).putStringSet("apps:" + r, selected).putInt("limit:" + r, m).apply();
              dialog.dismiss();
              show(2);
            });
  }

  void toast(String s) {
    Toast.makeText(this, s, Toast.LENGTH_SHORT).show();
  }

  SharedPreferences.Editor remove(String r) {
    return db.prefs.edit().remove("limit:" + r).remove("apps:" + r);
  }
}
