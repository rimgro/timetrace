//! Aggregate Raw Input locally. Never interpret a key, store a pointer position
//! or open an audio stream. Media queries run off the input message pump.
use chrono::Utc;
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use timetrace_core::{
    Engine,
    signals::{Input, Media, Player, Sample},
    util,
};
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Win32::{
        Foundation::CloseHandle,
        Media::Audio::{Endpoints::IAudioMeterInformation, *},
        System::{Com::*, Threading::*, WinRT::*},
        UI::{Input::*, WindowsAndMessaging::*},
    },
    core::{Interface, PWSTR, Result, w},
};

fn process(pid: u32) -> Result<String> {
    if pid == 0 {
        return Ok("System".into());
    }
    let mut path = [0u16; 1024];
    let mut n = path.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut n,
        );
        let _ = CloseHandle(handle);
        result?;
    }
    let path = String::from_utf16_lossy(&path[..n as usize]);
    Ok(path.rsplit('\\').next().unwrap_or_default().into())
}

fn sessions(engine: &Engine, flow: EDataFlow) -> Result<Vec<String>> {
    let mut apps = vec![];
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoints = devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        for i in 0..endpoints.GetCount()? {
            let device = endpoints.Item(i)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let list = manager.GetSessionEnumerator()?;
            for j in 0..list.GetCount()? {
                let session = list.GetSession(j)?;
                if session.GetState()? != AudioSessionStateActive {
                    continue;
                }
                if flow == eRender
                    && (session.cast::<ISimpleAudioVolume>()?.GetMute()?.as_bool()
                        || session.cast::<IAudioMeterInformation>()?.GetPeakValue()? < 0.0001)
                {
                    continue;
                }
                let app = process(session.cast::<IAudioSessionControl2>()?.GetProcessId()?)?;
                if !engine.is_excluded_app(&app) && !apps.contains(&app) {
                    apps.push(app);
                }
            }
        }
    }
    apps.sort();
    Ok(apps)
}

fn players(engine: &Engine, manager: &Manager) -> Result<Vec<Player>> {
    let mut out = vec![];
    let list = manager.GetSessions()?;
    for i in 0..list.Size()? {
        let s = list.GetAt(i)?;
        let app = s.SourceAppUserModelId()?.to_string();
        if engine.is_excluded_app(&app) {
            continue;
        }
        let state = match s.GetPlaybackInfo()?.PlaybackStatus()? {
            Status::Playing => "playing",
            Status::Paused => "paused",
            Status::Stopped => "stopped",
            _ => continue,
        };
        let props = s.TryGetMediaPropertiesAsync().and_then(|op| op.join()).ok();
        let title = props
            .as_ref()
            .and_then(|p| p.Title().ok())
            .unwrap_or_default()
            .to_string();
        let artist = props
            .as_ref()
            .and_then(|p| p.Artist().ok())
            .unwrap_or_default()
            .to_string();
        if engine.is_excluded_focus(&app, &title) || engine.is_excluded_focus(&app, &artist) {
            continue;
        }
        out.push(Player {
            app: util::clip(&app, 80),
            state: state.into(),
            title: util::clip(&title, 120),
            artist: util::clip(&artist, 60),
        });
    }
    Ok(out)
}

fn register() -> Result<()> {
    unsafe {
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!(""),
            Default::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?;
        let devices = [2, 6].map(|usage| RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: usage,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        });
        RegisterRawInputDevices(&devices, size_of::<RAWINPUTDEVICE>() as u32)
    }
}

fn drain(counts: &mut Input, enabled: bool) {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if enabled && msg.message == WM_INPUT {
                let mut raw = RAWINPUT::default();
                let mut size = size_of::<RAWINPUT>() as u32;
                let n = GetRawInputData(
                    HRAWINPUT(msg.lParam.0 as _),
                    RID_INPUT,
                    Some((&raw mut raw).cast()),
                    &mut size,
                    size_of::<RAWINPUTHEADER>() as u32,
                );
                if n != u32::MAX {
                    if raw.header.dwType == RIM_TYPEKEYBOARD.0 {
                        counts.keys +=
                            u32::from(raw.data.keyboard.Flags as u32 & RI_KEY_BREAK == 0);
                    } else if raw.header.dwType == RIM_TYPEMOUSE.0 {
                        let mouse = raw.data.mouse;
                        let buttons = mouse.Anonymous.Anonymous.usButtonFlags as u32;
                        counts.clicks += (buttons
                            & (RI_MOUSE_LEFT_BUTTON_DOWN
                                | RI_MOUSE_RIGHT_BUTTON_DOWN
                                | RI_MOUSE_MIDDLE_BUTTON_DOWN
                                | RI_MOUSE_BUTTON_4_DOWN
                                | RI_MOUSE_BUTTON_5_DOWN))
                            .count_ones();
                        counts.scroll +=
                            u32::from(buttons & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0);
                        counts.moves += u32::from(mouse.lLastX != 0 || mouse.lLastY != 0);
                    }
                }
            }
            DispatchMessageW(&msg);
        }
    }
}

fn allowed(engine: &Engine) -> bool {
    !engine.is_paused() && engine.config.capture.enabled && super::screen_locked() == Some(false)
}

pub fn start(engine: Arc<Engine>, notify: Arc<tokio::sync::Notify>) {
    let (tx, rx) = mpsc::sync_channel::<Sample>(1);
    let media_engine = engine.clone();
    std::thread::spawn(move || {
        let engine = media_engine;
        let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
        let mut manager = None;
        for mut sample in rx {
            if !allowed(&engine) {
                continue;
            }
            if initialized {
                sample.media.sound = sessions(&engine, eRender).ok();
                sample.media.mic = sessions(&engine, eCapture).ok();
                if manager.is_none() {
                    manager = Manager::RequestAsync().and_then(|op| op.join()).ok();
                }
                sample.media.players = manager.as_ref().and_then(|m| players(&engine, m).ok());
                if sample.media.players.is_none() {
                    manager = None;
                }
            }
            if allowed(&engine)
                && let Err(e) = engine.db.insert_signal(&sample)
            {
                tracing::warn!("signal storage: {e}");
            }
        }
    });
    std::thread::spawn(move || {
        let registered = register()
            .inspect_err(|e| tracing::warn!("input counters: {e}"))
            .is_ok();
        let mut counts = Input::default();
        let mut previous = None;
        let mut start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let focus = allowed(&engine)
                .then(active_win_pos_rs::get_active_window)
                .and_then(|result| result.ok())
                .filter(|w| !engine.is_excluded_focus(&w.app_name, &w.title));
            let Some(w) = focus.filter(|_| start.elapsed() < Duration::from_secs(8)) else {
                drain(&mut counts, false);
                counts = Input::default();
                previous = None;
                start = Instant::now();
                continue;
            };
            drain(&mut counts, previous.is_some());
            let hwnd = unsafe { GetForegroundWindow() }.0;
            if previous.replace(hwnd).is_some_and(|last| last != hwnd) {
                counts.switches += 1;
                notify.notify_one();
            }
            if start.elapsed() >= Duration::from_secs(5) {
                let sample = Sample {
                    at: Utc::now(),
                    foreground: util::clip(&w.app_name, 60),
                    input: registered.then_some(std::mem::take(&mut counts)),
                    media: Media::default(),
                };
                if let Err(mpsc::TrySendError::Full(sample)) = tx.try_send(sample) {
                    if let Err(e) = engine.db.insert_signal(&sample) {
                        tracing::warn!("signal storage: {e}");
                    }
                }
                start = Instant::now();
            }
        }
    });
}
