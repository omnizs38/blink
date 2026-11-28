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

- Type to fuzzy-search installed applications; `Enter` opens the selected one.
- `= 24 * 15` evaluates maths and copies the result.
- `g rust trait objects` (also `ddg`, `gh`) searches the web.
- `lock`, `sleep`, `restart`, `reload index`, `quit` are built-in commands.

## Configuration

On first run Blink writes `config.toml` to the OS config directory
(`%APPDATA%\blink\config` on Windows, `~/.config/blink` on Linux,
`~/Library/Application Support/blink` on macOS). Tray menu → **Settings** opens it.

```toml
hotkey = "Alt+Space"
paths = ["D:/Portable Apps"]      # extra files or directories to index

[theme]
background = "#16161a"            # #rrggbb or #rrggbbaa
text = "#e8e8ec"
muted = "#7e7e8a"
selection = "#2c2e38"
width = 640.0
height = 420.0
radius = 14
font_size = 22.0

[web]
default = "ddg"
[web.prefixes]
g = "https://www.google.com/search?q={query}"
ddg = "https://duckduckgo.com/?q={query}"
gh = "https://github.com/search?q={query}"
```

Invalid values fall back to the defaults; a malformed file is reported and the
built-in defaults are used for that run. Restart Blink after editing.

Launch history is stored next to it in `state.toml` and used to rank frequently
and recently used apps higher.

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
