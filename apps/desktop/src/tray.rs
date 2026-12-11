//! The menu-bar / notification-area icon.
//!
//! On macOS this is an `NSStatusItem`; on Windows a notification-area icon; on
//! Linux a StatusNotifierItem. The menu is intentionally flat and in Russian,
//! like the rest of the desktop client, and it works while the window is hidden.

use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::api::{Action, Screen};
use crate::state::AppState;

/// Adds the tray icon and returns it so `main` can keep it alive for the run.
pub fn install(handle: AppHandle<AppState>) -> Option<Tray> {
    let spec = TraySpec::new("com.rimgro.timetrace", "Timetrace", icon())
        .tooltip("Timetrace — дневник времени")
        .menu(menu());
    match Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token } => {
            if let Some(token) = token {
                handle.activate(token);
            }
            show(&handle);
        }
        TrayEvent::Menu(id) => match id.as_str() {
            "open" => show(&handle),
            "tick" => {
                handle.update(|s: &mut AppState, tx| {
                    if !s.fixture {
                        s.begin(Action::Tick);
                    }
                    tx.instant();
                });
            }
            "updates" => {
                handle.update(|s: &mut AppState, tx| {
                    s.updates.check(s.prefs.allow_prerelease);
                    tx.instant();
                });
            }
            "settings" => {
                handle.update(|s: &mut AppState, tx| {
                    s.go(Screen::Settings);
                    tx.instant();
                });
                show(&handle);
            }
            "quit" => handle.quit(),
            _ => {}
        },
        _ => {}
    }) {
        Ok(tray) => Some(tray),
        Err(err) => {
            eprintln!("timetrace-desktop: tray unavailable: {err}");
            None
        }
    }
}

fn show(handle: &AppHandle<AppState>) {
    // A menu-bar-only app has no Dock icon; bring it back with the window.
    #[cfg(target_os = "macos")]
    handle.set_dock_icon(true);
    handle.open();
}

fn menu() -> Vec<TrayItem> {
    vec![
        TrayItem::action("open", "Открыть Timetrace"),
        TrayItem::action("tick", "Разобрать сейчас"),
        TrayItem::action("updates", "Проверить обновления"),
        TrayItem::Separator,
        TrayItem::action("settings", "Настройки…"),
        TrayItem::Separator,
        TrayItem::action("quit", "Завершить Timetrace"),
    ]
}

/// A clock face: an amber disc with dark hands off macOS, an alpha-masked glyph
/// on macOS so the menu bar can tint it for light and dark.
fn icon() -> TrayIcon {
    const SIZE: u32 = 44;
    let center = (SIZE as f32 - 1.0) / 2.0;
    let mut pixels = vec![0_u8; (SIZE * SIZE * 4) as usize];
    let macos_template = cfg!(target_os = "macos");
    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = x as f32 - center;
            let py = y as f32 - center;
            let distance = (px * px + py * py).sqrt();
            let index = ((y * SIZE + x) * 4) as usize;
            if macos_template {
                let ring = (1.0 - (distance - 15.5).abs()).clamp(0.0, 1.0);
                let hour = segment(px, py, -0.87, -0.5, 9.0);
                let minute = segment(px, py, 0.87, -0.5, 13.0);
                let alpha = ring.max(hour).max(minute).clamp(0.0, 1.0);
                pixels[index..index + 4].copy_from_slice(&[255, 255, 255, (alpha * 255.0) as u8]);
            } else {
                let disc = (20.0 - distance).clamp(0.0, 1.0);
                if disc <= 0.0 {
                    continue;
                }
                let ring = (distance - 15.5).abs() <= 1.2;
                let hour = segment(px, py, -0.87, -0.5, 9.0) > 0.5;
                let minute = segment(px, py, 0.87, -0.5, 13.0) > 0.5;
                let ink = ring || hour || minute;
                let color = if ink { [17, 17, 22] } else { [216, 179, 106] };
                pixels[index..index + 4].copy_from_slice(&[
                    color[0],
                    color[1],
                    color[2],
                    (disc * 255.0) as u8,
                ]);
            }
        }
    }
    TrayIcon::rgba(SIZE, SIZE, pixels).template(macos_template)
}

/// Distance from `(x, y)` to the segment `origin + t * direction`, `t` in
/// `0..=length`, as a soft 1-pixel mask.
fn segment(x: f32, y: f32, dx: f32, dy: f32, length: f32) -> f32 {
    let projection = (x * dx + y * dy).clamp(0.0, length);
    let nearest_x = dx * projection;
    let nearest_y = dy * projection;
    (1.0 - (x - nearest_x).hypot(y - nearest_y))
        .clamp(0.0, 1.0)
        .min(1.0)
}
