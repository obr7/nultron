# Nultron

Ibrahim's own launcher for Windows, built in Rust with Slint. Private project.

- Spec: `3 Workspace/Projects/Nultron Spec.md` in the vault.
- Arabic explanations of every part: `docs/ar/`.

## Build
- Every push to `main` builds `nultron.exe` on GitHub Actions (tab **Actions** → latest run → artifact `nultron-windows`).
- Locally (optional): install Rust from https://rustup.rs, then `cargo run --release`.

## Status
- M0: empty launcher window with a search box. Done.
- Single instance + tray icon (left click shows, right click → Show / Quit) + app icon. Done.
- M2: clean Windows 11 style window (rounded, search icon, results list), fuzzy app and game search from Start → All apps, usage ranking, arrows + Enter. Done.
- M1: Alt+Space shows/hides, Esc / click outside / Alt+F4 hide, Ctrl+Q quits, frameless, always on top, centred. Done (focus on Windows to confirm).
