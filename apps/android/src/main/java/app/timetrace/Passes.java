package app.timetrace;

import java.util.*;
import java.util.function.BiConsumer;

// A grant is a budget of foreground milliseconds, independent of the service lifetime.
final class Passes {
  private final Map<String, Long> remaining = new HashMap<>();
  private final BiConsumer<String, Long> save;
  private String activeApp = "", activeSite = "", leaving = "";
  private long sampledAt, retryAt;

  Passes(Map<String, ?> saved, BiConsumer<String, Long> save) {
    this.save = save;
    saved.forEach(
        (key, value) -> {
          if (value instanceof Long && (long) value > 0) remaining.put(key, (Long) value);
        });
  }

  void grant(String app, String site, long duration) {
    update(app + "/" + site, duration);
  }

  private void update(String key, long balance) {
    if (balance > 0) remaining.put(key, balance);
    else remaining.remove(key);
    save.accept(key, Math.max(0, balance));
  }

  private void charge(String key, long elapsed) {
    Long balance = remaining.get(key);
    if (balance != null && elapsed > 0) update(key, balance - elapsed);
  }

  void foreground(String app, String site, long now) {
    // Never charge a long gap with no observations (sleep, stalled window or service).
    long elapsed = Math.min(3000, now - sampledAt);
    if (!activeApp.isEmpty()) {
      charge(activeApp + "/", elapsed);
      // A limit on example.com also covers www.example.com and m.example.com.
      for (String domain = activeSite; !domain.isEmpty(); ) {
        charge(activeApp + "/" + domain, elapsed);
        int dot = domain.indexOf('.');
        if (dot < 0) break;
        domain = domain.substring(dot + 1);
      }
    }
    sampledAt = now;
    activeApp = app;
    activeSite = site;
  }

  boolean allows(String app, String site) {
    return remaining.containsKey(app + "/" + site);
  }

  static String scope(String rule) {
    return rule.startsWith("@") ? rule.substring(1) : "";
  }

  void leave(String app, long now) {
    leaving = app;
    retryAt = now + 2000;
  }

  boolean leaving(String pkg, long now) {
    if (!leaving.equals(pkg) || now >= retryAt) leaving = "";
    return !leaving.isEmpty();
  }

  void revoke(String rule, Set<String> members) {
    for (String key : new ArrayList<>(remaining.keySet())) {
      int split = key.indexOf('/');
      String app = key.substring(0, split), host = key.substring(split + 1);
      if (rule.startsWith("@")
          ? (host.equals(rule.substring(1)) || host.endsWith("." + rule.substring(1)))
          : host.isEmpty() && (rule.equals(":" + app) || members.contains(app))) update(key, 0);
    }
  }
}
