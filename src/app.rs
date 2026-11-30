use std::cell::RefCell;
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

#[derive(Clone, Copy)]
struct ViewModel {
    query: Signal<String>,
    hits: Signal<Vec<Hit>>,
    selected: Signal<Vec<String>>,
    loading: Signal<bool>,
}

enum AsyncActivation {
    Copy(String),
    OpenUrl(String),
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
    open: Signal<bool>,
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
        Self {
            query: signal(String::new()),
            hits: signal(Vec::new()),
            selected: signal(Vec::new()),
            loading: signal(true),
            entries: Vec::new(),
            engines: config.web,
            frecency: Frecency::load(),
            index: search::Index::new(config.paths),
            hotkeys,
            open,
            window,
            had_focus: false,
            shown_at: None,
            present_until: None,
        }
    }

    fn view_model(&self) -> ViewModel {
        ViewModel {
            query: self.query,
            hits: self.hits,
            selected: self.selected,
            loading: self.loading,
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

    fn set_query(&mut self, query: String) {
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

    fn show(&mut self) {
        self.open.set(true);
        self.had_focus = false;
        self.shown_at = Some(Instant::now());
        self.present_until = Some(Instant::now() + Duration::from_millis(2000));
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
        let now = Instant::now();
        let present = present
            || (self.open.get_untracked() && self.present_until.is_some_and(|until| until > now));
        if self.present_until.is_some_and(|until| until <= now) {
            self.present_until = None;
        }
        present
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

fn content(backend: Rc<RefCell<Backend>>, vm: ViewModel, input_ref: NodeRef) -> impl View {
    let query = vm.query;
    let hits = vm.hits;
    let selected = vm.selected;
    let loading = vm.loading;

    let on_input = {
        let backend = backend.clone();
        move |_| backend.borrow_mut().set_query(query.get())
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
        .bind(query)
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
    .on_activate(move |_| activate(list_backend.clone()));

    let message = Text::new(move || {
        if loading.get() {
            "Indexing applications...".to_owned()
        } else {
            ui::tagline().to_owned()
        }
    })
    .text_style(TextStyle::Body)
    .hidden(move || !hits.get().is_empty());

    let footer = Text::new("Enter open    Tab complete    Esc hide").text_style(TextStyle::Caption);

    // On macOS 26 a header is the title bar's Liquid Glass, with the list scrolling under it.
    let search = Container::new()
        .header(cfg!(target_os = "macos"))
        .child(search);

    Column::new()
        .grow(1.0)
        .padding(16.0)
        .gap(8.0)
        .children((search, message, list, footer))
}

fn window(config: Config) -> Window {
    let open = signal(false);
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

    let show_backend = backend.clone();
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
            MenuItem::new("Settings...").on_select(|| {
                if let Ok(path) = Config::path() {
                    if let Err(err) = open::that_detached(&path) {
                        warn!("cannot open settings: {err}");
                    }
                }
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
            sleep(Duration::from_millis(40)).await;
            let present = poll_backend.borrow_mut().poll();
            if present {
                poll_backend.borrow().present();
            }
        }
    });

    let active_backend = backend.clone();
    Window::new("")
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
