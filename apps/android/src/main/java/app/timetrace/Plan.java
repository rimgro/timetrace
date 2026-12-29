package app.timetrace;

import android.content.SharedPreferences;
import java.util.*;
import org.json.*;

// Parse the entire proposal before exposing Apply. Only typed settings are writable.
final class Plan {
  final List<String> lines = new ArrayList<>();
  final Map<String, Integer> limits = new LinkedHashMap<>();
  final Map<String, Set<String>> groups = new HashMap<>();
  String focus;
  Boolean auto, enabled, all;
  Integer seconds;
  Set<String> apps;

  static void check(boolean valid) throws JSONException {
    if (!valid) throw new JSONException("Invalid setting");
  }

  static void keys(JSONObject o, String... allowed) throws JSONException {
    Iterator<String> it = o.keys();
    while (it.hasNext()) check(Arrays.asList(allowed).contains(it.next()));
  }

  static boolean flag(JSONObject o, String name) throws JSONException {
    check(o.get(name) instanceof Boolean);
    return o.getBoolean(name);
  }

  static int number(JSONObject o, String name) throws JSONException {
    check(o.get(name) instanceof Integer);
    return o.getInt(name);
  }

  static Set<String> packages(JSONArray values, Map<String, String> installed)
      throws JSONException {
    Set<String> out = new LinkedHashSet<>();
    for (int i = 0; i < values.length(); i++) {
      String p = values.getString(i);
      check(installed.containsKey(p));
      out.add(p);
    }
    return out;
  }

  static String labels(Set<String> apps, Map<String, String> installed) {
    List<String> names = new ArrayList<>();
    for (String pkg : apps) names.add(installed.getOrDefault(pkg, pkg));
    return String.join(", ", names);
  }

  Plan(
      JSONObject c,
      Map<String, String> installed,
      List<String> existing,
      boolean capturing,
      boolean every,
      Set<String> selected,
      int sdk)
      throws JSONException {
    keys(c, "focus", "auto", "enabled", "seconds", "selection", "limits");
    if (c.has("focus")) {
      check(c.get("focus") instanceof String);
      focus = c.getString("focus").trim();
      check(focus.length() <= 300);
      lines.add(focus.isEmpty() ? "Убрать цель" : "Цель: " + focus);
    }
    if (c.has("auto")) {
      auto = flag(c, "auto");
      lines.add(
          auto
              ? "Отправлять названия приложений, домены и время в Slava API каждые 15 минут"
              : "Отключить автосводки");
    }
    if (c.has("enabled")) {
      enabled = flag(c, "enabled");
      lines.add(enabled ? "Включить снимки экрана" : "Выключить снимки экрана");
    }
    if (c.has("seconds")) {
      seconds = number(c, "seconds");
      check(Arrays.asList(10, 20, 60, 300).contains(seconds));
      lines.add("Интервал: " + seconds + " с");
    }
    if (c.has("selection")) {
      JSONObject sel = c.getJSONObject("selection");
      keys(sel, "all", "apps");
      all = flag(sel, "all");
      apps = packages(sel.getJSONArray("apps"), installed);
      every = all;
      selected = apps;
    }
    if (all != null || Boolean.TRUE.equals(enabled)) {
      check(!(enabled == null ? capturing : enabled) || every || !selected.isEmpty());
      lines.add(
          every
              ? (selected.isEmpty()
                  ? "Все приложения, включая новые"
                  : "Все приложения, кроме: " + labels(selected, installed))
              : "Снимки: " + labels(selected, installed));
    }
    if (enabled != null || seconds != null || all != null) check(sdk >= 34);
    if (c.has("limits")) {
      JSONArray rules = c.getJSONArray("limits");
      for (int i = 0; i < rules.length(); i++) {
        JSONObject rule = rules.getJSONObject(i);
        String id = rule.getString("id");
        check(id.length() > 1 && !limits.containsKey(id));
        String name = id.substring(1);
        if (rule.has("remove")) {
          keys(rule, "id", "remove");
          check(flag(rule, "remove") && existing.contains(id));
          lines.add("Убрать лимит: " + installed.getOrDefault(name, name));
          limits.put(id, null);
          continue;
        }
        Set<String> members = new LinkedHashSet<>();
        if (id.startsWith("#")) {
          keys(rule, "id", "minutes", "apps");
          check(!name.trim().isEmpty());
          members = packages(rule.getJSONArray("apps"), installed);
          check(!members.isEmpty());
          name += " (" + labels(members, installed) + ")";
        } else {
          keys(rule, "id", "minutes");
          if (id.startsWith(":")) {
            check(installed.containsKey(name));
            members.add(name);
            name = installed.get(name);
          } else check(id.startsWith("@") && name.equals(Diary.host(name)));
        }
        int limit = number(rule, "minutes");
        check(limit >= -1 && limit <= 1440);
        limits.put(id, limit);
        groups.put(id, members);
        lines.add(
            name
                + ": "
                + (limit < 0
                    ? "запрет"
                    : limit == 0 ? "спрашивать при входе" : limit + " мин в день"));
      }
    }
  }

  void save(Main main, Journal journal) {
    SharedPreferences.Editor prefs = main.db.prefs.edit();
    if (focus != null) prefs.putString("focus", focus);
    limits.forEach(
        (id, n) -> {
          if (n == null) prefs.remove("limit:" + id).remove("apps:" + id);
          else prefs.putInt("limit:" + id, n).putStringSet("apps:" + id, groups.get(id));
        });
    prefs.apply();
    if (auto != null) journal.store.edit().putBoolean("auto", auto).apply();
    SharedPreferences.Editor shots = main.shots.prefs.edit();
    if (enabled != null) shots.putBoolean("enabled", enabled);
    if (seconds != null) shots.putInt("seconds", seconds);
    if (all != null) shots.putBoolean("all", all).putStringSet("apps", apps);
    shots.apply();
  }
}
