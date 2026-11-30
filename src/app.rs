use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mitsuami::prelude::*;
use tracing::warn;

use crate::action::Action;
use crate::config::{Config, Frecency};
use crate::hotkey;
use crate::indexer::AppEntry;
use crate::plugins::system::SystemCommand;
use crate::plugins::web::Engines;
use crate::search::{self, Hit};
use crate::ui;

const MAX_RESULTS: usize = 5;
#[cfg(windows)]
const HOLD_DELAY: Duration = Duration::from_millis(160);
const PREVIEW_ANIMATION: Duration = Duration::from_millis(160);
#[cfg(not(windows))]
const FALLBACK_TAP_DELAY: Duration = Duration::from_millis(550);
#[cfg(not(windows))]
const REPEAT_RELEASE: Duration = Duration::from_millis(180);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Launcher,
    Setup,
    Settings,
}

#[derive(Clone, Copy)]
struct ViewModel {
    query: Signal<String>,
    hits: Signal<Vec<Hit>>,
    selected: Signal<Vec<String>>,
    loading: Signal<bool>,
    mode: Signal<Mode>,
    preview: Signal<Option<PathBuf>>,
    preview_zoom: Signal<f32>,
    idle_previews: Signal<bool>,
    hold_previews: Signal<bool>,
}

enum AsyncActivation {
    Copy(String),
    OpenUrl(String),
}

#[derive(Clone)]
struct PendingSpace {
    query: String,
    started: Instant,
}

struct Backend {
    query: Signal<String>,
    hits: Signal<Vec<Hit>>,
    selected: Signal<Vec<String>>,
    loading: Signal<bool>,
    entries: Vec<AppEntry>,
    engines: Engines,
    frecency: Frecency,
    index: search::Index,
    hotkeys: Option<hotkey::Hotkey>,
    config: Config,
    open: Signal<bool>,
    mode: Signal<Mode>,
    preview: Signal<Option<PathBuf>>,
    preview_zoom: Signal<f32>,
    idle_previews: Signal<bool>,
    hold_previews: Signal<bool>,
    pending_space: Option<PendingSpace>,
    space_preview: bool,
    #[cfg(not(windows))]
    last_space_repeat: Instant,
    last_frame: Instant,
    window: NodeRef,
    had_focus: bool,
    shown_at: Option<Instant>,
    present_until: Option<Instant>,
}

impl Backend {
    fn new(config: Config, open: Signal<bool>, window: NodeRef) -> Self {
        let hotkeys = match hotkey::Hotkey::register(&config.hotkey) {
            Ok(hotkeys) => Some(hotkeys),
            Err(err) => {
                warn!("global hotkey unavailable: {err:#}");
                None
            }
        };
        let initially_open = open.get_untracked();
        Self {
            query: signal(String::new()),
            hits: signal(Vec::new()),
            selected: signal(Vec::new()),
            loading: signal(true),
            entries: Vec::new(),
            engines: config.web.clone(),
            frecency: Frecency::load(),
            index: search::Index::new(config.paths.clone()),
            hotkeys,
            mode: signal(if config.setup_complete {
                Mode::Launcher
            } else {
                Mode::Setup
            }),
            preview: signal(None),
            preview_zoom: signal(0.0),
            idle_previews: signal(config.previews.idle),
            hold_previews: signal(config.previews.hold_space),
            config,
            open,
            pending_space: None,
            space_preview: false,
            #[cfg(not(windows))]
            last_space_repeat: Instant::now(),
            last_frame: Instant::now(),
            window,
            had_focus: false,
            shown_at: initially_open.then(Instant::now),
            present_until: initially_open.then(|| Instant::now() + Duration::from_millis(2000)),
        }
    }

    fn view_model(&self) -> ViewModel {
        ViewModel {
            query: self.query,
            hits: self.hits,
            selected: self.selected,
            loading: self.loading,
            mode: self.mode,
            preview: self.preview,
            preview_zoom: self.preview_zoom,
            idle_previews: self.idle_previews,
            hold_previews: self.hold_previews,
        }
    }

    fn refresh(&mut self) {
        let query = self.query.get_untracked();
        let palette = query.trim_start().starts_with('>');
        let apps = if palette {
            Vec::new()
        } else {
            search::rank(&self.entries, &query, &self.frecency, now())
        };
        let mut hits = crate::plugins::hits(&query, &self.engines);
        if apps.is_empty() && hits.is_empty() && !palette {
            hits.extend(crate::plugins::fallback(&query, &self.engines));
        }
        hits.extend(apps);
        if !palette {
            hits.truncate(MAX_RESULTS);
        }
        tracing::debug!(hits = hits.len(), query = %query, "results refreshed");
        self.selected.set(Vec::new());
        self.hits.set(hits);
    }

