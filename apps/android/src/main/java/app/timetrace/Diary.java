package app.timetrace;

import android.content.*;
import android.database.*;
import android.database.sqlite.*;
import java.net.*;
import java.time.*;
import java.util.*;

class Diary extends SQLiteOpenHelper {
  final SharedPreferences prefs;
  final Context context;

  Diary(Context c) {
    super(c, "diary.db", null, 1);
    context = c;
    prefs = c.getSharedPreferences("limits", 0);
  }

  public void onCreate(SQLiteDatabase db) {
    db.execSQL("CREATE TABLE sessions(day TEXT,start INTEGER,app TEXT,host TEXT,seconds INTEGER)");
    db.execSQL("CREATE INDEX dates ON sessions(day)");
  }

  public void onUpgrade(SQLiteDatabase db, int a, int b) {}

  String label(String pkg) {
    try {
      android.content.pm.PackageManager pm = context.getPackageManager();
      return pm.getApplicationLabel(pm.getApplicationInfo(pkg, 0)).toString();
    } catch (Exception e) {
      return pkg;
    }
  }

  static String host(String raw) {
    try {
      String s = raw.trim().toLowerCase(Locale.ROOT);
      String h = new URL(s.contains("://") ? s : "https://" + s).getHost();
      return h.contains(".")
          ? IDN.toASCII(h, IDN.USE_STD3_ASCII_RULES).replaceFirst("\\.$", "")
          : "";
    } catch (Exception e) {
      return "";
    }
  }

  static String duration(int n) {
    return n < 60 ? n + " с" : (n >= 3600 ? n / 3600 + " ч " : "") + n / 60 % 60 + " мин";
  }

  Cursor day(LocalDate date) {
    return getReadableDatabase()
        .rawQuery(
            "SELECT start,app,host,seconds,rowid FROM sessions WHERE day=? ORDER BY rowid DESC",
            new String[] {date.toString()});
  }

  long record(long row, String app, String host, LocalDate date, int seconds) {
    ContentValues v = new ContentValues();
    v.put("seconds", seconds);
    SQLiteDatabase db = getWritableDatabase();
    if (row > 0) {
      db.update("sessions", v, "rowid=?", new String[] {"" + row});
      return row;
    }
    v.put("day", date.toString());
    v.put("start", System.currentTimeMillis() - seconds * 1000L);
    v.put("app", app);
    v.put("host", host);
    return db.insertOrThrow("sessions", null, v);
  }

  List<String> rules() {
    List<String> names = new ArrayList<>();
    for (String k : prefs.getAll().keySet()) if (k.startsWith("limit:")) names.add(k.substring(6));
    Collections.sort(names);
    return names;
  }

  Set<String> members(String rule) {
    return prefs.getStringSet("apps:" + rule, Collections.emptySet());
  }

  boolean matches(String rule, String app, String host) {
    if (rule.startsWith("@")) {
      String domain = rule.substring(1);
      return host.equals(domain) || host.endsWith("." + domain);
    }
    return members(rule).contains(app);
  }

  int used(String rule) {
    int total = 0;
    try (Cursor c = day(LocalDate.now())) {
      while (c.moveToNext())
        if (matches(rule, c.getString(1), c.getString(2))) total += c.getInt(3);
    }
    return total;
  }

  int limit(String rule) {
    return prefs.getInt("limit:" + rule, 0);
  }

  String title(String rule) {
    return rule.startsWith(":") ? label(rule.substring(1)) : rule.substring(1);
  }
}
