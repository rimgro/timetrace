package app.timetrace;

import static app.timetrace.Ui.*;

import android.app.*;
import android.content.*;
import android.os.Build;
import android.view.*;
import android.widget.*;
import java.util.*;
import org.json.*;

final class Setup {
  final Main main;
  final Map<String, String> installed;
  final Journal journal;
  final List<String> history = new ArrayList<>();
  final LinearLayout log;
  final ScrollView scroll;
  final Dialog dialog;
  final EditText message;
  final Button send;
  Button apply;

  static void open(Main m) {
    Apps.load(m, apps -> new Setup(m, apps));
  }

  Setup(Main m, Map<String, String> apps) {
    main = m;
    installed = apps;
    journal = new Journal(m.db);
    LinearLayout box = column(m);
    LinearLayout top = row(box);
    flex(text(top, "Настройка", 22));
    Button close = button(top, "Закрыть", () -> {});
    scroll = new ScrollView(m);
    box.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));
    log = column(m);
    pad(log, 0, 12);
    scroll.addView(log);
    text(
        log,
        "Slava API получит чат, список приложений и настройки. Снимки останутся на телефоне.",
        14);
    LinearLayout compose = row(box);
    message = input(compose, "Например, TikTok на 15 минут в день");
    message.setMaxLines(4);
    flex(message);
    gap(compose, 8);
    send = primary(compose, "↑", this::submit);
    send.setContentDescription("Отправить");
    dialog = Apps.screen(m, box);
    close.setOnClickListener(v -> dialog.dismiss());
  }

  void down() {
    scroll.post(() -> scroll.scrollTo(0, log.getHeight()));
  }

  JSONObject request() throws JSONException {
    Diary db = main.db;
    Shots shots = main.shots;
    JSONArray rules = new JSONArray();
    for (String r : db.rules()) {
      JSONObject rule = new JSONObject().put("id", r).put("minutes", db.limit(r));
      if (r.startsWith("#")) rule.put("apps", new JSONArray(db.members(r)));
      rules.put(rule);
    }
    return new JSONObject()
        .put("mode", "setup")
        .put("installed", new JSONObject(installed))
        .put("limits", rules)
        .put("focus", db.prefs.getString("focus", ""))
        .put("auto", journal.store.getBoolean("auto", false))
        .put("enabled", shots.enabled())
        .put("seconds", shots.interval())
        .put(
            "selection",
            new JSONObject().put("all", shots.all()).put("apps", new JSONArray(shots.apps())))
        .put("chat", new JSONArray(history));
  }

  void ready() {
    send.setEnabled(true);
    message.setEnabled(true);
    send.setText("↑");
    down();
  }

  void fail(String error, String prompt) {
    if (!dialog.isShowing()) return;
    history.remove(history.size() - 1);
    message.setText(prompt);
    text(log, error, 14);
    ready();
  }

  void submit() {
    String prompt = message.getText().toString().trim();
    if (prompt.isEmpty()) return;
    if (apply != null) apply.setVisibility(View.GONE);
    message.setText("");
    message.setEnabled(false);
    send.setEnabled(false);
    send.setText("…");
    history.add("Я: " + prompt);
    TextView mine = text(log, prompt, 16);
    mine.setGravity(Gravity.END);
    mine.setLayoutParams(new LinearLayout.LayoutParams(-1, -2));
    down();
    try {
      Luna.ask(
          main,
          request(),
          answer -> {
            if (!dialog.isShowing() || main.isDestroyed()) return;
            try {
              String reply = answer.getString("reply").trim();
              JSONObject changes = answer.getJSONObject("changes");
              Plan plan =
                  new Plan(
                      changes,
                      installed,
                      main.db.rules(),
                      main.shots.enabled(),
                      main.shots.all(),
                      main.shots.apps(),
                      Build.VERSION.SDK_INT);
              if (reply.isEmpty() && plan.lines.isEmpty()) throw new JSONException("empty");
              history.add("Предложение: " + answer);
              LinearLayout box = card(log);
              if (!reply.isEmpty()) text(box, reply, 16);
              if (!plan.lines.isEmpty()) {
                for (String line : plan.lines) text(box, line, 15);
                gap(box, 8);
                apply =
                    primary(
                        box,
                        "Применить",
                        () -> {
                          plan.save(main, journal);
                          dialog.dismiss();
                          main.show(main.tab);
                          main.toast("Настройки сохранены");
                        });
              }
              ready();
            } catch (JSONException | IllegalArgumentException ex) {
              fail("Не удалось проверить настройки. Уточни запрос.", prompt);
            }
          },
          error -> fail(error, prompt));
    } catch (JSONException ex) {
      fail("Не удалось прочитать настройки.", prompt);
    }
  }
}
