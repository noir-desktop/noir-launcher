use std::cell::{Cell, RefCell};
use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gtk4::accessible::{Property, State};
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    AccessibleTristate, Application, ApplicationWindow, Box as GtkBox, Button, CenterBox,
    CssProvider, Entry, EventControllerFocus, EventControllerKey, FlowBox, Label, ListBox,
    ListBoxRow, Orientation, PolicyType, ScrolledWindow, SelectionMode,
};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::anim;
use crate::chrome::{self, ChromeButton};
use crate::config;
use crate::desktop::{load_desktop_apps, DesktopApp};
use crate::dmenu::DmenuEntry;
use crate::exec::{execute_item, run_inline_script, Execution};
use crate::icons::{app_icon, glyph_by_name, glyph_for, glyph_image, glyph_image_sized, Glyph};
use crate::scripts::load_scripts;
use crate::search::{browse_entries, submenu_entries, EntryKind, FilterMode, SearchItem};
use crate::usage::{state_file, usage_key, UsageStore};

use crate::visibility::Visibility;

const MAX_DMENU_ROWS: usize = 50;

fn apply_horizontal_offset(window: &ApplicationWindow, offset_x: i64, window_width: i32) {
    let margin = gdk::Display::default().and_then(|display| {
        let monitor = window
            .surface()
            .and_then(|surface| display.monitor_at_surface(&surface))
            .or_else(|| {
                display
                    .monitors()
                    .item(0)
                    .and_then(|obj| obj.downcast::<gdk::Monitor>().ok())
            })?;
        chrome::horizontal_margin(offset_x, window_width, monitor.geometry().width())
    });
    match margin {
        Some(m) => {
            window.set_anchor(Edge::Left, true);
            window.set_margin(Edge::Left, m);
        }
        None => {
            window.set_anchor(Edge::Left, false);
            window.set_margin(Edge::Left, 0);
        }
    }
}

/// Builds a layer-shell overlay window with the shared Terminal Noir setup:
/// centered overlay, exclusive keyboard focus, amber box dimensions.
fn layer_window(
    app: &Application,
    width: i32,
    top_margin: i32,
    offset_x: i64,
) -> ApplicationWindow {
    load_css();
    let window = ApplicationWindow::builder()
        .application(app)
        .default_width(width)
        .resizable(false)
        .decorated(false)
        .build();

    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    // Exclusive keyboard focus blocks focus-loss notifications on Umbriel.
    window.set_keyboard_mode(KeyboardMode::OnDemand);
    window.set_namespace(Some("noir-launcher"));
    window.set_anchor(Edge::Top, true);
    window.set_margin(Edge::Top, top_margin);
    apply_horizontal_offset(&window, offset_x, width);
    window
}

/// Shared handle to the window's mode-exit helper, filled once the window exists.
type ExitSlot = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

/// Shared handle that opens an inline script by title, filled once the window exists.
type OpenInlineSlot = Rc<RefCell<Option<Rc<dyn Fn(&str) -> bool>>>>;

/// Tints the pill and results panel translucent so the compositor can blur
/// the backdrop behind them; with blur off both stay solid surface.
fn sync_glass(search_bar: &GtkBox, results_panel: &GtkBox, blur: bool) {
    for surface in [search_bar, results_panel] {
        if blur {
            surface.add_css_class("glass");
        } else {
            surface.remove_css_class("glass");
        }
    }
}

/// Rings the search pill amber while the entry holds keyboard focus, with the
/// same `EventControllerFocus` pattern as the noir-lock password pill.
fn track_entry_focus(entry: &Entry, search_bar: &GtkBox) {
    let focus = EventControllerFocus::new();
    let search_bar = search_bar.downgrade();
    focus.connect_contains_focus_notify(move |focus| {
        if let Some(search_bar) = search_bar.upgrade() {
            if focus.contains_focus() {
                search_bar.add_css_class("focused");
            } else {
                search_bar.remove_css_class("focused");
            }
        }
    });
    entry.add_controller(focus);
}

/// Sets the search entry without running the `changed` refresh: the caller
/// performs the single explicit `refresh_list` for the same input event, so
/// one keystroke or filter commit never rebuilds the list twice.
fn set_entry_text(entry: &Entry, hold: &Rc<Cell<bool>>, text: &str) {
    hold.set(true);
    entry.set_text(text);
    hold.set(false);
}

/// A dotfiles script that answers inline: typing runs it and lists stdout rows.
#[derive(Clone)]
struct InlineScript {
    title: String,
    path: String,
}

/// Finds the indexed inline output script with this title, ignoring case.
fn find_inline_script(catalog: &[SearchItem], title: &str) -> Option<InlineScript> {
    catalog.iter().find_map(|item| match &item.kind {
        EntryKind::Script {
            path, output: true, ..
        } if item.title.eq_ignore_ascii_case(title) => Some(InlineScript {
            title: item.title.clone(),
            path: path.clone(),
        }),
        _ => None,
    })
}

/// Builds the single copy action row for an inline script's full output.
fn copy_result_item(lines: &[String]) -> Option<SearchItem> {
    if lines.is_empty() {
        return None;
    }
    let subtitle = if lines.len() == 1 {
        "1 line".to_string()
    } else {
        format!("{} lines", lines.len())
    };
    Some(SearchItem {
        title: "Copy result".to_string(),
        subtitle,
        keywords: Vec::new(),
        kind: EntryKind::Copy {
            text: lines.join("\n"),
        },
    })
}

/// Builds the full index of submenus, desktop apps, and annotated dotfiles scripts.
fn build_catalog() -> Vec<SearchItem> {
    let mut items = Vec::new();

    for (cat, desc) in [
        ("Apps", "Installed applications"),
        ("Scripts", "Scripts from ~/.dotfiles"),
        ("Install", "Install programs and packages"),
        ("System", "Maintenance, backup and cleanup"),
    ] {
        items.push(SearchItem {
            title: cat.to_string(),
            subtitle: desc.to_string(),
            keywords: vec![cat.to_lowercase(), "menu".to_string()],
            kind: EntryKind::Submenu {
                category: cat.to_string(),
            },
        });
    }

    for script in load_scripts() {
        items.push(SearchItem {
            title: script.title,
            subtitle: if script.description.is_empty() {
                script.path.clone()
            } else {
                script.description
            },
            keywords: script.keywords,
            kind: EntryKind::Script {
                path: script.path,
                category: script.category,
                terminal: script.terminal,
                output: script.output,
            },
        });
    }

    items.push(SearchItem {
        title: "Settings".to_string(),
        subtitle: "Open config.json in default editor".to_string(),
        keywords: vec![
            "settings".to_string(),
            "config".to_string(),
            "config.json".to_string(),
            "theme".to_string(),
            "preferences".to_string(),
        ],
        kind: EntryKind::Settings,
    });

    items.extend(load_desktop_apps().into_iter().map(SearchItem::from));
    items
}

impl From<DesktopApp> for SearchItem {
    fn from(mut app: DesktopApp) -> Self {
        let subtitle = if app.comment.is_empty() {
            app.generic_name.clone().unwrap_or_default()
        } else {
            app.comment
        };
        app.keywords.extend(app.generic_name);
        Self {
            title: app.name,
            subtitle,
            keywords: app.keywords,
            kind: EntryKind::App {
                exec: app.exec,
                terminal: app.terminal,
                icon: app.icon,
            },
        }
    }
}

/// Current toggle state from mapped state only. An in-flight exit spring
/// keeps the window mapped, so consulting `is_closing` here would flip a
/// close toggle into a reopen: the window stays mapped without a map event,
/// the compositor never returns keyboard focus, and Esc plus outside-click
/// dismiss stop working on the unfocused window.
fn toggle_target(is_visible: bool) -> Visibility {
    if is_visible {
        Visibility::Shown
    } else {
        Visibility::Hidden
    }
}

/// What a command-line invocation asks the resident window to do.
struct CommandRequest {
    background: bool,
    initial_query: Option<String>,
    inline_script_title: Option<String>,
}

/// Inspects forwarded command-line arguments in one place so `--background`
/// keeps its fast path and `--emoji` opens the picker instead of toggling.
fn inspect_command_line(arguments: &[OsString], environ: &[OsString]) -> CommandRequest {
    let flags: Vec<String> = arguments
        .iter()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let background = flags.iter().any(|flag| flag == "--background");
    let emoji = flags.iter().any(|flag| flag == "--emoji");
    let inline_script_title =
        flags
            .iter()
            .enumerate()
            .find_map(|(index, flag)| match flag.strip_prefix("--script=") {
                Some(value) => Some(value.to_string()),
                None if flag == "--script" => flags.get(index + 1).cloned(),
                None => None,
            });
    let query = environ
        .iter()
        .filter_map(|entry| {
            entry
                .to_string_lossy()
                .strip_prefix("NOIR_LAUNCHER_QUERY=")
                .map(str::to_owned)
        })
        .next()
        .or_else(|| env::var("NOIR_LAUNCHER_QUERY").ok());
    CommandRequest {
        background,
        initial_query: emoji.then(|| query.unwrap_or_else(|| ":".to_string())),
        inline_script_title,
    }
}

