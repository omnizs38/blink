use anyhow::{Context as _, Result};
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

pub const DEFAULT: &str = "Alt+Space";

/// A registered system-wide hotkey. Events are polled from the hotkey event channel.
pub struct Hotkey {
    // Dropping the manager unregisters the hotkey, so it must outlive the app.
    _manager: GlobalHotKeyManager,
    id: u32,
}

impl Hotkey {
    pub fn register(spec: &str) -> Result<Self> {
        let hotkey: HotKey = spec
            .parse()
            .with_context(|| format!("invalid hotkey {spec:?}"))?;
        let manager = GlobalHotKeyManager::new().context("start global hotkey manager")?;
        manager
            .register(hotkey)
            .with_context(|| format!("register hotkey {spec:?} (is it used by another app?)"))?;
        Ok(Self {
            _manager: manager,
            id: hotkey.id(),
        })
    }

    /// Drains pending hotkey events and reports whether the summon key was pressed.
    pub fn pressed(&self) -> bool {
        let mut pressed = false;
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == self.id && event.state == HotKeyState::Pressed {
                pressed = true;
            }
        }
        pressed
    }
}
