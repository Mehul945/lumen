#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use i_slint_backend_winit::WinitWindowAccessor;
use lumen::{
    actions,
    engine::{Hit, Index},
    icons::{IconCache, IconPixels, ICON_SIZE},
    quick,
    settings::{self, Settings},
};
use notify::{RecursiveMode, Watcher};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, SyncSender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

slint::include_modules!();

enum Work {
    Wake,
    Paths(Vec<PathBuf>),
    Root(PathBuf),
    Reindex,
    Used(String),
}
/// Searches and previews run on their own thread and read connection, so a
/// rebuild on the index worker never blocks typing or launching.
enum Lookup {
    Wake,
    Preview(Hit, u64),
}
type Pending = Arc<Mutex<Option<(String, String, u64)>>>;
type ActiveRoot = Arc<Mutex<PathBuf>>;

struct IconBatch {
    apps: Vec<(usize, String)>,
    generation: u64,
}
#[derive(Clone)]
struct IconRequests {
    pending: Arc<Mutex<Option<IconBatch>>>,
    wake: SyncSender<()>,
    epoch: Arc<AtomicU64>,
}
impl IconRequests {
    fn start(weak: slint::Weak<AppWindow>, generation: Arc<AtomicU64>) -> Self {
        let pending = Arc::new(Mutex::new(None::<IconBatch>));
        let slot = pending.clone();
        let epoch = Arc::new(AtomicU64::new(0));
        let revision = epoch.clone();
        let (wake, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("lumen-icons".into())
            .spawn(move || {
                let mut cache = IconCache::default();
                let mut cache_revision = 0;
                while rx.recv().is_ok() {
                    let request = slot.lock().unwrap().take();
                    let Some(batch) = request else {
                        continue;
                    };
                    let current = revision.load(Ordering::Relaxed);
                    if current != cache_revision {
                        cache.clear();
                        cache_revision = current;
                    }
                    for (index, path) in batch.apps {
                        if generation.load(Ordering::Relaxed) != batch.generation {
                            break;
                        }
                        let Some(pixels) = cache.load(std::path::Path::new(&path)) else {
                            continue;
                        };
                        let gen = generation.clone();
                        let g = batch.generation;
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            if gen.load(Ordering::Relaxed) != g {
                                return;
                            }
                            let matches = RESULTS.with(|r| {
                                r.borrow()
                                    .get(index)
                                    .is_some_and(|h| h.kind == "App" && h.path == path)
                            });
                            if !matches {
                                return;
                            }
                            let model = ui.get_results();
                            if let Some(rows) =
                                model.as_any().downcast_ref::<VecModel<SearchItem>>()
                            {
                                if let Some(mut row) = rows.row_data(index) {
                                    row.native_icon = icon_image(&pixels);
                                    row.has_native_icon = true;
                                    rows.set_row_data(index, row);
                                }
                            }
                        });
                    }
                }
            })
            .expect("start application icon worker");
        Self {
            pending,
            wake,
            epoch,
        }
    }
    fn submit(&self, apps: Vec<(usize, String)>, generation: u64) {
        if apps.is_empty() {
            return;
        }
        *self.pending.lock().unwrap() = Some(IconBatch { apps, generation });
        let _ = self.wake.try_send(());
    }
    fn invalidate(&self) {
        self.epoch.fetch_add(1, Ordering::Relaxed);
    }
}
fn icon_image(pixels: &IconPixels) -> slint::Image {
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &pixels.rgba,
        ICON_SIZE,
        ICON_SIZE,
    );
    slint::Image::from_rgba8_premultiplied(buffer)
}

fn result_subtitle(hit: &Hit) -> String {
    if !matches!(hit.kind.as_str(), "File" | "Folder") {
        return hit.detail.clone();
    }
    let path = std::path::Path::new(&hit.path);
    let location = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Computer".into());
    let label = if hit.kind == "Folder" {
        "Folder"
    } else {
        match path.extension().and_then(|s| s.to_str()).unwrap_or("") {
            "md" => "Markdown document",
            "txt" => "Text document",
            "csv" => "Spreadsheet",
            "pdf" => "PDF document",
            "rs" => "Rust source",
            "png" | "jpg" | "jpeg" => "Image",
            _ => "File",
        }
    };
    format!("{label} · {location}")
}