    fn space_input(&mut self, query: String) -> bool {
        if self.mode.get_untracked() != Mode::Launcher
            || !self.config.previews.hold_space
            || self.selected_image().is_none()
        {
            return false;
        }
        let current = self.query.get_untracked();
        let only_added_spaces = query
            .strip_prefix(&current)
            .is_some_and(|suffix| !suffix.is_empty() && suffix.chars().all(|c| c == ' '));
        if !only_added_spaces {
            return false;
        }
        if self.space_preview {
            #[cfg(not(windows))]
            {
                self.last_space_repeat = Instant::now();
            }
            self.query.set(current);
            return true;
        }
        // shortcut: AppKit uses key repeat to detect a hold, so expansion starts after the
        // keyboard's repeat delay; use a native key-up monitor if immediate activation is needed.
        #[cfg(not(windows))]
        if self.pending_space.is_some() {
            self.pending_space = None;
            self.space_preview = true;
            self.last_space_repeat = Instant::now();
            self.query.set(current);
            return true;
        }
        if self.pending_space.is_none() {
            self.pending_space = Some(PendingSpace {
                query: current.clone(),
                started: Instant::now(),
            });
        }
        // Keep the edit out of the query until the hold gesture is resolved.
        self.query.set(current);
        true
    }

    fn set_query(&mut self, query: String) {
        if self.space_input(query.clone()) {
            return;
        }
        self.pending_space = None;
        self.query.set(query);
        self.refresh();
    }

    fn selected_index(&self) -> Option<usize> {
        let key = self.selected.get_untracked().first()?.clone();
        self.hits
            .get_untracked()
            .iter()
            .position(|hit| hit.key() == key)
    }

    fn selected_image(&self) -> Option<PathBuf> {
        let hit = self
            .hits
            .get_untracked()
            .get(self.selected_index()?)?
            .clone();
        match hit.action {
            Action::App(entry) if ui::is_image(&entry.path) => Some(entry.path),
            _ => None,
        }
    }

    fn select_index(&mut self, index: usize) {
        let key = self.hits.get_untracked().get(index).map(Hit::key);
        self.selected.set(key.into_iter().collect());
    }

    fn move_selection(&mut self, delta: usize) {
        let count = self.hits.get_untracked().len();
        if count == 0 {
            return;
        }
        let current = self.selected_index().unwrap_or(0);
        self.select_index((current + delta) % count);
    }

    fn move_up(&mut self) {
        let count = self.hits.get_untracked().len();
        if count > 0 {
            let current = self.selected_index().unwrap_or(0);
            self.select_index((current + count - 1) % count);
        }
    }

    fn autocomplete(&mut self) {
        let Some(index) = self.selected_index() else {
            return;
        };
        let Some(hit) = self.hits.get_untracked().get(index).cloned() else {
            return;
        };
        if matches!(hit.action, Action::App(_)) {
            self.query.set(hit.title);
            self.refresh();
        }
    }

    fn present_window(&mut self) {
        self.open.set(true);
        self.had_focus = false;
        self.shown_at = Some(Instant::now());
        self.present_until = Some(Instant::now() + Duration::from_millis(2000));
    }

    fn show(&mut self) {
        self.mode.set(if self.config.setup_complete {
            Mode::Launcher
        } else {
            Mode::Setup
        });
        self.present_window();
    }

    fn open_settings(&mut self) {
        self.mode.set(Mode::Settings);
        self.present_window();
    }

    fn present(&self) {
        self.window.present();
        #[cfg(windows)]
        crate::win32::decorate();
    }

    fn hide(&mut self) {
        self.open.set(false);
        self.had_focus = false;
        self.shown_at = None;
        self.present_until = None;
        self.pending_space = None;
        self.space_preview = false;
        self.preview_zoom.set(0.0);
        self.preview.set(None);
        self.query.set(String::new());
        self.refresh();
    }

    fn active_changed(&mut self, active: bool) {
        if active {
            self.had_focus = true;
        } else if self.had_focus
            && self
                .shown_at
                .is_none_or(|shown| shown.elapsed() > Duration::from_millis(2000))
        {
            self.hide();
        }
    }

