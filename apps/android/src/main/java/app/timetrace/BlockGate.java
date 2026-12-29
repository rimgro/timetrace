package app.timetrace;

// A transition frame (launcher animation, recents, splash) must never open the chat.
final class BlockGate {
  static final long SETTLE_MS = 250;

  static long settle(String rule) {
    return rule.startsWith("@") ? 750 : SETTLE_MS;
  }

  private String candidate;
  private long first;

  void cancel() {
    candidate = null;
  }

  boolean ready(int window, String pkg, String host, String rule, boolean allowed, long now) {
    if (rule == null || allowed) {
      cancel();
      return false;
    }
    String key = window + "/" + pkg + "/" + host + "/" + rule;
    if (!key.equals(candidate) || now - first > 2000) {
      candidate = key;
      first = now;
      return false;
    }
    if (now - first < settle(rule)) return false;
    cancel();
    return true;
  }
}