fn ui_status(weak: &slint::Weak<AppWindow>, text: String) {
    let _ = weak.upgrade_in_event_loop(move |ui| {
        if ["failed", "unavailable", "Cannot", "Could not"]
            .iter()
            .any(|s| text.contains(s))
        {
            ui.set_notification(text.clone().into());
        }
        ui.set_status(text.into());
    });
}

fn show_palette(ui: &AppWindow, center: bool) {
    begin_presentation();
    // Reopen into one consistent launcher state, including after a focus dismissal.
    ui.set_query("".into());
    ui.set_filter("All".into());
    ui.set_settings_open(false);
    ui.set_about_open(false);
    ui.set_detail_open(false);
    ui.invoke_search("".into(), "All".into());
    let _ = ui.show();
    ui.window().request_redraw();
    ui.window().with_winit_window(|window| {
        if center {
            if let Some(monitor) = window
                .current_monitor()
                .or_else(|| window.primary_monitor())
            {
                let size = monitor.size();
                let origin = monitor.position();
                let panel = window.outer_size();
                window.set_outer_position(
                    i_slint_backend_winit::winit::dpi::PhysicalPosition::new(
                        origin.x + (size.width as i32 - panel.width as i32) / 2,
                        origin.y + (size.height as i32 / 8),
                    ),
                );
            }
        }
        window.focus_window();
    });
    ui.invoke_focus_search();
}

fn begin_presentation() {
    PRESENTATION.with(|v| v.set(v.get().wrapping_add(1)));
    FOCUSED_PRESENTATION.with(|v| v.set(0));
}

fn show_launch_error(ui: &AppWindow, message: String) {
    begin_presentation();
    ui.set_notification(message.clone().into());
    ui.set_status(message.into());
    let _ = ui.show();
    ui.window().with_winit_window(|w| w.focus_window());
    ui.invoke_focus_search();
}

fn install_dismissal_handler(ui: &AppWindow) {
    // Native events catch Escape even when a settings input or button owns focus.
    // Focus loss is the desktop's outside-click signal; no global mouse polling.
    let weak = ui.as_weak();
    ui.window().on_winit_window_event(move |_, event| {
        use i_slint_backend_winit::{
            winit::{event::{ElementState, WindowEvent}, keyboard::{Key, NamedKey}},
            WinitWindowEventResult,
        };
        let escape = matches!(event, WindowEvent::KeyboardInput { event, .. }
            if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Escape));
        let epoch=PRESENTATION.with(Cell::get);
        if matches!(event,WindowEvent::Focused(true)) {FOCUSED_PRESENTATION.with(|v|v.set(epoch));}
        let lost_focus = matches!(event, WindowEvent::Focused(false)) && FOCUSED_PRESENTATION.with(|v|v.replace(0)==epoch);

        if escape || lost_focus {
            let weak = weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    let still_unfocused = ui.window().with_winit_window(|w| !w.has_focus()).unwrap_or(true);
                    if escape || (PRESENTATION.with(Cell::get)==epoch && still_unfocused) { ui.invoke_dismiss(); }
                }
            });
        }
        if escape { WinitWindowEventResult::PreventDefault } else { WinitWindowEventResult::Propagate }
    });
}

fn watch_tree(
    watcher: &mut Option<notify::RecommendedWatcher>,
    root: &std::path::Path,
    watched: &mut HashSet<PathBuf>,
) -> bool {
    let Some(w) = watcher.as_mut() else {
        return false;
    };
    let mut ok = true;
    // Register only visible directories. Recursive OS registration would also
    // watch excluded caches/build trees and waste thousands of watch handles.
    for e in walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            e.depth() == 0 || !lumen::engine::excluded(&e.file_name().to_string_lossy())
        })
        .filter_map(Result::ok)
    {
        if e.file_type().is_dir() && !watched.contains(e.path()) {
            if w.watch(e.path(), RecursiveMode::NonRecursive).is_ok() {
                watched.insert(e.path().into());
            } else {
                ok = false;
            }
        }
    }
    ok
}

fn clear_searching(weak: &slint::Weak<AppWindow>, generation: &Arc<AtomicU64>, g: u64) {
    let gen = generation.clone();
    let _ = weak.upgrade_in_event_loop(move |ui| {
        if gen.load(Ordering::Relaxed) == g {
            ui.set_searching(false);
        }
    });
}

