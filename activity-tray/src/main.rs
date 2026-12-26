#![windows_subsystem = "windows"]

mod activity;
mod publisher;

use activity::{detect, Session};
use std::{
    env, fs, io,
    path::PathBuf,
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const CALLBACK: u32 = WM_APP + 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const SHOW_MENU: u32 = WM_APP + 2;
const TOGGLE: i32 = 1;
const QUIT: i32 = 2;
const TIMER: usize = 1;
const CHECK_MS: u32 = 5000;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn preference() -> io::Result<PathBuf> {
    let dir = env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?;
    Ok(PathBuf::from(dir).join("JohanActivity").join("paused"))
}

fn save_pause(paused: bool) -> io::Result<()> {
    let path = preference()?;
    if paused {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, b"paused")
    } else {
        match fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

// A dark tile with the orange pixel smile from the site, or two pause bars.
// CreateIcon accepts bottom-up BGRA pixels and a 1-bit transparency mask.
unsafe fn icon(paused: bool) -> HICON {
    let mut pixels = [0u32; 32 * 32];
    let mut mask = [0u8; 32 * 4];
    for y in 0usize..32 {
        for x in 0usize..32 {
            let i = (31 - y) * 32 + x;
            if x.min(31 - x) + y.min(31 - y) < 4 {
                mask[i / 8] |= 0x80 >> (i % 8);
                continue;
            }
            let dx = x.min(31 - x);
            pixels[i] = if paused && (9..14).contains(&dx) && (7..25).contains(&y) {
                0xffff_ffff
            } else if !paused
                && (((8..12).contains(&dx) && (7..15).contains(&y))
                    || ((6..10).contains(&dx) && (18..23).contains(&y))
                    || (dx >= 9 && (21..25).contains(&y)))
            {
                0xffff_6928
            } else {
                0xff25_2523
            };
        }
    }
    CreateIcon(
        GetModuleHandleW(null()),
        32,
        32,
        1,
        32,
        mask.as_ptr(),
        pixels.as_ptr().cast(),
    )
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        CALLBACK => {
            if matches!(
                lp as u32,
                WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU | NIN_SELECT | NIN_KEYSELECT
            ) {
                PostMessageW(hwnd, SHOW_MENU, 0, 0);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => {
            if msg >= 0xc000 && msg == TASKBAR_CREATED.load(std::sync::atomic::Ordering::Relaxed) {
                PostMessageW(hwnd, WM_APP + 3, 0, 0);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
    }
}

static TASKBAR_CREATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

struct Tray {
    publisher: Option<publisher::Publisher>,
    mode: &'static str,
    data: NOTIFYICONDATAW,
    icons: [HICON; 2],
    session: Session,
    label: String,
}

impl Tray {
    unsafe fn new(hwnd: HWND, paused: bool) -> Self {
        let mut session = Session::default();
        session.set_paused(paused);
        Self {
            publisher: None,
            mode: "",
            data: NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: CALLBACK,
                ..Default::default()
            },
            icons: [icon(false), icon(true)],
            session,
            label: String::new(),
        }
    }

    unsafe fn refresh(&mut self, add: bool) -> bool {
        let now = Instant::now();
        self.session.update(now, detect);
        let next = self.session.label(now);
        let public = self.session.public(now);
        let mode = match &mut self.publisher {
            None => "Local only",
            Some(publisher) => {
                publisher.update(public, now);
                if self.session.paused {
                    "Paused"
                } else if publisher.failed() {
                    "Sync failed"
                } else if public.is_none() {
                    "Offline"
                } else {
                    "Sharing"
                }
            }
        };
        if !add && next == self.label && mode == self.mode {
            return true;
        }
        self.mode = mode;
        self.data.hIcon = self.icons[self.session.paused as usize];
        self.data.szTip.fill(0);
        let tip = format!("Portfolio Activity · {mode}\n{next}");
        for (dst, src) in self.data.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
            *dst = src;
        }
        let ok = (!add && Shell_NotifyIconW(NIM_MODIFY, &self.data) != 0)
            || Shell_NotifyIconW(NIM_ADD, &self.data) != 0;
        if ok {
            self.label = next;
        }
        ok
    }

    unsafe fn schedule(&self) -> bool {
        KillTimer(self.data.hWnd, TIMER);
        self.session.paused || SetTimer(self.data.hWnd, TIMER, CHECK_MS, None) != 0
    }

    unsafe fn build_menu(&self) -> HMENU {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return menu;
        }
        AppendMenuW(
            menu,
            MF_GRAYED,
            0,
            wide(&format!("Portfolio Activity · {}", self.mode)).as_ptr(),
        );
        AppendMenuW(menu, MF_GRAYED, 0, wide(&self.label).as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let toggle = if self.session.paused {
            w!("&Resume activity")
        } else {
            w!("&Pause activity")
        };
        AppendMenuW(menu, MF_STRING, TOGGLE as usize, toggle);
        AppendMenuW(menu, MF_STRING, QUIT as usize, w!("&Quit"));
        menu
    }

    unsafe fn menu(&self) -> i32 {
        let hwnd = self.data.hWnd;
        let menu = self.build_menu();
        if menu.is_null() {
            return 0;
        }
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        SetForegroundWindow(hwnd);
        let command = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        command
    }

    unsafe fn run(&mut self) -> io::Result<()> {
        self.publisher = publisher::Publisher::start();
        if self.icons.iter().any(|i| i.is_null()) || !self.refresh(true) || !self.schedule() {
            return Err(io::Error::other("Unable to start the tray icon or timer."));
        }
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => return Err(io::Error::last_os_error()),
                0 => break,
                _ => (),
            }
            let ok = match msg.message {
                WM_TIMER if msg.hwnd == self.data.hWnd && msg.wParam == TIMER => {
                    self.refresh(false)
                }
                SHOW_MENU => match self.menu() {
                    QUIT => break,
                    TOGGLE => {
                        let paused = !self.session.paused;
                        if let Err(err) = save_pause(paused) {
                            if !paused {
                                show_error(&err.to_string());
                                continue;
                            }
                            self.session.set_paused(true);
                            show_error(
                                "Paused for this session only. Could not save the preference.",
                            );
                        }
                        self.session.set_paused(paused);
                        self.schedule() && self.refresh(false)
                    }
                    _ => true,
                },
                n if n == WM_APP + 3 => self.refresh(true),
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    true
                }
            };
            if !ok {
                return Err(io::Error::other(
                    "Tray unavailable. Activity detection stopped.",
                ));
            }
        }
        Ok(())
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: Tray exclusively owns the icons, window and timer on the UI thread.
        unsafe {
            KillTimer(self.data.hWnd, TIMER);
            Shell_NotifyIconW(NIM_DELETE, &self.data);
            if let Some(publisher) = self.publisher.take() {
                publisher.shutdown();
            }
            for icon in self.icons {
                if !icon.is_null() {
                    DestroyIcon(icon);
                }
            }
            if IsWindow(self.data.hWnd) != 0 {
                DestroyWindow(self.data.hWnd);
            }
        }
    }
}

