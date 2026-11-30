# Blink

A fast, native, keyboard-first application launcher for Windows.

Built in Rust on WinUI 3 — no Electron, no web view, no background telemetry.

## Status

Early development, on the `feat/winui3-glass` branch. Blink currently builds
only on Windows; other platforms fail at compile time.

## Usage

Blink runs in the background. Press `Alt+Space` anywhere to toggle the
launcher, `Esc` or click elsewhere to hide it. A first-run setup chooses your
hotkey and preview preferences; change them later from **Settings**, the tray
menu, or the `settings` command.

- Type to fuzzy-search installed applications; `Enter` opens the selected one.
- Images show a full-quality preview automatically. Hold `Space` to expand it
  smoothly and release to collapse it; a quick tap still types a space.
- `= 24 * 15` evaluates maths and copies the result.
- `g rust trait objects` (also `ddg`, `gh`) searches the web.
- `lock`, `sleep`, `restart`, `reload index`, `settings`, `quit` are built-in commands.

## Configuration

On first run Blink writes `config.toml` to `%APPDATA%\blink\config`.

```toml
hotkey = "Alt+Space"
paths = ["D:/Portable Apps"]      # extra files or directories to index
setup_complete = true

[previews]
idle = true                       # full-quality preview without another key
hold_space = true                 # hold Space to expand, release to collapse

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

## Setup

Requires Windows 10/11 or macOS (Liquid Glass look on macOS 26), and Rust 1.95 or newer
([rustup](https://rustup.rs)).

```sh
git clone https://github.com/omnizs38/blink.git
cd blink
cargo run
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

## License

Apache-2.0. The bundled Inter font is licensed under the terms in
`assets/INTER-LICENSE.txt`.