fn start_searcher(
    weak: slint::Weak<AppWindow>,
    rx: mpsc::Receiver<Lookup>,
    pending: Pending,
    generation: Arc<AtomicU64>,
    index: Option<Index>,
    icon_requests: IconRequests,
    clipboard_stale: Arc<AtomicBool>,
) {
    std::thread::Builder::new()
        .name("lumen-search".into())
        .spawn(move || {
            let mut clipboard_cache: Option<Result<String, String>> = None;
            // A request may already be waiting from before this thread started.
            let mut next = Some(Lookup::Wake);
            while let Some(msg) = next.take().or_else(|| rx.recv().ok()) {
                if let Lookup::Preview(hit, g) = msg {
                    let body = actions::preview(&hit);
                    let gen = generation.clone();
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        if gen.load(Ordering::Relaxed) != g {
                            return;
                        }
                        let valid = RESULTS.with(|r| {
                            r.borrow()
                                .get(ui.get_selected().max(0) as usize)
                                .is_some_and(|h| h.path == hit.path)
                        });
                        if valid {
                            ui.set_preview_title(hit.name.into());
                            ui.set_preview_path(hit.path.into());
                            ui.set_preview_body(body.into());
                        }
                    });
                }
                let request = pending.lock().unwrap().take();
                let Some((query, filter, g)) = request else {
                    continue;
                };
                if clipboard_stale.swap(false, Ordering::Relaxed) {
                    clipboard_cache = None;
                }
                let start = Instant::now();
                let result = if filter == "Action" {
                    Ok(quick::local_actions(&query))
                } else if filter == "Clipboard" {
                    match clipboard_cache.get_or_insert_with(actions::read_clipboard) {
                        Ok(text) => Ok(quick::clipboard_hits(text, &query)),
                        Err(e) => {
                            ui_status(&weak, e.clone());
                            Ok(vec![])
                        }
                    }
                } else if let Some(index) = index.as_ref() {
                    index.search(&query, &filter)
                } else {
                    // Without an index, answers, actions and web search still work.
                    Ok(vec![])
                };
                let total = index.as_ref().map_or(0, Index::count);
                match result {
                    Ok(mut hits) => {
                        if filter == "All" {
                            if let Some(h) = quick::answer(&query) {
                                hits.insert(0, h);
                            }
                            if !query.trim().is_empty() {
                                for action in quick::local_actions(&query).into_iter().filter(|h| {
                                    quick::action_key(&h.path) == query.trim().to_lowercase()
                                }) {
                                    if hits.iter().any(|h| h.kind == "App") {
                                        hits.push(action);
                                    } else {
                                        hits.insert(0, action);
                                    }
                                }
                                hits.push(quick::web(&query));
                            }
                        }
                        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
                        let gen = generation.clone();
                        let load_icons = !(query.trim().is_empty() && filter == "All");
                        let icon_dispatch = icon_requests.clone();
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            if gen.load(Ordering::Relaxed) != g {
                                return;
                            }
                            let mut offset = 6;
                            let rows = hits
                                .iter()
                                .enumerate()
                                .map(|(i, h)| {
                                    let section = if i == 0 {
                                        "Top Hit"
                                    } else if i == 1 || hits[i - 1].kind != h.kind {
                                        match h.kind.as_str() {
                                            "App" => "Applications",
                                            "Folder" => "Folders",
                                            "Answer" => "Answers",
                                            "Web" => "Search the Web",
                                            "Action" => "Actions",
                                            "Clipboard" => "Clipboard",
                                            _ => "Documents",
                                        }
                                    } else {
                                        ""
                                    };
                                    let row_offset = offset;
                                    offset += if section.is_empty() { 44 } else { 66 };
                                    SearchItem {
                                        title: h.name.clone().into(),
                                        subtitle: result_subtitle(h).into(),
                                        kind: h.kind.clone().into(),
                                        glyph: match h.kind.as_str() {
                                            "App" => "◈",
                                            "Folder" => "▣",
                                            "Answer" => "=",
                                            "Web" => "◎",
                                            _ => "▤",
                                        }
                                        .into(),
                                        section: section.into(),
                                        offset: row_offset,
                                        shortcut: quick::action_key(&h.path).into(),
                                        native_icon: slint::Image::default(),
                                        has_native_icon: false,
                                    }
                                })
                                .collect::<Vec<_>>();
                            ui.set_results(ModelRc::new(VecModel::from(rows)));
                            ui.set_selected(0);
                            ui.set_searching(false);
                            ui.set_timing(
                                format!(
                                    "{} results • {elapsed:.1} ms • {total} indexed",
                                    hits.len()
                                )
                                .into(),
                            );
                            let apps = if load_icons {
                                hits.iter()
                                    .enumerate()
                                    .filter(|(_, h)| h.kind == "App")
                                    .map(|(i, h)| (i, h.path.clone()))
                                    .collect()
                            } else {
                                Vec::new()
                            };
                            RESULTS.with(|r| *r.borrow_mut() = hits);
                            icon_dispatch.submit(apps, g);
                            ui.invoke_choose(0);
                        });
                    }
                    Err(e) => {
                        ui_status(&weak, format!("Search failed: {e}"));
                        clear_searching(&weak, &generation, g);
                    }
                }
            }
        })
        .expect("start search worker");
}