/// Runs the primary GTK application and forwards subsequent invocations to it.
pub fn run(start_time: Instant, initial_args: &[&str]) -> glib::ExitCode {
    config::get();
    let bench = env::var("NOIR_LAUNCHER_BENCH").as_deref() == Ok("1");
    let log = env::var("NOIR_LAUNCHER_LOG").as_deref() == Ok("1");
    let flags = if bench {
        gio::ApplicationFlags::HANDLES_COMMAND_LINE | gio::ApplicationFlags::NON_UNIQUE
    } else {
        gio::ApplicationFlags::HANDLES_COMMAND_LINE
    };
    let app = Application::builder()
        .application_id("dev.nandomoreira.noir-launcher")
        .flags(flags)
        .build();

    let entry_slot: Rc<RefCell<Option<Entry>>> = Rc::new(RefCell::new(None));
    let pending_query: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let exit_modes_slot: ExitSlot = Rc::new(RefCell::new(None));
    let pending_script: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let open_inline_slot: OpenInlineSlot = Rc::new(RefCell::new(None));

    // Only the primary instance emits `startup`; it stays alive while the window is hidden.
    app.connect_startup(|app| std::mem::forget(app.hold()));
    // A `--background` run builds the window hidden when none exists and otherwise does
    // nothing, so it never toggles a running instance. Any other run toggles the window,
    // except `--emoji`, which always shows the window with the picker query started.
    app.connect_command_line({
        let entry_slot = Rc::clone(&entry_slot);
        let pending_query = Rc::clone(&pending_query);
        let exit_modes_slot = Rc::clone(&exit_modes_slot);
        let pending_script = Rc::clone(&pending_script);
        let open_inline_slot = Rc::clone(&open_inline_slot);
        move |app, command_line| {
            let request = inspect_command_line(&command_line.arguments(), &command_line.environ());
            if !request.background {
                if request.inline_script_title.is_some() {
                    *pending_script.borrow_mut() = request.inline_script_title;
                    *pending_query.borrow_mut() = None;
                } else if request.initial_query.is_some() {
                    *pending_query.borrow_mut() = request.initial_query;
                    *pending_script.borrow_mut() = None;
                }
                app.activate();
            } else if app.windows().is_empty() {
                build_window(app, log, &entry_slot, &exit_modes_slot, &open_inline_slot);
            }
            0
        }
    });
    app.connect_activate(move |app| {
        let window = app.windows().into_iter().next().unwrap_or_else(|| {
            build_window(app, log, &entry_slot, &exit_modes_slot, &open_inline_slot).upcast()
        });
        if let Some(title) = pending_script.borrow_mut().take() {
            let cfg = config::get();
            if let Some(app_win) = window.downcast_ref::<ApplicationWindow>() {
                apply_horizontal_offset(
                    app_win,
                    cfg.window.offset_x,
                    chrome::window_width(cfg.window.width, true),
                );
            }
            window.present();
            let open_inline = open_inline_slot.borrow().clone();
            if let Some(open_inline) = open_inline {
                if !open_inline(&title) {
                    eprintln!("noir-launcher: inline script not found: {title}");
                }
            }
        } else if let Some(query) = pending_query.borrow_mut().take() {
            let cfg = config::get();
            if let Some(app_win) = window.downcast_ref::<ApplicationWindow>() {
                apply_horizontal_offset(
                    app_win,
                    cfg.window.offset_x,
                    chrome::window_width(cfg.window.width, true),
                );
            }
            window.present();
            let exit = exit_modes_slot.borrow().clone();
            if let Some(exit) = exit {
                exit();
            }
            if let Some(entry) = entry_slot.borrow().as_ref() {
                entry.set_text(&query);
                entry.grab_focus();
                entry.set_position(-1);
            }
        } else {
            match toggle_target(window.is_visible()).toggled() {
                Visibility::Shown => {
                    let cfg = config::get();
                    if let Some(app_win) = window.downcast_ref::<ApplicationWindow>() {
                        apply_horizontal_offset(
                            app_win,
                            cfg.window.offset_x,
                            chrome::window_width(cfg.window.width, true),
                        );
                    }
                    window.present();
                    anim::reopen();
                    if let Some(entry) = entry_slot.borrow().as_ref() {
                        entry.grab_focus();
                    }
                }
                Visibility::Hidden => anim::close(&window),
            }
        }

        if bench {
            eprintln!(
                "noir-launcher ready in {}ms",
                start_time.elapsed().as_millis()
            );
            let app = app.clone();
            glib::idle_add_local_once(move || app.quit());
        }
    });

    app.run_with_args(initial_args)
}

/// Runs a caller-supplied delete command with the selected dmenu text as `$1`.
fn run_dmenu_delete(cmd: &str, text: &str) -> bool {
    match std::process::Command::new("sh")
        .args(["-c", cmd, "noir-launcher", text])
        .status()
    {
        Ok(status) => status.success(),
        Err(error) => {
            eprintln!("noir-launcher: could not run delete command: {error}");
            false
        }
    }
}

