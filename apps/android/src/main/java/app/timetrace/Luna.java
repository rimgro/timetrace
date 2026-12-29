package app.timetrace;

import android.content.Context;
import android.os.*;
import java.io.*;
import java.util.concurrent.*;
import java.util.function.Consumer;
import org.json.*;

final class Luna {
  private static final Executor workers = Executors.newFixedThreadPool(2);

  private static native String query(String key, String json);

  static void ask(Context context, Object data, Consumer<JSONObject> done, Consumer<String> error) {
    Context app = context.getApplicationContext();
    String json = data.toString();
    Handler main = new Handler(Looper.getMainLooper());
    workers.execute(
        () -> {
          try {
            String key = app.getSharedPreferences("luna", 0).getString("key", "").trim();
            if (key.isEmpty()) {
              try (BufferedReader reader =
                  new BufferedReader(new InputStreamReader(app.getAssets().open("slava.key")))) {
                key = reader.readLine().trim();
              } catch (IOException e) {
                main.post(() -> error.accept("Укажи ключ Slava API в Timetrace → Настройки"));
                return;
              }
            }
            System.loadLibrary("timetrace_mobile");
            JSONObject result = new JSONObject(query(key, json));
            main.post(
                () -> {
                  if (result.has("error")) error.accept(result.optString("error"));
                  else done.accept(result);
                });
          } catch (Exception | LinkageError e) {
            main.post(
                () -> error.accept("Не удалось запустить Luna: " + e.getClass().getSimpleName()));
          }
        });
  }
}
