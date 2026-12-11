//! Native desktop launcher.
//!
//! On macOS the app bundle used to run a Bash script as `CFBundleExecutable`.
//! macOS then treated the app as Apple's bash for TCC purposes, so
//! Accessibility and Screen Recording grants were attributed to the wrong code
//! identity and never reached the capture engine. This launcher is a real
//! binary: it owns the engine and the UI, waits for the local API, and stops
//! the engine when the window closes. Windows uses the same executable from
//! the per-user install, where a native entry point also keeps console windows
//! from flashing for the console-subsystem engine and UI.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn main() {
    let here = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let data = data_dir();
    let logs = logs_dir();
    let _ = std::fs::create_dir_all(&data);
    let _ = std::fs::create_dir_all(&logs);

    let api = std::env::var("TIMETRACE_API").unwrap_or_else(|_| "http://127.0.0.1:7788".into());
    let (host, port) = endpoint(&api);
    let capture = std::env::var("TIMETRACE_CAPTURE").unwrap_or_else(|_| default_capture().into());

    let mut engine: Option<Child> = None;
    if !healthy(&host, port, Duration::from_millis(700)) {
        // Seed a synthetic day only for the mock backend, matching the old
        // launcher. Real capture starts empty rather than pretending demo cards.
        if capture == "mock" && !data.join(".seeded").exists() {
            let _ = command(&here.join("timetrace-engine"))
                .arg("--data-dir")
                .arg(&data)
                .arg("demo")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = std::fs::write(data.join(".seeded"), b"");

        match spawn_logged(
            &here.join("timetrace-engine"),
            &[
                "--data-dir",
                &data.to_string_lossy(),
                "run",
                "--capture",
                &capture,
            ],
            &logs.join("engine.log"),
        ) {
            Ok(child) => engine = Some(child),
            Err(err) => eprintln!("timetrace-engine: {err}"),
        }

        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            if healthy(&host, port, Duration::from_millis(300)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }

    let mut desktop = match spawn_logged(
        &here.join("timetrace-desktop"),
        &[],
        &logs.join("desktop.log"),
    ) {
        Ok(child) => child,
        Err(err) => {
            eprintln!("timetrace-desktop: {err}");
            if let Some(mut engine) = engine {
                let _ = engine.kill();
            }
            std::process::exit(1);
        }
    };
    let _ = desktop.wait();

    if let Some(mut engine) = engine {
        let _ = engine.kill();
        let _ = engine.wait();
    }
}

fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("TIMETRACE_DATA_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(target_os = "windows")]
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(dir).join("Timetrace");
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("Library/Application Support/Timetrace")
}

fn logs_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        data_dir().join("logs")
    } else {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("Library/Logs/Timetrace")
    }
}

fn default_capture() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else {
        "macos"
    }
}

fn command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // Without this the console-subsystem engine and desktop each open a
        // console window next to the launcher.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn spawn_logged(program: &Path, args: &[&str], log: &Path) -> std::io::Result<Child> {
    let out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?;
    let err = out.try_clone()?;
    command(program)
        .args(args)
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        .spawn()
}

fn endpoint(api: &str) -> (String, u16) {
    let rest = api
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    let mut parts = rest.split('/');
    let authority = parts.next().unwrap_or("127.0.0.1:7788");
    match authority.rsplit_once(':') {
        Some((host, port)) => (host.to_string(), port.parse().unwrap_or(7788)),
        None => (authority.to_string(), 7788),
    }
}

fn healthy(host: &str, port: u16, timeout: Duration) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(
        &format!("{host}:{port}")
            .parse()
            .unwrap_or_else(|_| ([127, 0, 0, 1], port).into()),
        timeout,
    ) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let req = format!("GET /health HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut body = String::new();
    let _ = stream.read_to_string(&mut body);
    body.contains("\"service\":\"timetrace\"")
}