/// Runs the standalone stdin picker as its own process: prints the picked
/// line and exits 0, or exits 1 on cancel. It never touches the resident
/// daemon, so callers can pipe stdin in and read the pick from stdout.
pub fn run_dmenu(
    _start_time: Instant,
    placeholder: Option<String>,
    prompt: Option<String>,
    on_delete: Option<String>,
) -> glib::ExitCode {
    use std::io::Read as _;
    config::get();
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        eprintln!("noir-launcher: could not read stdin");
        return glib::ExitCode::from(1);
    }
    let lines = Rc::new(RefCell::new(crate::dmenu::parse_lines(&input)));
    let exit_code = Rc::new(Cell::new(1));
    let autopick = env::var("NOIR_LAUNCHER_DMENU_AUTOPICK").as_deref() == Ok("1");

    let app = Application::builder()
        .application_id("dev.nandomoreira.noir-launcher.dmenu")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();

    {
        let lines = Rc::clone(&lines);
        let exit_code = Rc::clone(&exit_code);
        app.connect_activate(move |app| {
            let cfg = config::get();
            let pill_w = cfg.window.width as i32;
            let window = layer_window(
                app,
                chrome::window_width(cfg.window.width, false),
                cfg.window.top_margin as i32,
                cfg.window.offset_x,
            );
            let seen_active = Rc::new(Cell::new(false));

            let container = GtkBox::new(Orientation::Vertical, 12);
            container.add_css_class("launcher-box");

            let search_bar = GtkBox::new(Orientation::Horizontal, 12);
            search_bar.add_css_class("search-bar");
            search_bar.set_width_request(pill_w);
            let search_icon = glyph_image_sized(Glyph::Search, &cfg.theme.colors.muted, 20);
            search_icon.add_css_class("search-icon");
            let badge = Label::new(None);
            badge.add_css_class("submenu-badge");
            badge.set_valign(gtk4::Align::Center);
            if let Some(prompt) = prompt.as_deref() {
                badge.set_text(prompt);
                badge.set_visible(true);
            } else {
                badge.set_visible(false);
            }
            let entry = Entry::builder().hexpand(true).build();
            entry.add_css_class("search-input");
            if let Some(placeholder) = placeholder.as_deref() {
                entry.set_placeholder_text(Some(placeholder));
            }
            search_bar.append(&search_icon);
            search_bar.append(&badge);
            search_bar.append(&entry);
            container.append(&search_bar);

            let list_box = ListBox::new();
            list_box.set_selection_mode(SelectionMode::Single);
            list_box.add_css_class("results-list");
            let scrolled = ScrolledWindow::builder()
                .hscrollbar_policy(PolicyType::Never)
                .vscrollbar_policy(PolicyType::Automatic)
                .max_content_height(360)
                .propagate_natural_height(true)
                .child(&list_box)
                .build();
            scrolled.add_css_class("results-scroll");

            let results_panel = GtkBox::new(Orientation::Vertical, 0);
            results_panel.add_css_class("results-panel");
            results_panel.set_width_request(pill_w);
            results_panel.append(&scrolled);
            results_panel.set_visible(false);
            container.append(&results_panel);

            window.set_child(Some(&container));

            let current = Rc::new(RefCell::new(Vec::new()));
            let refresh = {
                let lines = Rc::clone(&lines);
                let current = Rc::clone(&current);
                let list_box = list_box.clone();
                let results_panel = results_panel.clone();
                let entry = entry.clone();
                Rc::new(move || {
                    let mut ranked = crate::dmenu::rank_lines(&entry.text(), &lines.borrow());
                    ranked.truncate(MAX_DMENU_ROWS);
                    populate_dmenu_list(&list_box, &ranked);
                    *current.borrow_mut() = ranked;
                    results_panel.set_visible(!current.borrow().is_empty());
                })
            };
            {
                let refresh = Rc::clone(&refresh);
                entry.connect_changed(move |_| {
                    refresh();
                });
            }
            refresh();

            let pick = {
                let current = Rc::clone(&current);
                let list_box = list_box.clone();
                let entry = entry.clone();
                let exit_code = Rc::clone(&exit_code);
                let app = app.clone();
                Rc::new(move || {
                    let index = list_box
                        .selected_row()
                        .map(|row| row.index() as usize)
                        .unwrap_or(0);
                    if let Some(entry) = current.borrow().get(index) {
                        println!("{}", entry.text);
                    } else {
                        let trimmed = entry.text().trim().to_string();
                        if trimmed.is_empty() {
                            return;
                        }
                        println!("{trimmed}");
                    }
                    exit_code.set(0);
                    app.quit();
                })
            };

            let delete_selected = {
                let lines = Rc::clone(&lines);
                let current = Rc::clone(&current);
                let list_box = list_box.clone();
                let refresh = Rc::clone(&refresh);
                let on_delete = on_delete.clone();
                Rc::new(move || {
                    let Some(cmd) = on_delete.as_deref() else {
                        return false;
                    };
                    let index = list_box
                        .selected_row()
                        .map(|row| row.index() as usize)
                        .unwrap_or(0);
                    let Some(target) = current.borrow().get(index).cloned() else {
                        return false;
                    };
                    if !run_dmenu_delete(cmd, &target.text) {
                        return false;
                    }
                    let mut all = lines.borrow_mut();
                    if let Some(pos) = all.iter().position(|item| item == &target) {
                        all.remove(pos);
                    }
                    drop(all);
                    refresh();
                    let next_index = index.min(current.borrow().len().saturating_sub(1)) as i32;
                    if let Some(next) = list_box.row_at_index(next_index) {
                        list_box.select_row(Some(&next));
                    }
                    true
                })
            };

            let key_controller = EventControllerKey::new();
            key_controller.set_propagation_phase(gtk4::PropagationPhase::Capture);
            {
                let list_box = list_box.clone();
                let entry = entry.clone();
                let pick = Rc::clone(&pick);
                let delete_selected = Rc::clone(&delete_selected);
                let app = app.clone();
                let has_delete = on_delete.is_some();
                key_controller.connect_key_pressed(move |_, key, _, mods| {
                    let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
                    match key {
                        gdk::Key::Escape => {
                            app.quit();
                            glib::Propagation::Stop
                        }
                        gdk::Key::Return | gdk::Key::KP_Enter => {
                            pick();
                            glib::Propagation::Stop
                        }
                        gdk::Key::Delete if has_delete => {
                            let at_end = entry.selection_bounds().is_none()
                                && entry.position() as usize >= entry.text().chars().count();
                            if (at_end || mods.contains(gdk::ModifierType::SHIFT_MASK))
                                && delete_selected()
                            {
                                glib::Propagation::Stop
                            } else {
                                glib::Propagation::Proceed
                            }
                        }
                        gdk::Key::Down | gdk::Key::Tab => {
                            move_selection(&list_box, 1);
                            glib::Propagation::Stop
                        }
                        gdk::Key::Up => {
                            move_selection(&list_box, -1);
                            glib::Propagation::Stop
                        }
                        gdk::Key::j | gdk::Key::n if ctrl => {
                            move_selection(&list_box, 1);
                            glib::Propagation::Stop
                        }
                        gdk::Key::k | gdk::Key::p if ctrl => {
                            move_selection(&list_box, -1);
                            glib::Propagation::Stop
                        }
                        _ => glib::Propagation::Proceed,
                    }
                });
            }
            window.add_controller(key_controller);

            {
                let app = app.clone();
                window.connect_close_request(move |_| {
                    app.quit();
                    glib::Propagation::Stop
                });
            }

            {
                let seen_active = Rc::clone(&seen_active);
                let app = app.clone();
                window.connect_is_active_notify(move |window| {
                    if window.is_active() {
                        seen_active.set(true);
                    } else if window.is_visible() && seen_active.get() {
                        app.quit();
                    }
                });
            }

            if autopick {
                let current = Rc::clone(&current);
                let pick = Rc::clone(&pick);
                let app = app.clone();
                glib::idle_add_local_once(move || {
                    if current.borrow().is_empty() {
                        app.quit();
                    } else {
                        pick();
                    }
                });
            }

            track_entry_focus(&entry, &search_bar);
            sync_glass(&search_bar, &results_panel, config::glass_enabled());
            {
                let entry = entry.clone();
                window.connect_show(move |_| {
                    entry.grab_focus();
                });
            }

            window.present();
            entry.grab_focus();
        });
    }

    app.run_with_args(&["noir-launcher"]);
    glib::ExitCode::from(exit_code.get())
}

/// Builds a centered 32x32 tile holding a Lucide glyph.
fn build_glyph_tile(glyph: Glyph, color: &str) -> CenterBox {
    let icon_slot = CenterBox::new();
    icon_slot.set_size_request(32, 32);
    icon_slot.set_valign(gtk4::Align::Center);
    let tile = GtkBox::new(Orientation::Horizontal, 0);
    tile.add_css_class("glyph-tile");
    tile.set_size_request(32, 32);
    tile.set_halign(gtk4::Align::Center);
    tile.set_valign(gtk4::Align::Center);
    let image = glyph_image(glyph, color);
    image.set_halign(gtk4::Align::Center);
    image.set_valign(gtk4::Align::Center);
    image.set_hexpand(true);
    tile.append(&image);
    icon_slot.set_center_widget(Some(&tile));
    icon_slot
}

/// Lists stdin entries, rendering a left glyph tile when an icon hint is present.
fn populate_dmenu_list(list_box: &ListBox, entries: &[DmenuEntry]) {
    while let Some(child) = list_box.first_child() {
        list_box.remove(&child);
    }

    for entry in entries {
        let title = Label::new(Some(&entry.text));
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title.add_css_class("row-title");

        let row = ListBoxRow::new();
        if let Some(glyph) = entry.icon.as_deref().and_then(glyph_by_name) {
            let row_box = GtkBox::new(Orientation::Horizontal, 12);
            row_box.append(&build_glyph_tile(
                glyph,
                config::get().theme.colors.muted.as_str(),
            ));
            row_box.append(&title);
            row.set_child(Some(&row_box));
        } else {
            row.set_child(Some(&title));
        }
        row.add_css_class("result-row");
        list_box.append(&row);
    }

    if let Some(first) = list_box.row_at_index(0) {
        list_box.select_row(Some(&first));
    }
}

