use anyhow::{Context as _, Result};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Show,
    Settings,
    Quit,
}

/// Tray icon with a small menu. Must be kept alive for the icon to stay visible.
pub struct Tray {
    _icon: TrayIcon,
    show: MenuId,
    settings: MenuId,
    quit: MenuId,
}

impl Tray {
    pub fn new() -> Result<Self> {
        let show = MenuItem::with_id("show", "Show Blink", true, None);
        let settings = MenuItem::with_id("settings", "Settings…", true, None);
        let quit = MenuItem::with_id("quit", "Quit", true, None);
        let separator = PredefinedMenuItem::separator();
        let menu =
            Menu::with_items(&[&show, &separator, &settings, &quit]).context("build tray menu")?;

        let icon = TrayIconBuilder::new()
            .with_tooltip("Blink")
            .with_icon(icon()?)
            .with_menu(Box::new(menu))
            .build()
            .context("create tray icon")?;

        Ok(Self {
            _icon: icon,
            show: show.id().clone(),
            settings: settings.id().clone(),
            quit: quit.id().clone(),
        })
    }

    /// Drains pending tray and menu events, returning the requested action.
    pub fn poll(&self) -> Option<Action> {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.show {
                return Some(Action::Show);
            }
            if event.id == self.settings {
                return Some(Action::Settings);
            }
            if event.id == self.quit {
                return Some(Action::Quit);
            }
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                return Some(Action::Show);
            }
        }
        None
    }
}

/// A 32x32 white square on a transparent background.
fn icon() -> Result<tray_icon::Icon> {
    const SIZE: u32 = 32;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..SIZE {
        for x in 0..SIZE {
            if (10..22).contains(&x) && (10..22).contains(&y) {
                let i = ((y * SIZE + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[240, 240, 245, 255]);
            }
        }
    }
    tray_icon::Icon::from_rgba(rgba, SIZE, SIZE).context("build tray icon image")
}
