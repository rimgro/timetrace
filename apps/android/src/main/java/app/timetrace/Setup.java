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
        .put(
            "chat",
            new JSONArray(history.subList(Math.max(0, history.size() - 9), history.size())));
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
      propose(request(), prompt, false);
    } catch (JSONException ex) {
      fail("Не удалось прочитать настройки.", prompt);
    }
  }

  void propose(JSONObject data, String prompt, boolean retried) {
    Luna.ask(
        main,
        data,
        answer -> {
          if (!dialog.isShowing() || main.isDestroyed()) return;
          try {
            if (answer.optBoolean("invalidJson"))
              throw new JSONException("Нужен полный JSON с полями reply и changes.");
            String reply = answer.optString("reply", "").trim();
            JSONObject changes =
                answer.has("changes") ? answer.getJSONObject("changes") : new JSONObject();
            if (!answer.has("changes") && answer.length() != 1)
              throw new JSONException("Помести изменения в changes.");
            Map<String, Set<String>> existing = new HashMap<>();
            for (String id : main.db.rules()) existing.put(id, main.db.members(id));
            if (changes.has("limits")) {
              JSONArray rules = changes.getJSONArray("limits");
              for (int i = 0; i < rules.length(); i++) {
                JSONObject r = rules.getJSONObject(i);
                String id = r.getString("id");
                if (existing.containsKey(id)
                    && id.startsWith("#")
                    && r.has("apps")
                    && !r.has("minutes")
                    && !r.optBoolean("remove")) r.put("minutes", main.db.limit(id));
              }
            }
            Plan plan =
                new Plan(
                    changes,
                    installed,
                    existing,
                    main.shots.enabled(),
                    main.shots.all(),
                    main.shots.apps(),
                    Build.VERSION.SDK_INT);
            if (reply.isEmpty() && plan.lines.isEmpty()) throw new JSONException("Пустой ответ.");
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
            String reason = String.valueOf(ex.getMessage());
            if (reason.length() > 180) reason = "Неверный формат настроек.";
            if (!retried) {
              try {
                data.put("validationError", reason).put("rejected", answer);
                propose(data, prompt, true);
                return;
              } catch (JSONException ignored) {
              }
            }
            fail("Настройки не изменены. " + reason, prompt);
          }
        },
        error -> fail(error, prompt));
  }
}