fn show_error(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            w!("Portfolio Activity"),
            MB_ICONERROR,
        );
    }
}

unsafe fn window() -> io::Result<HWND> {
    let instance = GetModuleHandleW(null());
    TASKBAR_CREATED.store(
        RegisterWindowMessageW(w!("TaskbarCreated")),
        std::sync::atomic::Ordering::Relaxed,
    );
    let class = WNDCLASSW {
        hInstance: instance,
        lpfnWndProc: Some(window_proc),
        lpszClassName: w!("JohanPortfolioActivityWindow"),
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 {
        return Err(io::Error::last_os_error());
    }
    let hwnd = CreateWindowExW(
        0,
        class.lpszClassName,
        w!("Portfolio Activity"),
        0,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if hwnd.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(hwnd)
}

fn main() {
    // SAFETY: Window creation, event handling and destruction stay on this thread.
    unsafe {
        let mutex = CreateMutexW(null(), 0, w!("Local\\JohanPortfolioActivity"));
        if mutex.is_null() {
            show_error("Cannot create the application lock.");
            return;
        }
        if GetLastError() != ERROR_ALREADY_EXISTS {
            let paused = preference().and_then(|p| p.try_exists()).unwrap_or(true);
            if let Err(err) = window().and_then(|hwnd| Tray::new(hwnd, paused).run()) {
                show_error(&err.to_string());
            }
        }
        CloseHandle(mutex);
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires a Windows desktop with Explorer"]
fn native_tray_cycle() {
    unsafe {
        let hwnd = window().unwrap();
        let mut tray = Tray::new(hwnd, false);
        assert!(tray.refresh(true));
        for paused in [false, true, false] {
            tray.session.set_paused(paused);
            assert!(tray.schedule());
            assert!(tray.refresh(false));
            assert_eq!(tray.label == "Paused", paused);
            assert_eq!(KillTimer(hwnd, TIMER) != 0, !paused);
            let menu = tray.build_menu();
            assert_eq!(GetMenuItemCount(menu), 5);
            assert_eq!(GetMenuItemID(menu, 3), TOGGLE as u32);
            assert_eq!(GetMenuItemID(menu, 4), QUIT as u32);
            let mut title = [0u16; 64];
            let n = GetMenuStringW(menu, TOGGLE as u32, title.as_mut_ptr(), 64, MF_BYCOMMAND);
            assert_eq!(
                String::from_utf16_lossy(&title[..n as usize]),
                if paused {
                    "&Resume activity"
                } else {
                    "&Pause activity"
                }
            );
            DestroyMenu(menu);
        }
        drop(tray);
        assert_eq!(IsWindow(hwnd), 0);
    }
}
