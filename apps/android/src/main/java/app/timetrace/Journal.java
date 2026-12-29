package app.timetrace;

import static app.timetrace.Main.*;

import android.app.AlertDialog;
import android.content.*;
import android.database.Cursor;
import android.widget.*;
import java.time.*;
import java.time.format.DateTimeFormatter;
import java.util.*;
import org.json.*;

final class Journal {
  static final long WINDOW = 900000L;
  static final Set<String> busy = new HashSet<>();
  static final String[] categories = {"work", "personal", "distraction", "system", "idle"};
  static final String[] labels = {"Работа", "Личное", "Отвлечения", "Система", "Простой"};
  final SharedPreferences store;
  final Diary db;

  Journal(Diary db) {
    this.db = db;
    store = db.context.getSharedPreferences("journal", 0);
  }

  // Keep the source sessions intact; only the inference copy is split.
  Map<Long, JSONArray> windows(LocalDate day) {
    Map<Long, JSONArray> out = new TreeMap<>();
    try (Cursor c = db.day(day)) {
      if (c.moveToLast())
        do {
          long start = c.getLong(0), end = start + 1000L * c.getInt(3);
          while (start < end) {
            long window = start / WINDOW * WINDOW;
            long stop = Math.min(end, window + WINDOW);
            int duration = (int) Math.round((stop - start) / 1000.0);
            if (duration > 0)
              out.computeIfAbsent(window, k -> new JSONArray())
                  .put(
                      new JSONArray()
                          .put(start)
                          .put(duration)
                          .put(db.label(c.getString(1)))
                          .put(c.getString(2)));
            start = stop;
          }
        } while (c.moveToPrevious());
    }
    return out;
  }

  void generate(LocalDate day, boolean force, Runnable done) {
    String key = day.toString();
    if (!busy.add(key)) return;
    Map<Long, JSONArray> rows = windows(day);
    rows.entrySet()
        .removeIf(
            entry -> {
              String id = key + ":" + entry.getKey();
              return store.getBoolean("lock:" + id, false)
                  || (!force
                      && (entry.getKey() + WINDOW > System.currentTimeMillis()
                          || entry
                              .getValue()
                              .toString()
                              .equals(store.getString("source:" + id, ""))));
            });
    process(key, rows.entrySet().iterator(), done);
  }

  void process(String key, Iterator<Map.Entry<Long, JSONArray>> queue, Runnable done) {
    if (!queue.hasNext()) {
      busy.remove(key);
      store.edit().remove("error:" + key).apply();
      done.run();
      return;
    }
    Map.Entry<Long, JSONArray> next = queue.next();
    String id = key + ":" + next.getKey();
    Luna.ask(
        db.context,
        next.getValue(),
        response -> {
          if (!store.getBoolean("lock:" + id, false)) {
            store
                .edit()
                .putString(id, response.optJSONArray("cards").toString())
                .putString("source:" + id, next.getValue().toString())
                .apply();
          }
          process(key, queue, done);
        },
        error -> {
          busy.remove(key);
          store.edit().putString("error:" + key, error).apply();
          done.run();
        });
  }

  static String clock(String iso) {
    return Instant.parse(iso)
        .atZone(ZoneId.systemDefault())
        .format(DateTimeFormatter.ofPattern("HH:mm"));
  }

  void render(Main main, LocalDate day) {
    LinearLayout page = main.page;
    text(page, "Дневник  ·  GPT-6 Luna", 22);
    text(
        page,
        "Для анализа в Slava API отправляются названия приложений, домены и время. Исходные записи"
            + " остаются на телефоне.",
        14);
    CheckBox auto = new CheckBox(main);
    auto.setText("Автоанализ каждые 15 минут");
    auto.setChecked(store.getBoolean("auto", false));
    auto.setOnCheckedChangeListener((v, on) -> store.edit().putBoolean("auto", on).apply());
    page.addView(auto);
    String key = day.toString();
    boolean running = busy.contains(key);
    button(
            page,
            running ? "Luna анализирует…" : "Собрать заново за день",
            () -> {
              generate(
                  day,
                  true,
                  () -> {
                    if (!main.isDestroyed() && main.tab == 0 && main.date.equals(day)) main.show(0);
                  });
              if (busy.contains(key)) main.show(0);
            })
        .setEnabled(!running);
    if (store.contains("error:" + key)) text(page, store.getString("error:" + key, ""), 15);
    Map<Integer, Integer> stats = new TreeMap<>();
    LinearLayout summary = column(main);
    page.addView(summary);
    for (String id : new TreeSet<>(store.getAll().keySet())) {
      if (!id.startsWith(key + ":")) continue;
      try {
        JSONArray cards = new JSONArray(store.getString(id, "[]"));
        for (int i = 0; i < cards.length(); i++) {
          JSONObject card = cards.getJSONObject(i);
          String start = card.getString("start"), end = card.getString("end");
          int cat = Arrays.asList(categories).indexOf(card.getString("category"));
          if (cat < 0) continue;
          stats.merge(
              cat,
              (int) Duration.between(Instant.parse(start), Instant.parse(end)).getSeconds(),
              Integer::sum);
          button(
              page,
              clock(start)
                  + " — "
                  + clock(end)
                  + "   ·   "
                  + labels[cat]
                  + (store.getBoolean("lock:" + id, false) ? "   🔒" : "")
                  + "\n"
                  + card.optString("title"),
              () -> edit(main, id, cards, card, cat));
          if (!card.optString("summary").isEmpty()) text(page, card.optString("summary"), 15);
        }
      } catch (JSONException ignored) {
      }
    }
    if (stats.isEmpty()) summary.setVisibility(android.view.View.GONE);
    stats.forEach((cat, sec) -> text(summary, labels[cat] + "   ·   " + Diary.duration(sec), 16));
  }

  void edit(Main main, String id, JSONArray cards, JSONObject card, int cat) {
    LinearLayout box = column(main);
    EditText title = input(box, "Заголовок");
    title.setText(card.optString("title"));
    Spinner spinner = new Spinner(main);
    spinner.setAdapter(
        new ArrayAdapter<>(main, android.R.layout.simple_spinner_dropdown_item, labels));
    spinner.setSelection(cat);
    box.addView(spinner);
    text(box, card.optString("summary"), 16);
    CheckBox lock = new CheckBox(main);
    lock.setText("Защитить эти 15 минут от перегенерации");
    lock.setChecked(store.getBoolean("lock:" + id, false));
    box.addView(lock);
    new AlertDialog.Builder(main)
        .setView(box)
        .setPositiveButton(
            "Сохранить",
            (d, w) -> {
              try {
                card.put("title", title.getText().toString())
                    .put("category", categories[spinner.getSelectedItemPosition()]);
                store
                    .edit()
                    .putString(id, cards.toString())
                    .putBoolean("lock:" + id, lock.isChecked())
                    .apply();
                main.show(0);
              } catch (JSONException ignored) {
              }
            })
        .setNegativeButton("Отмена", null)
        .show();
  }
}