    fn update_preview(&mut self) {
        if let Some(pending) = self.pending_space.clone() {
            #[cfg(windows)]
            if !space_pressed() {
                self.pending_space = None;
                self.query.set(format!("{} ", pending.query));
                self.refresh();
            } else if pending.started.elapsed() >= HOLD_DELAY {
                self.pending_space = None;
                self.query.set(pending.query);
                self.space_preview = true;
            }
            #[cfg(not(windows))]
            if pending.started.elapsed() >= FALLBACK_TAP_DELAY {
                self.pending_space = None;
                self.query.set(format!("{} ", pending.query));
                self.refresh();
            }
        }
        #[cfg(windows)]
        let released = !space_pressed();
        #[cfg(not(windows))]
        let released = self.last_space_repeat.elapsed() >= REPEAT_RELEASE;
        if self.space_preview
            && (released
                || self.mode.get_untracked() != Mode::Launcher
                || self.selected_image().is_none())
        {
            self.space_preview = false;
        }

        let now = Instant::now();
        let elapsed = now
            .duration_since(self.last_frame)
            .min(Duration::from_millis(50));
        self.last_frame = now;
        let step = elapsed.as_secs_f32() / PREVIEW_ANIMATION.as_secs_f32();
        let zoom = self.preview_zoom.get_untracked();
        let target = if self.space_preview { 1.0 } else { 0.0 };
        let next = if zoom < target {
            (zoom + step).min(target)
        } else {
            (zoom - step).max(target)
        };
        if next != zoom {
            self.preview_zoom.set(next);
        }
    }

    fn poll(&mut self) -> bool {
        let mut present = false;
        if self.hotkeys.as_ref().is_some_and(hotkey::Hotkey::pressed) {
            if self.open.get_untracked() {
                self.hide();
            } else {
                self.show();
                present = true;
            }
        }
        if let Some(entries) = self.index.poll() {
            self.entries = entries;
            self.refresh();
        }
        if !self.index.loading() {
            self.loading.set(false);
        }
        if self.open.get_untracked() {
            self.update_preview();
        }
        let now = Instant::now();
        let present = present
            || (self.open.get_untracked() && self.present_until.is_some_and(|until| until > now));
        if self.present_until.is_some_and(|until| until <= now) {
            self.present_until = None;
        }
        present
    }

    fn save_preferences(
        &mut self,
        hotkey: String,
        idle: bool,
        hold_space: bool,
        setup_complete: bool,
        error: Signal<String>,
    ) {
        let hotkey = hotkey.trim().to_owned();
        if hotkey.is_empty() {
            error.set("Enter a global hotkey, for example Alt+Space.".to_owned());
            return;
        }

        let previous_hotkey = self.config.hotkey.clone();
        let hotkey_changed = hotkey != previous_hotkey;
        if hotkey_changed {
            // Free the old registration before asking the OS for the replacement.
            self.hotkeys = None;
            match hotkey::Hotkey::register(&hotkey) {
                Ok(hotkeys) => self.hotkeys = Some(hotkeys),
                Err(err) => {
                    self.hotkeys = hotkey::Hotkey::register(&previous_hotkey).ok();
                    error.set(format!("Cannot use {hotkey}: {err:#}"));
                    return;
                }
            }
        }

        let mut config = self.config.clone();
        config.hotkey = hotkey;
        config.previews.idle = idle;
        config.previews.hold_space = hold_space;
        config.setup_complete |= setup_complete;
        if let Err(err) = config.save() {
            if hotkey_changed {
                self.hotkeys = hotkey::Hotkey::register(&previous_hotkey).ok();
            }
            error.set(format!("Could not save settings: {err:#}"));
            return;
        }

        self.config = config;
        self.idle_previews.set(idle);
        self.hold_previews.set(hold_space);
        self.mode.set(Mode::Launcher);
    }