fn show_root(weak: &slint::Weak<AppWindow>, root: &std::path::Path) {
    let text = root.to_string_lossy().into_owned();
    let _ = weak.upgrade_in_event_loop(move |ui| ui.set_root_path(text.into()));
}

#[allow(clippy::too_many_arguments)]
fn start_worker(
    weak: slint::Weak<AppWindow>,
    tx: SyncSender<Work>,
    rx: mpsc::Receiver<Work>,
    pending: Pending,
    generation: Arc<AtomicU64>,
    initial: Settings,
    icon_requests: IconRequests,
    lookups: mpsc::Receiver<Lookup>,
    clipboard_stale: Arc<AtomicBool>,
    active_root: ActiveRoot,
) {
    std::thread::spawn(move || {
        let searcher = |index: Option<Index>| {
            start_searcher(
                weak.clone(),
                lookups,
                pending.clone(),
                generation.clone(),
                index,
                icon_requests.clone(),
                clipboard_stale,
            )
        };
        let dir = settings::data_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            ui_status(&weak, format!("Cannot create index: {e}"));
            searcher(None);
            return;
        }
        let mut index = match Index::open(&dir.join("index.db")) {
            Ok(i) => i,
            Err(e) => {
                ui_status(&weak, format!("Cannot open index: {e}"));
                searcher(None);
                return;
            }
        };
        match Index::open_reader(&dir.join("index.db")) {
            Ok(reader) => searcher(Some(reader)),
            Err(e) => {
                ui_status(&weak, format!("Cannot open index for search: {e}"));
                searcher(None);
            }
        }
        let overflow = Arc::new(AtomicBool::new(false));
        let over = overflow.clone();
        let watch_tx = tx.clone();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| match event {
                Ok(e) if !matches!(e.kind, notify::EventKind::Access(_)) => {
                    if watch_tx.try_send(Work::Paths(e.paths)).is_err() {
                        over.store(true, Ordering::Relaxed);
                        let _ = watch_tx.try_send(Work::Wake);
                    }
                }
                Err(_) => {
                    over.store(true, Ordering::Relaxed);
                    let _ = watch_tx.try_send(Work::Wake);
                }
                _ => {}
            })
            .ok();
        let mut config = initial;
        let mut watched = HashSet::new();
        let mut watch_ok = watch_tree(&mut watcher, &config.root, &mut watched);
        let rebuild = |index: &mut Index, root: &std::path::Path| {
            ui_status(&weak, "Updating local index…".into());
            match index.rebuild(root) {
                Ok((n, skipped, ms)) => ui_status(
                    &weak,
                    format!(
                        "{n} items indexed • {ms} ms{}",
                        if skipped > 0 {
                            format!(" • {skipped} inaccessible paths")
                        } else {
                            String::new()
                        }
                    ),
                ),
                Err(e) => ui_status(&weak, format!("Index failed: {e}")),
            }
        };
        rebuild(&mut index, &config.root);
        if !watch_ok {
            ui_status(
                &weak,
                "Live updates unavailable. Use Settings → Reindex.".into(),
            );
        }
        let mut dirty = HashSet::new();
        let mut dirty_since = Instant::now();
        loop {
            let msg = if dirty.is_empty() {
                rx.recv().ok()
            } else {
                rx.recv_timeout(Duration::from_millis(180)).ok()
            };
            let Some(msg) = msg else {
                if dirty.is_empty() {
                    break;
                }
                flush(
                    &mut index,
                    &config.root,
                    &mut dirty,
                    &weak,
                    &pending,
                    &generation,
                    watch_ok,
                );
                continue;
            };
            match msg {
                Work::Wake => {}
                Work::Paths(paths) => {
                    if dirty.is_empty() {
                        dirty_since = Instant::now();
                    }
                    for path in paths {
                        if path.strip_prefix(&config.root).ok().is_some_and(|p| {
                            p.components()
                                .any(|c| lumen::engine::excluded(&c.as_os_str().to_string_lossy()))
                        }) {
                            continue;
                        }
                        if path.is_dir() {
                            watch_ok &= watch_tree(&mut watcher, &path, &mut watched);
                        } else if !path.exists() {
                            watched.retain(|p| {
                                if p.starts_with(&path) {
                                    if let Some(w) = watcher.as_mut() {
                                        let _ = w.unwatch(p);
                                    }
                                    false
                                } else {
                                    true
                                }
                            });
                        }
                        dirty.insert(path);
                    }
                    if dirty.len() > 2048 {
                        dirty.clear();
                        overflow.store(true, Ordering::Relaxed);
                    }
                }
                Work::Root(root) => {
                    if !root.is_dir() {
                        ui_status(&weak, "Choose an existing folder; index unchanged.".into());
                        show_root(&weak, &config.root);
                        continue;
                    }
                    let root = match dunce::canonicalize(root) {
                        Ok(r) => r,
                        Err(e) => {
                            ui_status(&weak, format!("Cannot read folder: {e}"));
                            show_root(&weak, &config.root);
                            continue;
                        }
                    };
                    let next = Settings { root };
                    if let Err(e) = next.save() {
                        ui_status(&weak, format!("Could not save settings: {e}"));
                        show_root(&weak, &config.root);
                        continue;
                    }
                    *active_root.lock().unwrap() = next.root.clone();
                    show_root(&weak, &next.root);
                    if let Some(w) = watcher.as_mut() {
                        for p in watched.drain() {
                            let _ = w.unwatch(&p);
                        }
                    }
                    config = next;
                    icon_requests.invalidate();
                    watch_ok = watch_tree(&mut watcher, &config.root, &mut watched);
                    rebuild(&mut index, &config.root);
                    dirty.clear();
                    refresh(&pending, &generation, &weak);
                }
                Work::Reindex => {
                    icon_requests.invalidate();
                    rebuild(&mut index, &config.root);
                    refresh(&pending, &generation, &weak);
                }
                Work::Used(path) => {
                    let _ = index.record(&path);
                }
            }
            if overflow.swap(false, Ordering::Relaxed) {
                rebuild(&mut index, &config.root);
                refresh(&pending, &generation, &weak);
            }
            if !dirty.is_empty() && dirty_since.elapsed() > Duration::from_millis(500) {
                flush(
                    &mut index,
                    &config.root,
                    &mut dirty,
                    &weak,
                    &pending,
                    &generation,
                    watch_ok,
                );
            }
        }
    });
}

