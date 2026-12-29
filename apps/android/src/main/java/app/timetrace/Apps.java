package app.timetrace;

import static app.timetrace.Ui.*;

import android.app.*;
import android.content.*;
import android.content.pm.*;
import android.text.*;
import android.view.*;
import android.widget.*;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.*;

final class Apps {
  static final Executor loader = Executors.newSingleThreadExecutor();

  static void load(Main m, Consumer<Map<String, String>> ready) {
    loader.execute(
        () -> {
          PackageManager pm = m.getPackageManager();
          Map<String, String> labels = new LinkedHashMap<>();
          for (ResolveInfo info :
              pm.queryIntentActivities(
                  new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)) {
            String pkg = info.activityInfo.packageName;
            if (!pkg.equals(m.getPackageName()) && !pkg.equals("com.android.settings"))
              labels.put(pkg, info.loadLabel(pm).toString());
          }
          m.runOnUiThread(
              () -> {
                if (!m.isDestroyed() && !m.isFinishing()) ready.accept(labels);
              });
        });
  }

  static Dialog screen(Main m, LinearLayout box) {
    Dialog d = new Dialog(m, R.style.Trace);
    d.setContentView(box);
    Main.insets(box);
    d.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
    d.show();
    return d;
  }

  // In all-apps mode the set stores exclusions, including across package installs.
  static void pick(
      Main m,
      boolean capture,
      boolean all,
      Set<String> initial,
      BiConsumer<Boolean, Set<String>> save) {
    Set<String> selected = new HashSet<>(initial);
    LinearLayout box = column(m);
    LinearLayout header = row(box);
    flex(text(header, capture ? "Снимки экрана" : "Приложения", 22));
    Button cancel = button(header, "Отмена", () -> {});
    gap(box, 12);
    EditText search = input(box, "Поиск по названию или пакету");
    search.setSingleLine();
    CheckBox every = new CheckBox(m);
    every.setText("Все приложения, включая новые");
    every.setChecked(all);
    every.setEnabled(false);
    if (capture) box.addView(every, -1, dp(m, 52));
    TextView state = text(box, "Загрузка…", 14);
    ListView list = new ListView(m);
    list.setDivider(null);
    box.addView(list, new LinearLayout.LayoutParams(-1, 0, 1));
    Button done = primary(box, "Сохранить", () -> {});
    done.setEnabled(false);
    Dialog dialog = screen(m, box);
    cancel.setOnClickListener(v -> dialog.dismiss());
    load(
        m,
        labels -> {
          if (!dialog.isShowing()) return;
          List<String> sorted = new ArrayList<>(labels.keySet());
          sorted.sort(Comparator.comparing(labels::get, String.CASE_INSENSITIVE_ORDER));
          List<String> visible = new ArrayList<>();
          Runnable update =
              () -> {
                state.setText(
                    visible.isEmpty()
                        ? "Ничего не найдено"
                        : (every.isChecked() ? "Исключено: " : "Выбрано: ") + selected.size());
              };
          BaseAdapter adapter =
              new BaseAdapter() {
                public int getCount() {
                  return visible.size();
                }

                public String getItem(int i) {
                  return visible.get(i);
                }

                public long getItemId(int i) {
                  return i;
                }

                public View getView(int i, View recycled, ViewGroup parent) {
                  String pkg = getItem(i);
                  LinearLayout line =
                      recycled == null ? new LinearLayout(m) : (LinearLayout) recycled;
                  line.removeAllViews();
                  line.setGravity(Gravity.CENTER_VERTICAL);
                  pad(line, 4, 8);
                  icon(line, pkg, 36);
                  LinearLayout name = stack(line);
                  flex(name);
                  text(name, labels.get(pkg), 16);
                  text(name, pkg, 12).setSingleLine();
                  CheckBox check = new CheckBox(m);
                  check.setChecked(every.isChecked() != selected.contains(pkg));
                  line.addView(check);
                  line.setOnClickListener(v -> check.toggle());
                  check.setContentDescription(labels.get(pkg));
                  check.setOnCheckedChangeListener(
                      (v, on) -> {
                        if (on != every.isChecked()) selected.add(pkg);
                        else selected.remove(pkg);
                        update.run();
                      });
                  return line;
                }
              };
          list.setAdapter(adapter);
          Runnable filter =
              () -> {
                String q = search.getText().toString().trim().toLowerCase(Locale.ROOT);
                visible.clear();
                for (String p : sorted)
                  if ((labels.get(p) + " " + p).toLowerCase(Locale.ROOT).contains(q))
                    visible.add(p);
                adapter.notifyDataSetChanged();
                update.run();
              };
          search.addTextChangedListener(
              new TextWatcher() {
                public void beforeTextChanged(CharSequence s, int a, int b, int c) {}

                public void onTextChanged(CharSequence s, int a, int b, int c) {
                  filter.run();
                }

                public void afterTextChanged(Editable s) {}
              });
          filter.run();
          every.setEnabled(true);
          every.setOnCheckedChangeListener(
              (v, on) -> {
                selected.clear();
                adapter.notifyDataSetChanged();
                update.run();
              });
          done.setEnabled(true);
          done.setOnClickListener(
              v -> {
                dialog.dismiss();
                save.accept(every.isChecked(), selected);
              });
        });
  }
}
