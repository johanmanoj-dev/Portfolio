use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM},
    System::{SystemInformation::GetTickCount, Threading::*},
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::*,
    },
};

const IDLE_MS: u32 = 5 * 60 * 1000;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Activity {
    Private,
    Idle,
    App(&'static str),
}

// Only these static labels can leave the window check. Never read window titles.
fn classify(path: &str) -> Activity {
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("");
    match exe.to_ascii_lowercase().as_str() {
        "code.exe" => Activity::App("VS Code"),
        "cursor.exe" => Activity::App("Cursor"),
        "studio64.exe" => Activity::App("Android Studio"),
        "idea64.exe" => Activity::App("IntelliJ IDEA"),
        "rustrover64.exe" => Activity::App("RustRover"),
        "devenv.exe" => Activity::App("Visual Studio"),
        "windowsterminal.exe" => Activity::App("Windows Terminal"),
        "figma.exe" => Activity::App("Figma"),
        "blender.exe" => Activity::App("Blender"),
        "valorant-win64-shipping.exe" => Activity::App("VALORANT"),
        "spotify.exe" => Activity::App("Spotify"),
        _ => Activity::Private,
    }
}

fn window_activity(window: HWND) -> Activity {
    // SAFETY: All output buffers are local, valid for the call, and sized in UTF-16 units.
    // The only opened process handle is query-only and closed immediately after the query.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid == 0 {
            return Activity::Private;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return Activity::Private;
        }
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(process);
        if ok == 0 {
            return Activity::Private;
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        let exe = path.rsplit('\\').next().unwrap_or("");
        if exe.eq_ignore_ascii_case("LockApp.exe") || exe.eq_ignore_ascii_case("LogonUI.exe") {
            return Activity::Idle;
        }
        classify(&path)
    }
}

fn choose(focused: Activity, topmost: impl FnOnce() -> Activity) -> Activity {
    match focused {
        Activity::Private => topmost(),
        other => other,
    }
}

unsafe extern "system" fn first_approved(hwnd: HWND, result: LPARAM) -> i32 {
    // Walk the desktop top to bottom. Minimized windows are still WS_VISIBLE.
    // Ignore hidden helpers, owned popups and floating tool palettes.
    if IsWindowVisible(hwnd) == 0
        || !GetWindow(hwnd, GW_OWNER).is_null()
        || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
    {
        return 1;
    }
    if let app @ Activity::App(_) = window_activity(hwnd) {
        *(result as *mut Activity) = app;
        return 0;
    }
    1
}

fn topmost_approved() -> Activity {
    let mut result = Activity::Private;
    // SAFETY: EnumWindows calls the callback synchronously on this thread.
    // The pointer remains valid until enumeration stops at the first match.
    unsafe {
        EnumWindows(
            Some(first_approved),
            (&mut result as *mut Activity) as LPARAM,
        );
    }
    result
}

pub fn detect() -> Activity {
    unsafe {
        let mut last = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut last) == 0 {
            return Activity::Private;
        }
        if GetTickCount().wrapping_sub(last.dwTime) >= IDLE_MS {
            return Activity::Idle;
        }
        let window = GetForegroundWindow();
        if window.is_null() {
            return Activity::Private;
        }
        choose(window_activity(window), topmost_approved)
    }
}

#[derive(Default)]
pub struct Session {
    pub paused: bool,
    current: Option<(Activity, Instant)>,
}

impl Session {
    pub fn public(&self, now: Instant) -> Option<(&'static str, u64)> {
        match self.current {
            Some((Activity::App(name), since)) if !self.paused => {
                Some((name, now.duration_since(since).as_secs()))
            }
            _ => None,
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.current = None;
    }

    pub fn update(&mut self, now: Instant, read: impl FnOnce() -> Activity) {
        if self.paused {
            return;
        }
        let next = read();
        if !matches!(self.current, Some((prev, _)) if prev == next) {
            self.current = Some((next, now));
        }
    }

    pub fn label(&self, now: Instant) -> String {
        if self.paused {
            return "Paused".into();
        }
        match self.current {
            None => "Waiting for activity".into(),
            Some((Activity::Private, _)) => "Private app".into(),
            Some((Activity::Idle, _)) => "Idle".into(),
            Some((Activity::App(name), since)) => {
                let elapsed = now.duration_since(since);
                if elapsed < Duration::from_secs(60) {
                    return name.into();
                }
                format!("{name} · {} min", elapsed.as_secs() / 60)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_and_idle_outrank_background() {
        for state in [Activity::App("Figma"), Activity::Idle] {
            assert_eq!(
                choose(state, || panic!("should skip background check")),
                state
            );
        }
        assert_eq!(
            choose(Activity::Private, || Activity::App("VS Code")),
            Activity::App("VS Code")
        );
        assert_eq!(
            choose(Activity::Private, || Activity::Private),
            Activity::Private
        );
    }

    #[test]
    fn switching_to_browser_preserves_elapsed_time() {
        let mut session = Session::default();
        let now = Instant::now();
        let later = now + Duration::from_secs(90);
        session.update(now, || classify("code.exe"));
        session.update(later, || {
            choose(classify("chrome.exe"), || classify("code.exe"))
        });
        assert_eq!(session.public(later), Some(("VS Code", 90)));
        session.update(later, || choose(Activity::Private, || Activity::Private));
        assert_eq!(session.public(later), None);
    }
    #[test]
    fn allowlist_only() {
        assert_eq!(
            classify(r"C:\Users\someone\Code.EXE"),
            Activity::App("VS Code")
        );
        for path in [
            "",
            "chrome.exe",
            "notcode.exe",
            "code.exe.bak",
            r"D:\code.exe\private.exe",
        ] {
            assert_eq!(classify(path), Activity::Private);
        }
    }
    #[test]
    fn pause_clears_and_skips_detection() {
        let mut session = Session::default();
        let now = Instant::now();
        session.update(now, || classify("code.exe"));
        session.set_paused(true);
        assert!(session.public(now).is_none());
        session.update(now, || panic!("foreground check while paused"));
        assert_eq!(session.label(now), "Paused");
        session.set_paused(false);
        assert_eq!(session.label(now), "Waiting for activity");
    }
    #[test]
    fn duration_resets_on_change() {
        let mut session = Session::default();
        let now = Instant::now();
        let later = now + Duration::from_secs(121);
        session.update(now, || classify("code.exe"));
        session.update(later, || classify("code.exe"));
        assert_eq!(session.label(later), "VS Code · 2 min");
        assert_eq!(session.public(later), Some(("VS Code", 121)));
        session.update(later, || classify("cursor.exe"));
        assert_eq!(session.label(later), "Cursor");
        session.update(later, || Activity::Idle);
        assert_eq!(session.label(later), "Idle");
        assert_eq!(session.public(later), None);
    }
}
