# Blink

A fast, native, keyboard-first application launcher for Windows, Linux and macOS.

Built in Rust with `egui` — no Electron, no web view, no background telemetry.

## Status

Early development. See the pull requests for the roadmap:

1. Project scaffolding & CI
2. Global hotkey, system tray & frameless window
3. OS application indexer & fuzzy search
4. Built-in calculator & web search fallbacks
5. TOML configuration & frecency ranking

## Usage

Blink runs in the background with a tray icon. Press `Alt+Space` anywhere to
toggle the launcher, `Esc` or click elsewhere to hide it.

## Development

```sh
cargo run
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

Linux builds need the GUI development headers:

```sh
sudo apt-get install libgtk-3-dev libxkbcommon-dev libayatana-appindicator3-dev
```

## License

Apache-2.0
