package app.timetrace;

import java.util.*;

// A pass belongs to its target, not the current accessibility window.
final class Passes {
  private final Map<String, Long> deadlines = new HashMap<>();
  private String leaving = "";
  private long retryAt;

  void grant(String app, String site, long until) {
    deadlines.put(app + "/" + site, until);
  }

  boolean allows(String app, String site, long now) {
    String key = app + "/" + site;
    Long end = deadlines.get(key);
    if (end == null) return false;
    if (now < end) return true;
    deadlines.remove(key);
    return false;
  }

  void leave(String app, long now) {
    leaving = app;
    retryAt = now + 2000;
  }

  boolean leaving(String pkg, long now) {
    if (!leaving.equals(pkg) || now >= retryAt) leaving = "";
    return !leaving.isEmpty();
  }

  void clear() {
    deadlines.clear();
  }
}