fn refresh(pending: &Pending, generation: &Arc<AtomicU64>, weak: &slint::Weak<AppWindow>) {
    let pending = pending.clone();
    let gen = generation.clone();
    let _ = weak.upgrade_in_event_loop(move |ui| {
        let g = gen.fetch_add(1, Ordering::Relaxed) + 1;
        *pending.lock().unwrap() =
            Some((ui.get_query().to_string(), ui.get_filter().to_string(), g));
        ui.invoke_search(ui.get_query(), ui.get_filter());
    });
}

fn flush(
    index: &mut Index,
    root: &std::path::Path,
    dirty: &mut HashSet<PathBuf>,
    weak: &slint::Weak<AppWindow>,
    pending: &Pending,
    generation: &Arc<AtomicU64>,
    watch_ok: bool,
) {
    let mut error = None;
    for path in dirty.drain() {
        if let Err(e) = index.update_path(root, &path) {
            error = Some(e.to_string());
        }
    }
    ui_status(
        weak,
        if let Some(e) = error {
            format!("Update failed: {e}")
        } else {
            format!(
                "{} items • {}",
                index.count(),
                if watch_ok {
                    "Live updates on"
                } else {
                    "Manual reindex required"
                }
            )
        },
    );
    refresh(pending, generation, weak);
}

