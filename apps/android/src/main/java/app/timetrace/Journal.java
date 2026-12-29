package app.timetrace;

import static app.timetrace.Ui.*;

import android.app.AlertDialog;
import android.content.*;
import android.database.Cursor;
import android.widget.*;
import java.io.File;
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

  void settings(Main main) {
    LinearLayout page = card(main.page);
    text(page, "GPT-6 Luna", 18);
    notice(page);
    Switch auto = new Switch(main);
    auto.setText("Анализ каждые 15 минут");
    auto.setChecked(store.getBoolean("auto", false));
    auto.setOnCheckedChangeListener((v, on) -> store.edit().putBoolean("auto", on).apply());
    pad(auto, 0, 10);
    page.addView(auto, -1, -2);
  }

  void notice(LinearLayout page) {
    text(
        page,
        "В Slava API уходят названия приложений, домены и время. Снимки остаются на телефоне.",
        14);
  }

  void render(Main main, LocalDate day, List<File> frames) {
    LinearLayout page = main.page;
    LinearLayout intro = card(page);
    notice(intro);
    gap(intro, 8);
    String key = day.toString();
    boolean running = busy.contains(key);
    button(
            intro,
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
    LinearLayout summary = card(page);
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
          LinearLayout box = card(page);
          LinearLayout line = row(box);
          android.view.View dot = new android.view.View(main);
          dot.setBackground(shape(main, CATS[cat], 6));
          line.addView(dot, dp(main, 10), dp(main, 10));
          gap(line, 7);
          flex(text(line, labels[cat], 13));
          text(line, clock(start) + " – " + clock(end), 13);
          text(box, card.optString("title"), 18);
          if (!card.optString("summary").isEmpty()) text(box, card.optString("summary"), 15);
          if (store.getBoolean("lock:" + id, false)) text(box, "Защищено от изменений", 12);
          long from = Instant.parse(start).toEpochMilli(), to = Instant.parse(end).toEpochMilli();
          List<File> images = new ArrayList<>();
          for (File f : frames) if (Shots.time(f) >= from && Shots.time(f) < to) images.add(f);
          Shots.strip(main, box, images);
          box.setOnClickListener(v -> edit(main, id, cards, card, cat));
        }
      } catch (JSONException ignored) {
      }
    }
    if (stats.isEmpty()) summary.setVisibility(android.view.View.GONE);
    int total = stats.values().stream().mapToInt(Integer::intValue).sum();
    stats.forEach(
        (cat, sec) -> {
          LinearLayout line = row(summary);
          flex(text(line, labels[cat], 15));
          text(line, Diary.duration(sec), 14);
          bar(summary, (float) sec / Math.max(1, total), CATS[cat]);
          gap(summary, 8);
        });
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
    dialog(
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
            .setNegativeButton("Отмена", null));
  }
}
