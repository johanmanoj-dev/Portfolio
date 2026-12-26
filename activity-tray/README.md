# Portfolio Activity

Windows tray utility for the portfolio's live activity display. When configured, it sends one approved app label and elapsed seconds over HTTPS on changes and every 15 seconds while active. No approved window, idle time, pause and quit clear the public status. A lost connection expires after 45 seconds.

Run `bin\activity-tray.exe`. Look for the orange pixel smile in the notification area, including hidden icons. Hover for the current status. Click or right-click for **Pause activity**, **Resume activity**, or **Quit**. Pausing clears the session, stops the timer and switches the smile to two white bars. Launching a second copy does nothing.

Every five seconds, the focused approved app takes priority. Otherwise the first approved main window in Windows stacking order wins, including minimized windows. Hidden background processes do not count. Only labels in `src/activity.rs` and the Worker allowlist can be displayed. Private app and Idle (five minutes without input) are local labels. Elapsed time continues while the same app stays selected, even when you switch to a browser. The app does not register for automatic startup.

The Windows user profile folder `%LOCALAPPDATA%\JohanActivity` holds a pause marker and a private `publisher.txt` with the Worker hostname on line one and its 64-character hex publishing token on line two. Keep that file out of the repository. Without valid settings the tray runs locally. A failed request produces a Sync failed status on the next check.

Cloudflare Pages hosts the Astro build. The existing Worker serves `/api/activity` and redirects old site links to Pages. From the portfolio root, run `npm run deploy:site` to build and publish the frontend to Pages. For backend changes, run `wrangler deploy --dry-run`, then `npm run deploy:api`. The remote PUBLISH_TOKEN secret stays in place. The browser subscribes over WebSocket and has no write key.

## Build on Windows

Run from this folder with the Rust MSVC toolchain. Quit the running copy before replacing it.

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
New-Item -ItemType Directory -Path bin -Force
Copy-Item target\release\activity-tray.exe bin\activity-tray.exe
```

On a Windows desktop with Explorer, run `cargo test --locked native_tray_cycle -- --ignored` to exercise the native tray icon, menus, timer and cleanup. The separate ignored verify_publisher test writes and clears a sample on the configured live Worker. Only run it while intentionally testing that destination.