    fn activate(&mut self) -> Option<AsyncActivation> {
        let index = self.selected_index()?;
        let hit = self.hits.get_untracked().get(index)?.clone();
        match hit.action {
            Action::App(entry) => {
                let id = entry.id();
                match entry.launch() {
                    Ok(()) => {
                        self.frecency.record(&id, now());
                        if let Err(err) = self.frecency.save() {
                            warn!("cannot save usage: {err:#}");
                        }
                        self.hide();
                    }
                    Err(err) => warn!("failed to launch {}: {err:#}", hit.title),
                }
                None
            }
            Action::Copy(text) => Some(AsyncActivation::Copy(text)),
            Action::OpenUrl(url) => Some(AsyncActivation::OpenUrl(url)),
            Action::System(SystemCommand::Quit) => {
                quit();
                None
            }
            Action::System(SystemCommand::ReloadIndex) => {
                self.index.reload();
                self.loading.set(true);
                self.hide();
                None
            }
            Action::System(SystemCommand::OpenSettings) => {
                self.mode.set(Mode::Settings);
                None
            }
            Action::System(command) => {
                match command.run() {
                    Ok(()) => self.hide(),
                    Err(err) => warn!("cannot run {}: {err:#}", hit.title),
                }
                None
            }
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn space_pressed() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SPACE};

    unsafe { GetAsyncKeyState(VK_SPACE.0 as i32) < 0 }
}

fn activate(backend: Rc<RefCell<Backend>>) {
    let Some(action) = backend.borrow_mut().activate() else {
        return;
    };
    let task_backend = backend.clone();
    spawn_local(async move {
        match action {
            AsyncActivation::Copy(text) => {
                if let Err(err) = set_clipboard_text(&text).await {
                    warn!("cannot copy calculator result: {err}");
                }
            }
            AsyncActivation::OpenUrl(url) => {
                if let Err(err) = launch_url(&url).await {
                    warn!("cannot open {url}: {err}");
                }
            }
        }
        task_backend.borrow_mut().hide();
    });
}

fn launcher(backend: Rc<RefCell<Backend>>, vm: ViewModel, input_ref: NodeRef) -> impl View {
    let query = vm.query;
    let hits = vm.hits;
    let selected = vm.selected;
    let loading = vm.loading;
    let preview = vm.preview;
    let zoom = vm.preview_zoom;
    let idle = vm.idle_previews;
    let hold = vm.hold_previews;

    let on_input = {
        let backend = backend.clone();
        move |text| backend.borrow_mut().set_query(text)
    };
    let on_down = {
        let backend = backend.clone();
        move || backend.borrow_mut().move_selection(1)
    };
    let on_up = {
        let backend = backend.clone();
        move || backend.borrow_mut().move_up()
    };
    let on_enter = {
        let backend = backend.clone();
        move || activate(backend.clone())
    };
    let on_tab = {
        let backend = backend.clone();
        move || backend.borrow_mut().autocomplete()
    };
    let on_escape = {
        let backend = backend.clone();
        move || backend.borrow_mut().hide()
    };

    let search = SearchInput::new()
        .value(query)
        .placeholder("Search apps and files, > for commands, = for math, g to search the web")
        .a11y_label("Search applications")
        .node_ref(input_ref)
        .on_input(on_input)
        .on_key(Key::Down, on_down)
        .on_key(Key::Up, on_up)
        .on_key(Key::Enter, on_enter)
        .on_key(Key::Tab, on_tab)
        .on_key(Key::Escape, on_escape);

    let list_backend = backend.clone();
    let list = List::new(
        move || hits.get(),
        |hit: &Hit| hit.key(),
        move |hit: Hit| {
            let file = match &hit.action {
                Action::App(entry) => Some(entry.path.clone()),
                _ => None,
            };
            ui::result_row(hit.title, hit.detail, file)
        },
    )
    .selected(selected)
    .selection_mode(SelectionMode::Single)
    .estimated_row_height(44.0)
    .a11y_label("Applications")
    .grow(1.0)
    .min_height(180.0)
    .on_activate(move |_| activate(list_backend.clone()));
    #[cfg(windows)]
    let list = list.native(mitsuami::winui::without_item_animations());

    let message = Text::new(move || {
        if loading.get() {
            "Indexing applications...".to_owned()
        } else {
            ui::tagline().to_owned()
        }
    })
    .text_style(TextStyle::Body)
    .hidden(move || !hits.get().is_empty());

    let opacity = move || {
        let zoom = zoom.get();
        if idle.get() {
            0.84 + zoom * 0.16
        } else {
            zoom
        }
    };
    let preview_name = move || {
        preview
            .get()
            .and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .unwrap_or_default()
    };
    let preview_panel = Group::new()
        .hidden(move || preview.get().is_none() || (!idle.get() && zoom.get() <= f32::EPSILON))
        .child(
            Column::new().gap(8.0).children((
                ui::preview_image(preview, opacity)
                    .width(move || (190.0 + zoom.get() * 170.0).px())
                    .height(move || (170.0 + zoom.get() * 120.0).px()),
                Text::new(preview_name)
                    .text_style(TextStyle::Body)
                    .weight(FontWeight::Semibold)
                    .max_lines(1),
                Text::new(move || {
                    if zoom.get() > 0.5 {
                        "Release Space to collapse".to_owned()
                    } else {
                        "Hold Space to expand".to_owned()
                    }
                })
                .text_style(TextStyle::Caption)
                .color(Color::SecondaryLabel)
                .hidden(move || !hold.get()),
            )),
        );

    let results = Column::new()
        .grow(1.0)
        .min_width(220.0)
        .children((message, list));
    let body = Row::new()
        .grow(1.0)
        .gap(12.0)
        .children((results, preview_panel));

    let settings_backend = backend.clone();
    let header = Row::new().align(Align::Center).children((
        Column::new().grow(1.0).children((
            Text::new("Blink").text_style(TextStyle::Title),
            Text::new("Launcher")
                .text_style(TextStyle::Caption)
                .color(Color::SecondaryLabel),
        )),
        Button::new("Settings").on_click(move || settings_backend.borrow_mut().open_settings()),
    ));

    let space_hint = ui::key_hint("Space", "Hold preview")
        .hidden(move || preview.get().is_none() || !hold.get());
    let footer = Row::new().gap(16.0).align(Align::Center).children((
        ui::key_hint("Enter", "Open"),
        ui::key_hint("Tab", "Complete"),
        space_hint,
        ui::key_hint("Esc", "Hide"),
    ));

    // On macOS 26 a header is the title bar's Liquid Glass, with the list scrolling under it.
    let search = Container::new()
        .header(cfg!(target_os = "macos"))
        .child(search);

    Column::new().grow(1.0).padding(16.0).gap(10.0).children((
        header,
        search,
        body,
        Separator::new(),
        footer,
    ))
}

fn preferences(backend: Rc<RefCell<Backend>>, setup: bool) -> impl View {
    let config = backend.borrow().config.clone();
    let hotkey = signal(config.hotkey);
    let idle = signal(config.previews.idle);
    let hold = signal(config.previews.hold_space);
    let error = signal(String::new());
    let title = if setup {
        "Welcome to Blink"
    } else {
        "Settings"
    };
    let subtitle = if setup {
        "A few quick choices, then everything is one hotkey away."
    } else {
        "Tune the launcher without leaving your keyboard."
    };

    let hotkey_field = TextInput::new()
        .bind(hotkey)
        .a11y_label("Global hotkey")
        .error(move || {
            let message = error.get();
            (!message.is_empty() && message.contains("hotkey")).then_some(message)
        });
    let error_text = Text::new(move || error.get())
        .text_style(TextStyle::Caption)
        .color(Color::Error)
        .hidden(move || error.get().is_empty());

    let save_backend = backend.clone();
    let save = move || {
        save_backend.borrow_mut().save_preferences(
            hotkey.get(),
            idle.get(),
            hold.get(),
            setup,
            error,
        );
    };
    let cancel_backend = backend.clone();
    let cancel = move || cancel_backend.borrow_mut().show();

    let general = Group::new().title("General").child(
        Column::new().gap(10.0).children((
            Text::new("Global hotkey").weight(FontWeight::Medium),
            hotkey_field,
            Text::new("Use modifiers and a key, such as Alt+Space or Ctrl+Shift+K.")
                .text_style(TextStyle::Caption)
                .color(Color::SecondaryLabel),
        )),
    );
    let previews = Group::new().title("Image previews").child(
        Column::new().gap(12.0).children((
            Row::new().align(Align::Center).children((
                Column::new().grow(1.0).children((
                    Text::new("Show automatically").weight(FontWeight::Medium),
                    Text::new("Decode the selected image at full quality, with no key held.")
                        .text_style(TextStyle::Caption)
                        .color(Color::SecondaryLabel),
                )),
                Switch::new("Show image previews automatically").bind(idle),
            )),
            Row::new().align(Align::Center).children((
                Column::new().grow(1.0).children((
                    Text::new("Hold Space to expand").weight(FontWeight::Medium),
                    Text::new("A quick tap still types a space; release to collapse the preview.")
                        .text_style(TextStyle::Caption)
                        .color(Color::SecondaryLabel),
                )),
                Switch::new("Expand image previews while Space is held").bind(hold),
            )),
        )),
    );

    let mut buttons = Row::new().gap(8.0).justify(Justify::End);
    if !setup {
        buttons = buttons.child(
            Button::new("Cancel")
                .role(ButtonRole::Cancel)
                .on_click(cancel),
        );
    }
    buttons = buttons.child(
        Button::new(if setup { "Get started" } else { "Save changes" })
            .role(ButtonRole::Default)
            .on_click(save),
    );

    Column::new().grow(1.0).padding(24.0).gap(16.0).children((
        Column::new().gap(4.0).children((
            Text::new(title).text_style(TextStyle::LargeTitle),
            Text::new(subtitle).color(Color::SecondaryLabel),
        )),
        ScrollView::new().grow(1.0).child(
            Column::new()
                .gap(16.0)
                .children((general, previews, error_text)),
        ),
        buttons,
    ))
}

fn content(backend: Rc<RefCell<Backend>>, vm: ViewModel, input_ref: NodeRef) -> impl View {
    let launcher_mode = vm.mode;
    let setup_mode = vm.mode;
    let settings_mode = vm.mode;
    let launcher_backend = backend.clone();
    let setup_backend = backend.clone();
    Column::new().grow(1.0).children((
        Show::new(
            move || launcher_mode.get() == Mode::Launcher,
            move || launcher(launcher_backend.clone(), vm, input_ref),
        ),
        Show::new(
            move || setup_mode.get() == Mode::Setup,
            move || preferences(setup_backend.clone(), true),
        ),
        Show::new(move || settings_mode.get() == Mode::Settings, {
            let backend = backend.clone();
            move || preferences(backend.clone(), false)
        }),
    ))
}

fn window(config: Config) -> Window {
    let open = signal(!config.setup_complete);
    let window_ref = node_ref();
    let input_ref = node_ref();
    let size = Size::new(config.theme.width, config.theme.height);
    let backend = Rc::new(RefCell::new(Backend::new(config, open, window_ref)));
    let vm = backend.borrow().view_model();
    let selection_hits = vm.hits;
    let selection = vm.selected;
    effect(move || {
        let hits = selection_hits.get();
        let selected = selection.get();
        if hits.is_empty() {
            if !selected.is_empty() {
                selection.set(Vec::new());
            }
        } else if !hits
            .iter()
            .any(|hit| selected.iter().any(|key| key == &hit.key()))
        {
            selection.set(vec![hits[0].key()]);
        }
    });

    let preview = vm.preview;
    effect(move || {
        let hits = selection_hits.get();
        let selected = selection.get();
        let path = selected.first().and_then(|key| {
            hits.iter()
                .find(|hit| hit.key() == *key)
                .and_then(|hit| match &hit.action {
                    Action::App(entry) if ui::is_image(&entry.path) => Some(entry.path.clone()),
                    _ => None,
                })
        });
        preview.set(path);
    });

    let focus_mode = vm.mode;
    effect(move || {
        if focus_mode.get() == Mode::Launcher {
            input_ref.focus();
        }
    });

    let show_backend = backend.clone();
    let settings_backend = backend.clone();
    let tray = TrayIcon::new("Blink")
        .tooltip("Blink")
        .icon(AppIcon::bytes(
            include_bytes!("../assets/blink.png").as_slice(),
        ))
        .menu(Menu::new("").children((
            MenuItem::new("Show Blink").on_select(move || {
                show_backend.borrow_mut().show();
                show_backend.borrow().present();
            }),
            MenuItem::new("Settings...").on_select(move || {
                settings_backend.borrow_mut().open_settings();
                settings_backend.borrow().present();
            }),
            MenuSeparator,
            MenuItem::new("Quit").role(MenuRole::Quit).on_select(quit),
        )));
    set_tray(tray);

    let reopen_backend = backend.clone();
    on_reopen(move |_| {
        reopen_backend.borrow_mut().show();
        reopen_backend.borrow().present();
    });

    let poll_backend = backend.clone();
    spawn_local(async move {
        loop {
            sleep(Duration::from_millis(16)).await;
            let present = poll_backend.borrow_mut().poll();
            if present {
                poll_backend.borrow().present();
            }
        }
    });

    let active_backend = backend.clone();
    Window::new("Blink")
        .size(WindowSize::Fixed(size))
        .bind(open)
        .resizable(false)
        .placement(Placement::Centred)
        .node_ref(window_ref)
        .on_open(move || input_ref.focus())
        .on_active_changed(move |active| active_backend.borrow_mut().active_changed(active))
        .content(move || content(backend.clone(), vm, input_ref))
}

pub fn run(config: Config) {
    App::new()
        .id("dev.omnizs.blink")
        .name("Blink")
        .icon(AppIcon::bytes(
            include_bytes!("../assets/blink.png").as_slice(),
        ))
        .single_instance()
        .runs_without_windows()
        .open(move || window(config))
        .run();
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}
