use crate::{preference, wide};
use std::{
    ffi::c_void,
    fs,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::{core::w, Win32::Networking::WinHttp::*};

type Update = Option<(&'static str, u64)>;

struct Handle(*mut c_void);
impl Handle {
    fn checked(ptr: *mut c_void) -> Option<Self> {
        (!ptr.is_null()).then(|| Self(ptr))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

struct Client {
    host: Vec<u16>,
    auth: Vec<u16>,
}

#[test]
#[ignore = "writes sample data to the configured Worker and clears it"]
fn verify_publisher() {
    let client = Client::load().expect("missing publisher configuration");
    let sent = client.send(Some(("VS Code", 90)));
    let cleared = client.send(None);
    assert!(sent.is_some() && cleared.is_some());
}

impl Client {
    fn load() -> Option<Self> {
        let path = preference().ok()?.with_file_name("publisher.txt");
        let file = fs::read_to_string(path).ok()?;
        let (host, token) = file.trim().split_once('\n')?;
        let host = host.trim();
        let token = token.trim();
        if !host.starts_with("johan-p-manoj-portfolio.")
            || !host.ends_with(".workers.dev")
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
            || token.len() != 64
            || !token.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        Some(Self {
            host: wide(host),
            auth: wide(&format!(
                "Authorization: Bearer {token}\r\nContent-Type: text/plain\r\n"
            )),
        })
    }

    fn send(&self, update: Update) -> Option<()> {
        let body = match update {
            Some((app, seconds)) => format!("{app}|{seconds}"),
            None => "offline".to_owned(),
        };
        // Synchronous WinHTTP on our sender thread. All buffers outlive the handles.
        unsafe {
            let session = Handle::checked(WinHttpOpen(
                w!("PortfolioActivity/1.0"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ))?;
            if WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 4000) == 0 {
                return None;
            }
            let connection =
                Handle::checked(WinHttpConnect(session.0, self.host.as_ptr(), 443, 0))?;
            let request = Handle::checked(WinHttpOpenRequest(
                connection.0,
                w!("PUT"),
                w!("/api/activity"),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let flags = WINHTTP_DISABLE_REDIRECTS;
            if WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&flags as *const u32).cast(),
                4,
            ) == 0
            {
                return None;
            }
            let n = body.len() as u32;
            if WinHttpSendRequest(
                request.0,
                self.auth.as_ptr(),
                (self.auth.len() - 1) as u32,
                body.as_ptr().cast(),
                n,
                n,
                0,
            ) == 0
                || WinHttpReceiveResponse(request.0, null_mut()) == 0
            {
                return None;
            }
            let mut status = 0u32;
            let mut len = 4;
            let ok = WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status as *mut u32).cast(),
                &mut len,
                null_mut(),
            );
            (ok != 0 && status == 204).then_some(())
        }
    }
}

pub struct Publisher {
    tx: mpsc::Sender<Update>,
    thread: Option<thread::JoinHandle<()>>,
    failed: Arc<AtomicBool>,
    last: Option<(Option<&'static str>, Instant)>,
}

impl Publisher {
    pub fn start() -> Option<Self> {
        let client = Client::load()?;
        let (tx, rx) = mpsc::channel();
        let failed = Arc::new(AtomicBool::new(false));
        let error = failed.clone();
        let thread = thread::Builder::new()
            .name("publisher".into())
            .spawn(move || {
                while let Ok(mut value) = rx.recv() {
                    // Discard superseded updates if the network was slow.
                    for newer in rx.try_iter() {
                        value = newer;
                    }
                    error.store(client.send(value).is_none(), Ordering::Relaxed);
                }
            })
            .ok()?;
        Some(Self {
            tx,
            thread: Some(thread),
            failed,
            last: None,
        })
    }

    pub fn update(&mut self, value: Update, now: Instant) {
        let app = value.map(|(name, _)| name);
        if let Some((previous, time)) = self.last {
            if previous == app
                && (now.duration_since(time) < Duration::from_secs(15)
                    || (app.is_none() && !self.failed()))
            {
                return;
            }
        }
        self.last = Some((app, now));
        let _ = self.tx.send(value);
    }

    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    pub fn shutdown(mut self) {
        if self.last.is_some_and(|(app, _)| app.is_some()) {
            let _ = self.tx.send(None);
        }
        drop(self.tx);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
