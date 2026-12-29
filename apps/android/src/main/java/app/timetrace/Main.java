package app.timetrace;

import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.database.Cursor;
import android.os.Bundle;
import android.provider.Settings;
import android.view.*;
import android.widget.*;
import java.text.SimpleDateFormat;
import java.time.*;
import java.util.*;

public class Main extends Activity {
  Diary db;
  LinearLayout page;
  LocalDate date = LocalDate.now();
  int tab;

  static LinearLayout column(Context c) {
    LinearLayout l = new LinearLayout(c);
    l.setOrientation(LinearLayout.VERTICAL);
    int p = (int) (18 * c.getResources().getDisplayMetrics().density);
    l.setPadding(p, p, p, p);
    l.setBackgroundColor(0xfff4f6fb);
    return l;
  }

  static TextView text(LinearLayout l, String s, int size) {
    TextView t = new TextView(l.getContext());
    t.setText(s);
    t.setTextSize(size);
    t.setTextColor(0xff202842);
    t.setPadding(0, 14, 0, 14);
    l.addView(t);
    return t;
  }

  static Button button(LinearLayout l, String s, Runnable action) {
    Button b = new Button(l.getContext());
    b.setAllCaps(false);
    b.setText(s);
    b.setTextColor(0xff3546a2);
    b.setOnClickListener(v -> action.run());
    l.addView(b);
    return b;
  }

  static EditText input(LinearLayout l, String hint) {
    EditText e = new EditText(l.getContext());
    e.setHint(hint);
    e.setTextColor(0xff202842);
    e.setHintTextColor(0xff626982);
    l.addView(e);
    return e;
  }

  protected void onCreate(Bundle b) {
    super.onCreate(b);
    db = new Diary(this);
  }

  protected void onResume() {
    super.onResume();
    show(tab);
  }

  protected void onDestroy() {
    db.close();
    super.onDestroy();
  }

  void show(int n) {
    tab = n;
    ScrollView scroll = new ScrollView(this);
    page = column(this);
    scroll.addView(page);
    setContentView(scroll);
    if (android.os.Build.VERSION.SDK_INT >= 35)
      getWindow()
          .getDecorView()
          .setOnApplyWindowInsetsListener(
              (v, i) -> {
                scroll.setPadding(
                    0, i.getSystemWindowInsetTop(), 0, i.getSystemWindowInsetBottom());
                return i;
              });
    text(page, "Timetrace", 30);
    LinearLayout nav = new LinearLayout(this);
    page.addView(nav);
    button(nav, "День", () -> show(0));
    button(nav, "Неделя", () -> show(1));
    button(nav, "Лимиты", () -> show(2));
    if (!Watch.active) {
      text(
          page,
          "Для дневника и лимитов включи Timetrace в специальных возможностях. Сервис видит"
              + " активное приложение и читает адресную строку Chrome. На устройстве сохраняются"
              + " приложение, домен и время.",
          15);
      button(
          page,
          "Открыть специальные возможности",
          () -> startActivity(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)));
    }
    String focus = db.prefs.getString("focus", "");
    button(
        page,
        focus.isEmpty() ? "＋ Задать фокус" : "Фокус: " + focus,
        () -> {
          EditText e = new EditText(this);
          e.setText(focus);
          new AlertDialog.Builder(this)
              .setTitle("Что сейчас важно?")
              .setView(e)
              .setPositiveButton(
                  "Сохранить",
                  (d, w) -> {
                    db.prefs.edit().putString("focus", e.getText().toString().trim()).apply();
                    show(tab);
                  })
              .show();
        });
    if (n == 2) {
      limits();
      return;
    }
    Map<String, Integer> totals = new HashMap<>();
    List<String> timeline = new ArrayList<>();
    if (n == 0) {
      LinearLayout row = new LinearLayout(this);
      page.addView(row);
      button(
          row,
          "‹",
          () -> {
            date = date.minusDays(1);
            show(0);
          });
      text(row, date.toString(), 18);
      button(
              row,
              "›",
              () -> {
                date = date.plusDays(1);
                show(0);
              })
          .setEnabled(date.isBefore(LocalDate.now()));
    }
    int sum = 0;
    SimpleDateFormat time = new SimpleDateFormat("HH:mm", Locale.getDefault());
    for (int i = 0; i < (n == 0 ? 1 : 7); i++) {
      LocalDate day = n == 0 ? date : LocalDate.now().minusDays(i);
      int daily = 0;
      try (Cursor c = db.day(day)) {
        while (c.moveToNext()) {
          String app = c.getString(1), host = c.getString(2);
          int sec = c.getInt(3);
          totals.merge(app, sec, Integer::sum);
          daily += sec;
          if (n == 0)
            timeline.add(
                time.format(new Date(c.getLong(0)))
                    + "   "
                    + (host.isEmpty() ? db.label(app) : host)
                    + "   ·   "
                    + Diary.duration(sec));
        }
      }
      sum += daily;
      if (n == 1)
        button(
            page,
            day + "     " + Diary.duration(daily),
            () -> {
              date = day;
              show(0);
            });
    }
    text(page, "Всего   " + Diary.duration(sum), 24);
    totals.entrySet().stream()
        .sorted(Map.Entry.<String, Integer>comparingByValue().reversed())
        .forEach(
            e -> text(page, db.label(e.getKey()) + "   ·   " + Diary.duration(e.getValue()), 16));
    if (n == 0) {
      new Journal(db).render(this, date);
      text(page, "Хронология", 22);
      for (String s : timeline) text(page, s, 15);
    }
  }

  void limits() {
    button(
        page,
        "GPT-6 Luna · ключ Slava API",
        () -> {
          EditText key = new EditText(this);
          key.setInputType(129);
          key.setHint("Оставь пустым для встроенного ключа");
          new AlertDialog.Builder(this)
              .setView(key)
              .setPositiveButton(
                  "Сохранить",
                  (d, w) ->
                      getSharedPreferences("luna", 0)
                          .edit()
                          .putString("key", key.getText().toString().trim())
                          .apply())
              .setNegativeButton("Отмена", null)
              .show();
        });
    button(page, "＋ Приложение или группа", () -> edit(null, false));
    button(page, "＋ Сайт в Chrome", () -> edit(null, true));
    for (String r : db.rules()) {
      int m = db.limit(r);
      button(
          page,
          db.title(r)
              + "  ·  "
              + Diary.duration(db.used(r))
              + " / "
              + (m < 0 ? "запрет" : m == 0 ? "спрашивать всегда" : m + " мин в день"),
          () -> edit(r, r.startsWith("@")));
    }
  }

  void edit(String old, boolean site) {
    LinearLayout box = column(this);
    ScrollView scroll = new ScrollView(this);
    scroll.addView(box);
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
    hard.setText("Полный запрет без пропуска");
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
    AlertDialog dialog = builder.show();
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