fn build_window(
    app: &Application,
    log: bool,
    entry_slot: &Rc<RefCell<Option<Entry>>>,
    exit_modes_slot: &ExitSlot,
    open_inline_slot: &OpenInlineSlot,
) -> ApplicationWindow {
    let catalog = Rc::new(RefCell::new(build_catalog()));
    let state_home = env::var_os("XDG_STATE_HOME");
    let home = env::var_os("HOME");
    let usage_path = state_file(
        state_home.as_deref().map(Path::new),
        home.as_deref().map(Path::new),
    );
    let usage = Rc::new(RefCell::new(
        usage_path
            .as_deref()
            .and_then(|path| UsageStore::load(path).ok())
            .unwrap_or_default(),
    ));
    let active_submenu: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let filter_mode: Rc<Cell<FilterMode>> = Rc::new(Cell::new(FilterMode::All));
    let view_mode: Rc<Cell<ViewMode>> = Rc::new(Cell::new(ViewMode::List));
    let current_results: Rc<RefCell<Vec<SearchItem>>> = Rc::new(RefCell::new(Vec::new()));
    let row_meta: Rc<RefCell<Vec<RowMeta>>> = Rc::new(RefCell::new(Vec::new()));
    let inline_script: Rc<RefCell<Option<InlineScript>>> = Rc::new(RefCell::new(None));
    let inline_generation: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    let refresh_hold: Rc<Cell<bool>> = Rc::new(Cell::new(false));

    let cfg = config::get();
    let pill_w = cfg.window.width as i32;
    let window = layer_window(
        app,
        chrome::window_width(cfg.window.width, true),
        cfg.window.top_margin as i32,
        cfg.window.offset_x,
    );

    let container = GtkBox::new(Orientation::Vertical, 12);
    container.add_css_class("launcher-box");

    let search_row = GtkBox::new(Orientation::Horizontal, chrome::BUTTON_GAP as i32);
    search_row.add_css_class("search-row");

    let search_bar = GtkBox::new(Orientation::Horizontal, 12);
    search_bar.add_css_class("search-bar");
    search_bar.set_width_request(pill_w);

    let search_icon = glyph_image_sized(Glyph::Search, &cfg.theme.colors.muted, 20);
    search_icon.add_css_class("search-icon");
    search_icon.set_valign(gtk4::Align::Center);

    let submenu_badge = Label::new(None);
    submenu_badge.add_css_class("submenu-badge");
    submenu_badge.set_valign(gtk4::Align::Center);
    submenu_badge.set_visible(false);

    let entry = Entry::builder()
        .placeholder_text("Search applications or calculate…")
        .hexpand(true)
        .build();
    entry.add_css_class("search-input");
    *entry_slot.borrow_mut() = Some(entry.clone());
    track_entry_focus(&entry, &search_bar);

    search_bar.append(&search_icon);
    search_bar.append(&submenu_badge);
    search_bar.append(&entry);

    let buttons_box = GtkBox::new(Orientation::Horizontal, chrome::BUTTON_GAP as i32);
    buttons_box.set_valign(gtk4::Align::Center);

    let chrome_buttons: Vec<(ChromeButton, Button, Glyph)> = ChromeButton::ALL
        .into_iter()
        .map(|kind| {
            let glyph = match kind {
                ChromeButton::Apps => Glyph::LayoutGrid,
                ChromeButton::Actions => Glyph::Zap,
            };
            let button = Button::new();
            button.add_css_class("chrome-button");
            button.set_focusable(false);
            button.set_valign(gtk4::Align::Center);
            button.set_size_request(chrome::BUTTON_SIZE as i32, chrome::BUTTON_SIZE as i32);
            button.update_property(&[Property::Label(kind.label())]);
            button.set_child(Some(&glyph_image_sized(
                glyph,
                &cfg.theme.colors.foreground,
                18,
            )));
            buttons_box.append(&button);
            (kind, button, glyph)
        })
        .collect();

    search_bar.append(&buttons_box);
    search_row.append(&search_bar);

    container.append(&search_row);

    let results_panel = GtkBox::new(Orientation::Vertical, 0);
    results_panel.add_css_class("results-panel");
    results_panel.set_width_request(pill_w);
    results_panel.set_halign(gtk4::Align::Start);

    let grid_chip = Button::new();
    grid_chip.add_css_class("grid-chip");
    grid_chip.set_focusable(false);
    let grid_icon_box = CenterBox::new();
    grid_icon_box.set_size_request(28, 28);
    grid_icon_box.set_center_widget(Some(&glyph_image(
        Glyph::LayoutGrid,
        &cfg.theme.colors.muted,
    )));
    grid_chip.set_child(Some(&grid_icon_box));

    // Full output of an inline script, shown as one wrapped block above the copy row.
    let inline_output_label = Label::new(None);
    inline_output_label.add_css_class("inline-output");
    inline_output_label.set_xalign(0.0);
    inline_output_label.set_yalign(0.0);
    inline_output_label.set_wrap(true);
    inline_output_label.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
    let inline_output_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .max_content_height(280)
        .propagate_natural_height(true)
        .child(&inline_output_label)
        .build();
    inline_output_scroll.add_css_class("inline-output-scroll");
    let inline_output_section = GtkBox::new(Orientation::Vertical, 0);
    inline_output_section.add_css_class("inline-output-section");
    inline_output_section.append(&inline_output_scroll);
    inline_output_section.set_visible(false);
    results_panel.append(&inline_output_section);

    let list_box = ListBox::new();
    list_box.set_selection_mode(SelectionMode::Single);
    list_box.add_css_class("results-list");

    let scrolled = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .max_content_height(360)
        .propagate_natural_height(true)
        .child(&list_box)
        .build();
    scrolled.add_css_class("results-scroll");
    scrolled.set_visible(false);
    results_panel.append(&scrolled);

    let flow_box = FlowBox::builder()
        .selection_mode(SelectionMode::Single)
        .homogeneous(true)
        .min_children_per_line(3)
        .max_children_per_line(3)
        .row_spacing(8)
        .column_spacing(8)
        .activate_on_single_click(false)
        .build();
    flow_box.add_css_class("grid-list");

    let grid_scrolled = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .vscrollbar_policy(PolicyType::Automatic)
        .max_content_height(360)
        .propagate_natural_height(true)
        .child(&flow_box)
        .build();
    grid_scrolled.add_css_class("results-scroll");
    grid_scrolled.set_visible(false);
    results_panel.append(&grid_scrolled);

    let empty_state = GtkBox::new(Orientation::Horizontal, 8);
    empty_state.add_css_class("empty-state");
    empty_state.set_halign(gtk4::Align::Center);
    let empty_icon = glyph_image(Glyph::Search, &config::get().theme.colors.muted);
    empty_icon.set_valign(gtk4::Align::Center);
    let empty_title = Label::new(Some("No results"));
    empty_title.add_css_class("empty-title");
    empty_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    empty_title.set_max_width_chars(48);
    empty_state.append(&empty_icon);
    empty_state.append(&empty_title);
    empty_state.set_visible(false);
    results_panel.append(&empty_state);

    let footer_row = GtkBox::new(Orientation::Horizontal, 8);
    footer_row.add_css_class("panel-footer");
    let footer_label = Label::new(Some(chrome::footer_hints(true, false)));
    footer_label.add_css_class("launcher-footer");
    footer_label.set_xalign(0.0);
    footer_label.set_hexpand(true);
    footer_row.append(&footer_label);
    footer_row.append(&grid_chip);
    results_panel.append(&footer_row);
    container.append(&results_panel);

    anim::install(&window, &container);

    let sync_chips = {
        let chrome_buttons = chrome_buttons.clone();
        Rc::new(move |mode: FilterMode| {
            let active_button = chrome::button_for_mode(mode);
            let colors = &config::get().theme.colors;
            for (kind, button, glyph) in &chrome_buttons {
                let is_active = active_button == Some(*kind);
                if is_active {
                    button.add_css_class("active");
                } else {
                    button.remove_css_class("active");
                }
                button.update_state(&[State::Pressed(if is_active {
                    AccessibleTristate::True
                } else {
                    AccessibleTristate::False
                })]);
                let color = if is_active {
                    colors.background.as_str()
                } else {
                    colors.foreground.as_str()
                };
                button.set_child(Some(&glyph_image_sized(*glyph, color, 20)));
            }
        })
    };
    sync_chips(filter_mode.get());

    let sync_grid_button = {
        let grid_chip = grid_chip.clone();
        let grid_icon_box = grid_icon_box.clone();
        Rc::new(move |mode: ViewMode| {
            let colors = &config::get().theme.colors;
            match mode {
                ViewMode::List => {
                    grid_chip.remove_css_class("active");
                    grid_icon_box.set_center_widget(Some(&glyph_image(
                        Glyph::LayoutGrid,
                        colors.muted.as_str(),
                    )));
                }
                ViewMode::Grid => {
                    grid_chip.add_css_class("active");
                    grid_icon_box.set_center_widget(Some(&glyph_image(
                        Glyph::LayoutGrid,
                        colors.accent.as_str(),
                    )));
                }
            }
        })
    };
    sync_grid_button(view_mode.get());

    // Hides the inline output block and restores the normal list divider.
    let clear_inline_output: Rc<dyn Fn()> = {
        let label = inline_output_label.clone();
        let section = inline_output_section.clone();
        let scrolled = scrolled.clone();
        Rc::new(move || {
            label.set_text("");
            section.set_visible(false);
            scrolled.remove_css_class("no-divider");
        })
    };

    // Clears submenu and inline script mode together so Escape, empty
    // Backspace and hide share one exit path and cancel pending inline runs.
    let exit_modes = {
        let active_submenu = Rc::clone(&active_submenu);
        let inline_script = Rc::clone(&inline_script);
        let inline_generation = Rc::clone(&inline_generation);
        let submenu_badge = submenu_badge.clone();
        let clear_inline_output = Rc::clone(&clear_inline_output);
        Rc::new(move || {
            clear_inline_output();
            *active_submenu.borrow_mut() = None;
            *inline_script.borrow_mut() = None;
            inline_generation.set(inline_generation.get().wrapping_add(1));
            submenu_badge.set_visible(false);
        })
    };

    *exit_modes_slot.borrow_mut() = Some(exit_modes.clone());

    let show_panel_state = {
        let results_panel = results_panel.clone();
        let scrolled = scrolled.clone();
        let grid_scrolled = grid_scrolled.clone();
        let empty_state = empty_state.clone();
        let empty_title = empty_title.clone();
        let inline_output_section = inline_output_section.clone();
        let footer_label = footer_label.clone();
        let grid_chip = grid_chip.clone();
        Rc::new(
            move |panel_visible: bool,
                  list_visible: bool,
                  grid_visible: bool,
                  empty_query: Option<&str>,
                  inline_visible: bool,
                  has_results: bool,
                  is_grid: bool| {
                results_panel.set_visible(panel_visible);
                scrolled.set_visible(list_visible);
                grid_scrolled.set_visible(grid_visible);
                if let Some(q) = empty_query {
                    let trimmed = q.trim();
                    if trimmed.is_empty() {
                        empty_title.set_text("No results");
                    } else {
                        empty_title.set_text(&format!("No results for {trimmed}"));
                    }
                    empty_state.set_visible(true);
                } else {
                    empty_state.set_visible(false);
                }
                inline_output_section.set_visible(inline_visible);
                footer_label.set_text(chrome::footer_hints(has_results, is_grid));
                grid_chip.set_visible(has_results);
            },
        )
    };

    let refresh_list = {
        let catalog = Rc::clone(&catalog);
        let usage = Rc::clone(&usage);
        let active_submenu = Rc::clone(&active_submenu);
        let filter_mode = Rc::clone(&filter_mode);
        let view_mode = Rc::clone(&view_mode);
        let current_results = Rc::clone(&current_results);
        let row_meta = Rc::clone(&row_meta);
        let list_box = list_box.clone();
        let flow_box = flow_box.clone();
        let submenu_badge = submenu_badge.clone();
        let inline_script = Rc::clone(&inline_script);
        let inline_generation = Rc::clone(&inline_generation);
        let inline_output_label = inline_output_label.clone();
        let clear_inline_output = Rc::clone(&clear_inline_output);
        let show_panel_state = Rc::clone(&show_panel_state);

        Rc::new(move |query: &str, _force_show: bool| {
            if inline_script.borrow().is_none() {
                clear_inline_output();
            }
            if let Some(inline) = inline_script.borrow().clone() {
                submenu_badge.set_text(&inline.title);
                submenu_badge.set_visible(true);
                let generation = inline_generation.get().wrapping_add(1);
                inline_generation.set(generation);
                if query.trim().is_empty() {
                    clear_inline_output();
                    populate_list_grouped(&list_box, &[], &row_meta, false);
                    current_results.borrow_mut().clear();
                    show_panel_state(false, false, false, None, false, false, false);
                    return;
                }
                let path = inline.path.clone();
                let query = query.to_string();
                let generation_guard = Rc::clone(&inline_generation);
                let inline_script = Rc::clone(&inline_script);
                let list_box = list_box.clone();
                let current_results = Rc::clone(&current_results);
                let row_meta = Rc::clone(&row_meta);
                let inline_output_label = inline_output_label.clone();
                let clear_inline_output = Rc::clone(&clear_inline_output);
                let show_panel_state = Rc::clone(&show_panel_state);
                glib::timeout_add_local_once(Duration::from_millis(300), move || {
                    if generation_guard.get() != generation {
                        return;
                    }
                    let (tx, rx) = mpsc::channel();
                    let thread_query = query.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(run_inline_script(Path::new(&path), &thread_query));
                    });
                    // Poll only while this run is in flight; stale runs stop on their own.
                    glib::timeout_add_local(Duration::from_millis(50), move || {
                        if generation_guard.get() != generation || inline_script.borrow().is_none()
                        {
                            return glib::ControlFlow::Break;
                        }
                        match rx.try_recv() {
                            Ok(Ok(lines)) => {
                                if let Some(item) = copy_result_item(&lines) {
                                    inline_output_label.set_text(&lines.join("\n"));
                                    let items = vec![item];
                                    populate_list_grouped(&list_box, &items, &row_meta, false);
                                    *current_results.borrow_mut() = items;
                                    show_panel_state(true, true, false, None, true, true, false);
                                } else {
                                    clear_inline_output();
                                    populate_list_grouped(&list_box, &[], &row_meta, false);
                                    current_results.borrow_mut().clear();
                                    show_panel_state(
                                        true,
                                        false,
                                        false,
                                        Some(&query),
                                        false,
                                        false,
                                        false,
                                    );
                                }
                                glib::ControlFlow::Break
                            }
                            Ok(Err(error)) => {
                                eprintln!("{error}");
                                clear_inline_output();
                                populate_list_grouped(&list_box, &[], &row_meta, false);
                                current_results.borrow_mut().clear();
                                show_panel_state(
                                    true,
                                    false,
                                    false,
                                    Some(&query),
                                    false,
                                    false,
                                    false,
                                );
                                glib::ControlFlow::Break
                            }
                            Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                            Err(mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
                        }
                    });
                });
                return;
            }
            let submenu = active_submenu.borrow().clone();
            if let Some(ref cat) = submenu {
                submenu_badge.set_text(cat);
                submenu_badge.set_visible(true);
            } else {
                submenu_badge.set_visible(false);
            }

            let catalog = catalog.borrow();
            let usage = usage.borrow();
            let ranked = match submenu {
                Some(ref cat) => submenu_entries(
                    query,
                    cat,
                    &catalog,
                    config::get().window.max_results,
                    &usage,
                ),
                None => browse_entries(
                    filter_mode.get(),
                    query,
                    &catalog,
                    config::get().window.max_results,
                    &usage,
                ),
            };
            let has_results = !ranked.is_empty();
            let is_grid = view_mode.get() == ViewMode::Grid;
            let top_hit = chrome::top_hit_applies(
                filter_mode.get(),
                query,
                submenu.is_some(),
                inline_script.borrow().is_some(),
            );

            // Rows stay fully opaque on every rebuild: new results are usable
            // from the first result frame instead of fading in with a delay.
            if is_grid {
                populate_grid(&flow_box, &ranked);
            } else {
                populate_list_grouped(&list_box, &ranked, &row_meta, top_hit);
            }
            *current_results.borrow_mut() = ranked;
            show_panel_state(
                true,
                !is_grid && has_results,
                is_grid && has_results,
                if has_results { None } else { Some(query) },
                false,
                has_results,
                is_grid,
            );
        })
    };

    {
        let refresh_list = Rc::clone(&refresh_list);
        let refresh_hold = Rc::clone(&refresh_hold);
        entry.connect_changed(move |e| {
            if refresh_hold.get() {
                return;
            }
            refresh_list(&e.text(), false);
        });
    }

    {
        let filter_mode = Rc::clone(&filter_mode);
        let sync_chips = Rc::clone(&sync_chips);
        let refresh_list = Rc::clone(&refresh_list);
        let entry = entry.clone();
        let active_submenu = Rc::clone(&active_submenu);
        let exit_modes = Rc::clone(&exit_modes);
        let set_filter = move |target: FilterMode| {
            if active_submenu.borrow().is_some() {
                exit_modes();
            }
            let next = if target != FilterMode::All && filter_mode.get() == target {
                FilterMode::All
            } else {
                target
            };
            filter_mode.set(next);
            sync_chips(next);
            refresh_list(&entry.text(), false);
            entry.grab_focus();
        };
        for (kind, button, _) in &chrome_buttons {
            let mode = kind.filter_mode();
            let set_filter = set_filter.clone();
            button.connect_clicked(move |_| set_filter(mode));
        }
    }

    {
        let view_mode = Rc::clone(&view_mode);
        let sync_grid_button = Rc::clone(&sync_grid_button);
        let refresh_list = Rc::clone(&refresh_list);
        let entry = entry.clone();
        grid_chip.connect_clicked(move |_| {
            let next = view_mode.get().toggle();
            view_mode.set(next);
            sync_grid_button(next);
            refresh_list(&entry.text(), false);
            entry.grab_focus();
        });
    }

    {
        let row_meta = Rc::clone(&row_meta);
        list_box.connect_selected_rows_changed(move |list| {
            let selected_idx = list.selected_row().map(|r| r.index());
            let colors = &config::get().theme.colors;
            for (idx, meta) in row_meta.borrow().iter().enumerate() {
                let is_selected = selected_idx == Some(idx as i32);
                if let Some(ref hint) = meta.enter_hint {
                    hint.set_visible(is_selected);
                }
                if let (Some(ref slot), Some(glyph)) = (&meta.icon_slot, meta.glyph) {
                    let color = if is_selected {
                        colors.background.as_str()
                    } else {
                        colors.muted.as_str()
                    };
                    slot.set_center_widget(Some(&glyph_image(glyph, color)));
                }
            }
        });
    }

    // Opens an inline output script by title, as `--script <title>` asks.
    let open_inline: Rc<dyn Fn(&str) -> bool> = {
        let catalog = Rc::clone(&catalog);
        let active_submenu = Rc::clone(&active_submenu);
        let inline_script = Rc::clone(&inline_script);
        let inline_generation = Rc::clone(&inline_generation);
        let entry = entry.clone();
        let refresh_hold = Rc::clone(&refresh_hold);
        let refresh_list = Rc::clone(&refresh_list);
        Rc::new(move |title: &str| {
            let Some(found) = find_inline_script(&catalog.borrow(), title) else {
                return false;
            };
            *active_submenu.borrow_mut() = None;
            *inline_script.borrow_mut() = Some(found);
            inline_generation.set(inline_generation.get().wrapping_add(1));
            set_entry_text(&entry, &refresh_hold, "");
            refresh_list("", false);
            entry.grab_focus();
            true
        })
    };
    *open_inline_slot.borrow_mut() = Some(open_inline);

    // Development aid for screenshot checks: start with a query already typed.
    if let Ok(query) = env::var("NOIR_LAUNCHER_QUERY") {
        entry.set_text(&query);
    }

    let activate_selected = {
        let current_results = Rc::clone(&current_results);
        let row_meta = Rc::clone(&row_meta);
        let active_submenu = Rc::clone(&active_submenu);
        let view_mode = Rc::clone(&view_mode);
        let inline_script = Rc::clone(&inline_script);
        let inline_generation = Rc::clone(&inline_generation);
        let list_box = list_box.clone();
        let flow_box = flow_box.clone();
        let entry = entry.clone();
        let window = window.downgrade();
        let refresh_hold = Rc::clone(&refresh_hold);
        let refresh_list = Rc::clone(&refresh_list);

        Rc::new(move || {
            let item_idx = if view_mode.get() == ViewMode::Grid && inline_script.borrow().is_none()
            {
                flow_box
                    .selected_children()
                    .into_iter()
                    .next()
                    .map(|c| c.index() as usize)
            } else {
                list_box.selected_row().and_then(|r| {
                    row_meta
                        .borrow()
                        .get(r.index() as usize)
                        .and_then(|m| m.item_index)
                })
            };
            let item = item_idx.and_then(|idx| current_results.borrow().get(idx).cloned());
            let Some(item) = item else {
                return;
            };

            if let EntryKind::Submenu { category } = &item.kind {
                *active_submenu.borrow_mut() = Some(category.clone());
                set_entry_text(&entry, &refresh_hold, "");
                refresh_list("", true);
                entry.grab_focus();
                return;
            }

            if let EntryKind::Script { path, output, .. } = &item.kind {
                if *output {
                    *active_submenu.borrow_mut() = None;
                    *inline_script.borrow_mut() = Some(InlineScript {
                        title: item.title.clone(),
                        path: path.clone(),
                    });
                    inline_generation.set(inline_generation.get().wrapping_add(1));
                    set_entry_text(&entry, &refresh_hold, "");
                    refresh_list("", false);
                    entry.grab_focus();
                    return;
                }
            }

            if let Some(window) = window.upgrade() {
                let execution = execute_item(&item);
                if execution != Execution::KeepOpen {
                    anim::close(&window);
                }
                if execution == Execution::Launched {
                    if let (Some(path), Some(key)) = (&usage_path, usage_key(&item)) {
                        if let Err(error) = usage.borrow_mut().persist_launch(path, &key) {
                            eprintln!("noir-launcher: could not save usage: {error}");
                        }
                    }
                }
            }
        })
    };

    {
        let activate_selected = Rc::downgrade(&activate_selected);
        list_box.connect_row_activated(move |_, _| {
            if let Some(activate_selected) = activate_selected.upgrade() {
                activate_selected();
            }
        });
    }

    {
        let activate_selected = Rc::downgrade(&activate_selected);
        flow_box.connect_child_activated(move |_, _| {
            if let Some(activate_selected) = activate_selected.upgrade() {
                activate_selected();
            }
        });
    }

    let key_controller = EventControllerKey::new();
    key_controller.set_propagation_phase(gtk4::PropagationPhase::Capture);
    {
        let window = window.downgrade();
        let list_box = list_box.clone();
        let flow_box = flow_box.clone();
        let entry = entry.clone();
        let active_submenu = Rc::clone(&active_submenu);
        let filter_mode = Rc::clone(&filter_mode);
        let view_mode = Rc::clone(&view_mode);
        let sync_chips = Rc::clone(&sync_chips);
        let inline_script = Rc::clone(&inline_script);
        let exit_modes = Rc::clone(&exit_modes);
        let scrolled = scrolled.clone();
        let grid_scrolled = grid_scrolled.clone();
        let refresh_hold = Rc::clone(&refresh_hold);
        let refresh_list = Rc::clone(&refresh_list);
        let activate_selected = Rc::clone(&activate_selected);

        key_controller.connect_key_pressed(move |_, key, _, mods| {
            let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
            let is_grid = view_mode.get() == ViewMode::Grid && inline_script.borrow().is_none();
            match key {
                gdk::Key::Escape => {
                    if active_submenu.borrow().is_some() || inline_script.borrow().is_some() {
                        exit_modes();
                        set_entry_text(&entry, &refresh_hold, "");
                        refresh_list("", false);
                    } else if let Some(window) = window.upgrade() {
                        anim::close(&window);
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::BackSpace
                    if entry.text().is_empty()
                        && (active_submenu.borrow().is_some()
                            || inline_script.borrow().is_some()) =>
                {
                    exit_modes();
                    refresh_list("", false);
                    glib::Propagation::Stop
                }
                gdk::Key::Return | gdk::Key::KP_Enter => {
                    activate_selected();
                    glib::Propagation::Stop
                }
                gdk::Key::Tab => {
                    if inline_script.borrow().is_none() && active_submenu.borrow().is_none() {
                        let next = filter_mode.get().next();
                        filter_mode.set(next);
                        sync_chips(next);
                        refresh_list(&entry.text(), false);
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::Down => {
                    if is_grid {
                        move_grid_selection(&flow_box, &grid_scrolled, GRID_COLS);
                    } else if inline_script.borrow().is_some() {
                        if scrolled.is_visible() {
                            move_selection(&list_box, 1);
                        }
                    } else if !scrolled.is_visible() {
                        refresh_list(&entry.text(), true);
                    } else {
                        move_selection(&list_box, 1);
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::Up => {
                    if is_grid {
                        move_grid_selection(&flow_box, &grid_scrolled, -GRID_COLS);
                    } else {
                        move_selection(&list_box, -1);
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::Left if is_grid && entry.text().is_empty() => {
                    move_grid_selection(&flow_box, &grid_scrolled, -1);
                    glib::Propagation::Stop
                }
                gdk::Key::Right if is_grid && entry.text().is_empty() => {
                    move_grid_selection(&flow_box, &grid_scrolled, 1);
                    glib::Propagation::Stop
                }
                gdk::Key::j | gdk::Key::n if ctrl => {
                    if is_grid {
                        move_grid_selection(&flow_box, &grid_scrolled, 1);
                    } else if inline_script.borrow().is_some() {
                        if scrolled.is_visible() {
                            move_selection(&list_box, 1);
                        }
                    } else if !scrolled.is_visible() {
                        refresh_list(&entry.text(), true);
                    } else {
                        move_selection(&list_box, 1);
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::k | gdk::Key::p if ctrl => {
                    if is_grid {
                        move_grid_selection(&flow_box, &grid_scrolled, -1);
                    } else {
                        move_selection(&list_box, -1);
                    }
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
    }
    window.add_controller(key_controller);

    window.connect_is_active_notify(|window| {
        if window.is_visible() && !window.is_active() {
            anim::close(window);
        }
    });

    window.connect_close_request(|window| {
        anim::close(window);
        glib::Propagation::Stop
    });

    {
        let entry = entry.clone();
        window.connect_show(move |_| {
            entry.grab_focus();
            if log {
                eprintln!("shown");
            }
        });
    }

    watch_config(
        &window,
        &search_bar,
        &results_panel,
        &catalog,
        &refresh_list,
        &entry,
        &scrolled,
    );
    watch_shell_glass(&window, &search_bar, &results_panel);

    let reindex_pending = Rc::new(Cell::new(false));
    {
        let filter_mode = Rc::clone(&filter_mode);
        let sync_chips = Rc::clone(&sync_chips);
        let refresh_list = Rc::clone(&refresh_list);
        let entry = entry.clone();
        let refresh_hold = Rc::clone(&refresh_hold);
        let scrolled = scrolled.clone();
        let catalog = Rc::clone(&catalog);
        window.connect_hide(move |window| {
            exit_modes();
            filter_mode.set(FilterMode::All);
            sync_chips(FilterMode::All);
            set_entry_text(&entry, &refresh_hold, "");
            refresh_list("", false);
            if log {
                eprintln!("hidden");
            }

            if !reindex_pending.replace(true) {
                let reindex_pending = Rc::clone(&reindex_pending);
                let catalog = Rc::clone(&catalog);
                let refresh_list = Rc::clone(&refresh_list);
                let entry = entry.clone();
                let scrolled = scrolled.clone();
                let window = window.downgrade();
                glib::idle_add_local_once(move || {
                    reindex_pending.set(false);
                    let items = build_catalog();
                    if log {
                        eprintln!("reindexed {} entries", items.len());
                    }
                    *catalog.borrow_mut() = items;
                    if window.upgrade().is_some_and(|window| window.is_visible()) {
                        refresh_list(&entry.text(), scrolled.is_visible());
                    }
                });
            }
        });
    }

    refresh_list(&entry.text(), false);

    if env::var("NOIR_LAUNCHER_FRAME_TIMING").as_deref() == Ok("1") {
        log_first_presentation(&window);
    }

    window
}

fn log_first_presentation(window: &ApplicationWindow) {
    let mapped_at = Rc::new(Cell::new(0));
    {
        let mapped_at = Rc::clone(&mapped_at);
        window.connect_unmap(move |_| mapped_at.set(0));
    }
    window.connect_map(move |window| {
        let started = glib::monotonic_time();
        mapped_at.set(started);
        let mapped_at = Rc::clone(&mapped_at);
        let first_frame = Cell::new(None);

        window.add_tick_callback(move |_, clock| {
            if mapped_at.get() != started || glib::monotonic_time() - started > 5_000_000 {
                return glib::ControlFlow::Break;
            }
            let current = clock.frame_counter();
            let first = first_frame.get().unwrap_or(current);
            first_frame.set(Some(first));
            let present_time = (first.max(clock.history_start())..current)
                .filter_map(|frame| clock.timings(frame))
                .filter(gdk::FrameTimings::is_complete)
                .map(|timings| timings.presentation_time())
                .find(|&time| time >= started);

            if let Some(time) = present_time {
                eprintln!("first-presented {time}");
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    });
}

const GRID_COLS: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    List,
    Grid,
}

impl ViewMode {
    fn toggle(self) -> Self {
        match self {
            Self::List => Self::Grid,
            Self::Grid => Self::List,
        }
    }
}

fn populate_grid(flow_box: &FlowBox, items: &[SearchItem]) {
    while let Some(child) = flow_box.first_child() {
        flow_box.remove(&child);
    }
    let colors = &config::get().theme.colors;
    for item in items {
        let tile = GtkBox::new(Orientation::Vertical, 6);
        tile.set_halign(gtk4::Align::Fill);
        tile.set_valign(gtk4::Align::Center);

        let icon_slot = CenterBox::new();
        icon_slot.set_size_request(48, 48);
        icon_slot.set_halign(gtk4::Align::Center);
        if let EntryKind::App { icon, .. } = &item.kind {
            let image = app_icon(icon.as_deref(), &flow_box.display());
            image.add_css_class("app-icon");
            image.set_pixel_size(40);
            icon_slot.set_center_widget(Some(&image));
        } else if let EntryKind::Emoji { glyph } = &item.kind {
            let label = Label::new(Some(glyph.as_str()));
            label.add_css_class("emoji-glyph");
            label.set_halign(gtk4::Align::Center);
            icon_slot.set_center_widget(Some(&label));
        } else if let Some(glyph) = glyph_for(&item.kind) {
            let color = if matches!(item.kind, EntryKind::Calc { .. }) {
                colors.accent.as_str()
            } else {
                colors.muted.as_str()
            };
            let image = glyph_image_sized(glyph, color, 40);
            image.set_pixel_size(40);
            icon_slot.set_center_widget(Some(&image));
        }

        let (title_text, subtitle_text) = match &item.kind {
            EntryKind::Calc {
                expression, result, ..
            } => (result.as_str(), expression.as_str()),
            _ => (item.title.as_str(), item.subtitle.as_str()),
        };

        let title = Label::new(Some(title_text));
        title.set_halign(gtk4::Align::Center);
        title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title.add_css_class("row-title");
        tile.append(&icon_slot);
        tile.append(&title);

        if !subtitle_text.is_empty() {
            let sub = Label::new(Some(subtitle_text));
            sub.set_halign(gtk4::Align::Center);
            sub.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            sub.add_css_class("row-subtitle");
            tile.append(&sub);
        }

        let child = gtk4::FlowBoxChild::new();
        child.add_css_class("grid-item");
        child.set_child(Some(&tile));
        flow_box.insert(&child, -1);
    }

    if let Some(first) = flow_box.child_at_index(0) {
        flow_box.select_child(&first);
    }
}

fn move_grid_selection(flow_box: &FlowBox, grid_scrolled: &ScrolledWindow, delta: i32) {
    let current = flow_box
        .selected_children()
        .into_iter()
        .next()
        .map(|c| c.index())
        .unwrap_or(0);
    let next = (current + delta).max(0);
    if let Some(child) = flow_box.child_at_index(next) {
        flow_box.select_child(&child);
        if let Some(bounds) = child.compute_bounds(flow_box) {
            grid_scrolled.vadjustment().clamp_page(
                f64::from(bounds.y()),
                f64::from(bounds.y() + bounds.height()),
            );
        }
    }
}

struct RowMeta {
    item_index: Option<usize>,
    icon_slot: Option<CenterBox>,
    glyph: Option<Glyph>,
    enter_hint: Option<Label>,
}

fn populate_list_grouped(
    list_box: &ListBox,
    items: &[SearchItem],
    row_meta: &Rc<RefCell<Vec<RowMeta>>>,
    top_hit: bool,
) {
    while let Some(child) = list_box.first_child() {
        list_box.remove(&child);
    }
    let mut meta_list = Vec::new();
    let mut first_selectable: Option<ListBoxRow> = None;
    let colors = &config::get().theme.colors;
    let sections = chrome::panel_sections(items, top_hit);

    for section in sections {
        if let Some(section_name) = section.label {
            let header = Label::new(Some(section_name));
            header.set_xalign(0.0);
            header.add_css_class("section-header");
            let header_row = ListBoxRow::new();
            header_row.set_selectable(false);
            header_row.set_activatable(false);
            header_row.add_css_class("section-header-row");
            header_row.set_child(Some(&header));
            list_box.append(&header_row);
            meta_list.push(RowMeta {
                item_index: None,
                icon_slot: None,
                glyph: None,
                enter_hint: None,
            });
        }

        for idx in section.indices {
            let item = &items[idx];
            let row_box = GtkBox::new(Orientation::Horizontal, 8);
            let icon_slot = CenterBox::new();
            icon_slot.set_size_request(24, 24);
            icon_slot.set_valign(gtk4::Align::Center);

            let mut row_glyph = None;
            if let EntryKind::App { icon, .. } = &item.kind {
                let image = app_icon(icon.as_deref(), &list_box.display());
                image.add_css_class("app-icon");
                image.set_pixel_size(20);
                image.set_valign(gtk4::Align::Center);
                icon_slot.set_center_widget(Some(&image));
            } else if let EntryKind::Emoji { glyph } = &item.kind {
                let label = Label::new(Some(glyph.as_str()));
                label.add_css_class("emoji-glyph");
                label.set_halign(gtk4::Align::Center);
                label.set_valign(gtk4::Align::Center);
                icon_slot.set_center_widget(Some(&label));
            } else if let Some(glyph) = glyph_for(&item.kind) {
                row_glyph = Some(glyph);
                icon_slot.set_center_widget(Some(&glyph_image(glyph, &colors.muted)));
            }

            let (title_text, subtitle_text, trailing_text): (&str, &str, &str) = match &item.kind {
                EntryKind::Calc { expression, result } => {
                    (result.as_str(), "Calculator result", expression.as_str())
                }
                EntryKind::Copy { .. } | EntryKind::Settings => {
                    (item.title.as_str(), item.subtitle.as_str(), "Action")
                }
                EntryKind::Emoji { .. } => (item.title.as_str(), item.subtitle.as_str(), "Emoji"),
                EntryKind::App { .. } => {
                    (item.title.as_str(), item.subtitle.as_str(), "Application")
                }
                EntryKind::Script { category, .. } => {
                    let cat_label = ["Install", "System"]
                        .into_iter()
                        .find(|known| known.eq_ignore_ascii_case(category))
                        .unwrap_or("Script");
                    (item.title.as_str(), item.subtitle.as_str(), cat_label)
                }
                EntryKind::Submenu { .. } => (item.title.as_str(), item.subtitle.as_str(), "Menu"),
            };

            let title = Label::new(Some(title_text));
            title.set_xalign(0.0);
            title.set_hexpand(true);
            title.set_valign(gtk4::Align::Center);
            title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            title.add_css_class("row-title");

            let trailing = Label::new(Some(trailing_text));
            trailing.set_xalign(1.0);
            trailing.set_valign(gtk4::Align::Center);
            trailing.add_css_class("row-category");

            let enter_hint = Label::new(Some("enter"));
            enter_hint.set_xalign(1.0);
            enter_hint.set_valign(gtk4::Align::Center);
            enter_hint.add_css_class("enter-hint");
            enter_hint.set_visible(false);

            row_box.append(&icon_slot);
            row_box.append(&title);
            row_box.append(&trailing);
            row_box.append(&enter_hint);

            let row = ListBoxRow::new();
            row.set_child(Some(&row_box));
            row.add_css_class("result-row");
            if matches!(item.kind, EntryKind::Calc { .. }) {
                row.add_css_class("calc-row");
            }
            if !subtitle_text.is_empty() {
                row.set_tooltip_text(Some(subtitle_text));
            }
            if first_selectable.is_none() {
                first_selectable = Some(row.clone());
            }
            list_box.append(&row);
            meta_list.push(RowMeta {
                item_index: Some(idx),
                icon_slot: row_glyph.map(|_| icon_slot),
                glyph: row_glyph,
                enter_hint: Some(enter_hint),
            });
        }
    }

    *row_meta.borrow_mut() = meta_list;
    if let Some(first) = first_selectable {
        list_box.select_row(Some(&first));
    }
}

fn move_selection(list_box: &ListBox, delta: i32) {
    let step = delta.signum();
    if step == 0 {
        return;
    }
    let mut next = list_box.selected_row().map(|r| r.index()).unwrap_or(0) + delta;
    while next >= 0 {
        let Some(row) = list_box.row_at_index(next) else {
            break;
        };
        if row.is_selectable() {
            list_box.select_row(Some(&row));
            if let (Some(adjustment), Some(bounds)) =
                (list_box.adjustment(), row.compute_bounds(list_box))
            {
                adjustment.clamp_page(
                    f64::from(bounds.y()),
                    f64::from(bounds.y() + bounds.height()),
                );
            }
            break;
        }
        next += step;
    }
}

thread_local! {
    static CSS_PROVIDER: RefCell<Option<CssProvider>> = const { RefCell::new(None) };
}

/// Renders the themed CSS from the current config. The first call registers one provider
/// on the display; later calls (config reload) reload that same provider in place.
fn load_css() {
    let css = config::render_css(include_str!("style.css"), &config::get().theme);
    debug_assert!(!css.contains("{{"));
    CSS_PROVIDER.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(provider) = slot.as_ref() {
            provider.load_from_data(&css);
            return;
        }
        let provider = CssProvider::new();
        provider.load_from_data(&css);
        if let Some(display) = gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        *slot = Some(provider);
    });
}

/// Watches `config.json` and applies every save to the running window: theme, width, top
/// margin and the catalog (script directories). Editors save by renaming a temp file over
/// the target, so the monitor watches moves and a short debounce merges the event burst.
fn watch_config<F: Fn(&str, bool) + 'static>(
    window: &ApplicationWindow,
    search_bar: &GtkBox,
    results_panel: &GtkBox,
    catalog: &Rc<RefCell<Vec<SearchItem>>>,
    refresh_list: &Rc<F>,
    entry: &Entry,
    scrolled: &ScrolledWindow,
) {
    let Some(path) = config::resolved_config_path() else {
        return;
    };
    let monitor = match gio::File::for_path(&path)
        .monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
    {
        Ok(monitor) => monitor,
        Err(error) => {
            eprintln!(
                "noir-launcher: config: cannot watch {}: {error}",
                path.display()
            );
            return;
        }
    };
    let pending = Rc::new(Cell::new(false));
    let window = window.downgrade();
    let search_bar = search_bar.clone();
    let results_panel = results_panel.clone();
    let catalog = Rc::clone(catalog);
    let refresh_list = Rc::clone(refresh_list);
    let entry = entry.clone();
    let scrolled = scrolled.clone();
    monitor.connect_changed(move |_, _, _, event| {
        use gio::FileMonitorEvent::{ChangesDoneHint, Created, MovedIn, Renamed};
        if !matches!(event, ChangesDoneHint | Created | MovedIn | Renamed) || pending.replace(true)
        {
            return;
        }
        let pending = Rc::clone(&pending);
        let window = window.clone();
        let search_bar = search_bar.clone();
        let results_panel = results_panel.clone();
        let catalog = Rc::clone(&catalog);
        let refresh_list = Rc::clone(&refresh_list);
        let entry = entry.clone();
        let scrolled = scrolled.clone();
        glib::timeout_add_local_once(Duration::from_millis(150), move || {
            pending.set(false);
            let Some(window) = window.upgrade() else {
                return;
            };
            let config = config::reload();
            anim::hide_now_if_reduced(&window);
            load_css();
            sync_glass(&search_bar, &results_panel, config::glass_enabled());
            let pill_w = config.window.width as i32;
            search_bar.set_width_request(pill_w);
            results_panel.set_width_request(pill_w);
            let win_w = chrome::window_width(config.window.width, true);
            window.set_default_size(win_w, -1);
            window.set_margin(Edge::Top, config.window.top_margin as i32);
            apply_horizontal_offset(&window, config.window.offset_x, win_w);
            *catalog.borrow_mut() = build_catalog();
            if window.is_visible() {
                refresh_list(&entry.text(), scrolled.is_visible());
            }
        });
    });
    // The monitor lives as long as the process: one resident window per daemon.
    std::mem::forget(monitor);
}

/// Re-syncs the glass tint when noir-shell flips `bar.blur`: the launcher
/// mirrors the shell, so a shell-side toggle applies without reopening.
fn watch_shell_glass(window: &ApplicationWindow, search_bar: &GtkBox, results_panel: &GtkBox) {
    let Some(path) = config::shell_config_path(
        std::env::var_os("XDG_CONFIG_HOME")
            .as_deref()
            .map(Path::new),
        std::env::var_os("HOME").as_deref().map(Path::new),
    ) else {
        return;
    };
    let Ok(monitor) = gio::File::for_path(&path)
        .monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE)
    else {
        return;
    };
    let pending = Rc::new(Cell::new(false));
    let window = window.downgrade();
    let search_bar = search_bar.clone();
    let results_panel = results_panel.clone();
    monitor.connect_changed(move |_, _, _, event| {
        use gio::FileMonitorEvent::{ChangesDoneHint, Created, MovedIn, Renamed};
        if !matches!(event, ChangesDoneHint | Created | MovedIn | Renamed) || pending.replace(true)
        {
            return;
        }
        let pending = Rc::clone(&pending);
        let window = window.clone();
        let search_bar = search_bar.clone();
        let results_panel = results_panel.clone();
        glib::timeout_add_local_once(Duration::from_millis(150), move || {
            pending.set(false);
            if window.upgrade().is_none() {
                return;
            }
            sync_glass(&search_bar, &results_panel, config::glass_enabled());
        });
    });
    // The monitor lives as long as the process: one resident window per daemon.
    std::mem::forget(monitor);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::parse_desktop_entry;
    use crate::search::rank_items;

    fn command_line(program: &str, flags: &[&str], environ: &[&str]) -> CommandRequest {
        let mut arguments = vec![OsString::from(program)];
        arguments.extend(flags.iter().map(OsString::from));
        let environ = environ.iter().map(OsString::from).collect::<Vec<_>>();
        inspect_command_line(&arguments, &environ)
    }

    #[test]
    fn mapped_window_toggles_to_hidden_even_mid_close() {
        // A double click starts a close that keeps the window mapped: the
        // second toggle must still target hide, never reopen into a window
        // that cannot regain compositor keyboard focus.
        assert_eq!(toggle_target(true).toggled(), Visibility::Hidden);
    }

    #[test]
    fn unmapped_window_toggles_to_shown() {
        assert_eq!(toggle_target(false).toggled(), Visibility::Shown);
    }

    #[test]
    fn plain_toggle_carries_no_initial_query() {
        let request = command_line("noir-launcher", &[], &[]);
        assert!(!request.background);
        assert_eq!(request.initial_query, None);
    }

    #[test]
    fn emoji_request_defaults_to_the_colon_query() {
        let request = command_line("noir-launcher", &["--emoji"], &[]);
        assert!(!request.background);
        assert_eq!(request.initial_query.as_deref(), Some(":"));
    }

    #[test]
    fn launcher_query_from_the_environment_wins_over_the_colon_default() {
        let request = command_line(
            "noir-launcher",
            &["--emoji"],
            &["NOIR_LAUNCHER_QUERY=:smile", "OTHER=1"],
        );
        assert_eq!(request.initial_query.as_deref(), Some(":smile"));
    }

    #[test]
    fn background_request_never_toggles_the_window() {
        let request = command_line("noir-launcher", &["--background"], &[]);
        assert!(request.background);
    }

    #[test]
    fn script_request_carries_the_inline_script_title() {
        for flags in [&["--script", "Translate"][..], &["--script=Translate"][..]] {
            let request = command_line("noir-launcher", flags, &[]);
            assert!(!request.background);
            assert_eq!(request.inline_script_title.as_deref(), Some("Translate"));
        }
        let plain = command_line("noir-launcher", &[], &[]);
        assert_eq!(plain.inline_script_title, None);
    }

    #[test]
    fn find_inline_script_matches_output_scripts_case_insensitively() {
        let script = |title: &str, output: bool| SearchItem {
            title: title.into(),
            subtitle: String::new(),
            keywords: Vec::new(),
            kind: EntryKind::Script {
                path: format!("/x/{title}"),
                category: "Scripts".into(),
                terminal: false,
                output,
            },
        };
        let items = [script("Plain", false), script("Translate", true)];
        let found = find_inline_script(&items, "translate").expect("output script is found");
        assert_eq!(found.title, "Translate");
        assert_eq!(found.path, "/x/Translate");
        assert!(find_inline_script(&items, "plain").is_none());
        assert!(find_inline_script(&items, "missing").is_none());
    }

    #[test]
    fn empty_output_has_no_copy_row() {
        assert_eq!(copy_result_item(&[]), None);
    }

    #[test]
    fn single_line_output_copies_that_line() {
        let item = copy_result_item(&["hello".to_string()]).unwrap();
        assert_eq!(item.title, "Copy result");
        assert_eq!(item.subtitle, "1 line");
        assert_eq!(
            item.kind,
            EntryKind::Copy {
                text: "hello".to_string()
            }
        );
    }

    #[test]
    fn multi_line_output_copies_the_whole_block() {
        let lines = ["one", "two", "three"].map(String::from);
        let item = copy_result_item(&lines).unwrap();
        assert_eq!(item.title, "Copy result");
        assert_eq!(item.subtitle, "3 lines");
        assert_eq!(
            item.kind,
            EntryKind::Copy {
                text: "one\ntwo\nthree".to_string()
            }
        );
    }

    #[test]
    fn desktop_app_metadata_is_searchable() {
        let app = parse_desktop_entry(
            "[Desktop Entry]\nType=Application\nName=Example\nGenericName=Web Browser\nComment=Open pages\nExec=example\nKeywords=internet;www;\n",
        ).unwrap();
        let item = SearchItem::from(app);

        for query in ["INTERNET", "browser", "exam"] {
            assert_eq!(
                rank_items(
                    query,
                    std::slice::from_ref(&item),
                    1,
                    &UsageStore::default()
                )
                .as_slice(),
                std::slice::from_ref(&item)
            );
        }
    }
}