thread_local! {
    static RESULTS: RefCell<Vec<Hit>> = const { RefCell::new(Vec::new()) };
    static PRESENTATION: Cell<u64> = const { Cell::new(0) };
    static FOCUSED_PRESENTATION: Cell<u64> = const { Cell::new(0) };
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let command_args: Vec<String> = std::env::args().collect();
    if let Some(position) = command_args.iter().position(|a| a == "--diagnose-apps") {
        let output = command_args
            .get(position + 1)
            .ok_or("--diagnose-apps requires a report filename")?;
        let apps = lumen::engine::applications();
        let mut cache = IconCache::default();
        let loaded = apps
            .iter()
            .take(24)
            .filter(|(_, p)| cache.load(p).is_some())
            .count();
        let teams: Vec<_> = apps
            .iter()
            .filter(|(n, _)| lumen::engine::app_matches(n, "teams"))
            .map(|(n, p)| serde_json::json!({"name":n,"icon_loaded":cache.load(p).is_some()}))
            .collect();
        let report = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"discovered_apps":apps.len(),"icons_tested":apps.len().min(24),"icons_loaded":loaded,"teams":teams});
        std::fs::write(output, serde_json::to_vec_pretty(&report)?)?;
        return Ok(());
    }
    if std::env::args().any(|a| a == "--help") {
        println!("Lumen 0.3.3\nNative local search. Alt+Space opens/hides.\n--toggle: toggle existing instance\n--root PATH: select indexed folder\n--diagnose-apps FILE: write app/icon diagnostic counts without launching apps\nLUMEN_DATA_DIR: override settings/index directory");
        return Ok(());
    }
    let listener = match TcpListener::bind("127.0.0.1:38471") {
        Ok(l) => l,
        Err(e) => {
            if let Ok(mut stream) =
                TcpStream::connect_timeout(&"127.0.0.1:38471".parse()?, Duration::from_secs(1))
            {
                stream.write_all(b"LUMEN/1 TOGGLE\n")?;
                stream.set_read_timeout(Some(Duration::from_secs(1)))?;
                let mut reply = [0; 11];
                stream.read_exact(&mut reply)?;
                if &reply == b"LUMEN/1 OK\n" {
                    if std::env::args().any(|a| a == "--root") {
                        return Err("Lumen is already running; --root was not applied. Change the folder in Settings, or quit Lumen and start it again with --root.".into());
                    }
                    return Ok(());
                }
                return Err("Port 38471 is occupied by another service".into());
            }
            return Err(e.into());
        }
    };
    let mut config = Settings::load();
    let args: Vec<String> = std::env::args().collect();
    let explicit_root = args.iter().position(|a| a == "--root");
    if let Some(pos) = explicit_root {
        config.root = PathBuf::from(args.get(pos + 1).ok_or("--root requires a folder")?);
    }
    let mut startup_notice = None;
    match dunce::canonicalize(&config.root) {
        Ok(root) if root.is_dir() => {
            config.root = root;
            config.save()?;
        }
        Ok(_) if explicit_root.is_some() => return Err("Search root must be a directory".into()),
        Err(e) if explicit_root.is_some() => return Err(e.into()),
        _ => {
            // A saved folder on an unplugged drive must not stop Lumen starting.
            // Settings are not overwritten, so the folder returns once available.
            startup_notice = Some(format!(
                "Search folder {} is unavailable; searching your home folder instead.",
                config.root.display()
            ));
            config.root = dunce::canonicalize(settings::home())?;
        }
    }
    let active_root: ActiveRoot = Arc::new(Mutex::new(config.root.clone()));
    let ui = AppWindow::new()?;
    #[cfg(windows)]
    ui.set_ui_font("Segoe UI".into());
    ui.set_root_path(config.root.to_string_lossy().into_owned().into());
    install_dismissal_handler(&ui);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
            let mut buf = [0; 15];
            if stream.read_exact(&mut buf).is_ok() && &buf == b"LUMEN/1 TOGGLE\n" {
                let _ = stream.write_all(b"LUMEN/1 OK\n");
                let _ = weak.upgrade_in_event_loop(|ui| {
                    if ui.window().is_visible() {
                        let _ = ui.hide();
                    } else {
                        show_palette(&ui, false);
                    }
                });
            }
        }
    });
    let pending: Pending = Arc::new(Mutex::new(None));
    let generation = Arc::new(AtomicU64::new(0));
    let icon_requests = IconRequests::start(ui.as_weak(), generation.clone());
    // Large enough that ordinary bursts of file events (unzip, checkout) queue
    // as path updates instead of overflowing into a full rebuild.
    let (tx, rx) = mpsc::sync_channel(4096);
    let (lookup_tx, lookup_rx) = mpsc::sync_channel::<Lookup>(16);
    let clipboard_stale = Arc::new(AtomicBool::new(false));
    let weak = ui.as_weak();
    let p = pending.clone();
    let g = generation.clone();
    let t = lookup_tx.clone();
    ui.on_search(move |q, f| {
        let id = g.fetch_add(1, Ordering::Relaxed) + 1;
        *p.lock().unwrap() = Some((q.to_string(), f.to_string(), id));
        let _ = t.try_send(Lookup::Wake);
        if let Some(ui) = weak.upgrade() {
            ui.set_searching(true);
            ui.set_notification("".into());
            ui.set_preview_body("Loading preview…".into());
        }
    });
    let weak = ui.as_weak();
    let t = lookup_tx.clone();
    let g = generation.clone();
    ui.on_choose(move |i|{
        if let Some(h)=RESULTS.with(|r|r.borrow().get(i.max(0) as usize).cloned()){let _=t.try_send(Lookup::Preview(h,g.load(Ordering::Relaxed)));}
        else if let Some(ui)=weak.upgrade(){ui.set_preview_title("No matching items".into());ui.set_preview_path("".into());ui.set_preview_body("Try fewer letters, another filter, or choose a folder in Settings.\n\nExamples:\n  budget\n  24 * 7\n  10 km to mi\n  ? rust documentation".into());}
    });
    let (launch_tx, launch_rx) = mpsc::sync_channel::<(Hit, bool, u64)>(1);
    let weak = ui.as_weak();
    let used = tx.clone();
    let current_query = generation.clone();
    std::thread::Builder::new()
        .name("lumen-launch".into())
        .spawn(move || {
            for (hit, reveal, query_version) in launch_rx {
                let query = current_query.clone();
                let immediate_query = current_query.clone();
                let weak_error = weak.clone();
                let report = move |message: String| {
                    let _ = weak_error.upgrade_in_event_loop(move |ui| {
                        if query.load(Ordering::Relaxed) == query_version {
                            show_launch_error(&ui, message);
                        }
                    });
                };
                match actions::open_monitored(&hit, reveal, report) {
                    Ok(()) => {
                        if !reveal && matches!(hit.kind.as_str(), "App" | "File" | "Folder") {
                            let _ = used.try_send(Work::Used(hit.path));
                        }
                    }
                    Err(message) => {
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            if immediate_query.load(Ordering::Relaxed) == query_version {
                                show_launch_error(&ui, message);
                            }
                        });
                    }
                }
            }
        })
        .expect("start application launch worker");
    for action in 0..3 {
        let launcher = launch_tx.clone();
        let launch_generation = generation.clone();
        let weak = ui.as_weak();
        let t = tx.clone();
        let active_root = active_root.clone();
        let callback = move |i: i32| {
            if weak.upgrade().is_some_and(|ui| ui.get_searching()) {
                return;
            }
            let Some(h) = RESULTS.with(|r| r.borrow().get(i.max(0) as usize).cloned()) else {
                return;
            };
            if action == 1 && matches!(h.kind.as_str(), "Answer" | "Web" | "Action" | "Clipboard") {
                return;
            }
            if h.kind == "Action" && action == 0 {
                if let Some(ui) = weak.upgrade() {
                    match h.path.as_str() {
                        "lumen:settings" => {
                            ui.set_settings_open(true);
                            ui.set_about_open(false);
                            ui.invoke_focus_search();
                        }
                        "lumen:reindex" => {
                            let _ = t.try_send(Work::Reindex);
                            ui.set_notification("Refreshing local index…".into());
                        }
                        "lumen:folder" => {
                            let mut folder = h.clone();
                            // The indexed folder, not unsaved text in the Settings field.
                            let root = active_root.lock().unwrap().clone();
                            folder.path = root.to_string_lossy().into_owned();
                            folder.kind = "Folder".into();
                            match actions::open(&folder, false) {
                                Ok(()) => {
                                    let _ = ui.hide();
                                }
                                Err(e) => ui.set_notification(e.into()),
                            }
                        }
                        "lumen:about" => {
                            ui.set_about_open(true);
                            ui.set_settings_open(false);
                            ui.invoke_focus_search();
                        }
                        "lumen:hide" => {
                            let _ = ui.hide();
                        }
                        "lumen:quit" => {
                            let _ = slint::quit_event_loop();
                        }
                        _ => ui.set_notification("Unknown local action".into()),
                    }
                }
                return;
            }
            if action < 2 && !matches!(h.kind.as_str(), "Answer" | "Clipboard") {
                match launcher.try_send((h, action == 1, launch_generation.load(Ordering::Relaxed)))
                {
                    Ok(()) => {
                        if let Some(ui) = weak.upgrade() {
                            let _ = ui.hide();
                        }
                    }
                    Err(_) => {
                        if let Some(ui) = weak.upgrade() {
                            ui.set_notification(
                                "Another launch is pending; try again shortly.".into(),
                            );
                        }
                    }
                }
                return;
            }
            let result = if action == 2 {
                actions::copy(&h.path)
            } else {
                actions::open(&h, action == 1)
            };
            if let Some(ui) = weak.upgrade() {
                match result {
                    Ok(()) => {
                        let message =
                            if action == 2 || matches!(h.kind.as_str(), "Answer" | "Clipboard") {
                                "Copied to clipboard"
                            } else {
                                "Opened with default application"
                            };
                        ui.set_status(message.into());
                        ui.set_notification(message.into());
                        if action < 2 && !matches!(h.kind.as_str(), "Answer" | "Clipboard") {
                            let _ = ui.hide();
                        }
                        if action == 0 && matches!(h.kind.as_str(), "App" | "File" | "Folder") {
                            let _ = t.try_send(Work::Used(h.path));
                        }
                    }
                    Err(e) => {
                        ui.set_notification(e.clone().into());
                        ui.set_status(e.into());
                    }
                }
            }
        };
        match action {
            0 => ui.on_activate(callback),
            1 => ui.on_reveal(callback),
            _ => ui.on_copy_path(callback),
        }
    }
    let t = tx.clone();
    ui.on_save_root(move |s| {
        let _ = t.try_send(Work::Root(PathBuf::from(s.as_str())));
    });
    let t = tx.clone();
    ui.on_reindex(move || {
        let _ = t.try_send(Work::Reindex);
    });
    let stale = clipboard_stale.clone();
    let weak = ui.as_weak();
    ui.on_refresh_clipboard(move || {
        stale.store(true, Ordering::Relaxed);
        if let Some(ui) = weak.upgrade() {
            ui.invoke_search(ui.get_query(), ui.get_filter());
        }
    });
    let weak = ui.as_weak();
    ui.on_dismiss(move || {
        if let Some(ui) = weak.upgrade() {
            let _ = ui.hide();
        }
    });
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    let weak = ui.as_weak();
    ui.on_drag_window(move |dx, dy| {
        if let Some(ui) = weak.upgrade() {
            let p = ui.window().position();
            let scale = ui.window().scale_factor();
            ui.window().set_position(slint::PhysicalPosition::new(
                p.x + (dx * scale).round() as i32,
                p.y + (dy * scale).round() as i32,
            ));
        }
    });
    let weak = ui.as_weak();
    ui.window().on_close_requested(move || {
        if let Some(ui) = weak.upgrade() {
            let _ = ui.hide();
        }
        slint::CloseRequestResponse::KeepWindowShown
    });
    let hotkey = global_hotkey::hotkey::HotKey::new(
        Some(global_hotkey::hotkey::Modifiers::ALT),
        global_hotkey::hotkey::Code::Space,
    );
    let manager = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        None
    } else {
        global_hotkey::GlobalHotKeyManager::new().ok()
    };
    if manager.as_ref().is_some_and(|m| m.register(hotkey).is_ok()) {
        let weak = Mutex::new(ui.as_weak());
        global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(
            move |e: global_hotkey::GlobalHotKeyEvent| {
                if e.state == global_hotkey::HotKeyState::Pressed {
                    let _ = weak.lock().unwrap().upgrade_in_event_loop(|ui| {
                        if ui.window().is_visible() {
                            let _ = ui.hide();
                        } else {
                            show_palette(&ui, false);
                        }
                    });
                }
            },
        ));
        ui.set_shortcut_status("Alt+Space opens / hides Lumen".into());
    } else {
        ui.set_shortcut_status(
            "Shortcut unavailable: bind `lumen --toggle` in desktop keyboard settings".into(),
        );
    }
    start_worker(
        ui.as_weak(),
        tx,
        rx,
        pending,
        generation,
        config,
        icon_requests,
        lookup_rx,
        clipboard_stale,
        active_root,
    );
    ui.invoke_search("".into(), "All".into());
    show_palette(&ui, true);
    if let Some(notice) = startup_notice {
        ui.set_notification(notice.clone().into());
        ui.set_status(notice.into());
    }
    slint::run_event_loop_until_quit()?;
    drop(manager);
    Ok(())
}
