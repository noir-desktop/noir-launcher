use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use gtk4::{gdk, gdk_pixbuf::Pixbuf, gio, glib, IconTheme, Image};

use crate::search::EntryKind;

const APP_ICON_SIZE: i32 = 28;
const GLYPH_SIZE: i32 = 18;
const FALLBACK_ICON: &str = "application-x-executable";

#[derive(Debug, PartialEq, Eq)]
enum IconSource<'a> {
    Theme(&'a str),
    File(&'a Path),
}

fn classify_icon(value: &str) -> IconSource<'_> {
    let path = Path::new(value);
    if path.is_absolute() {
        IconSource::File(path)
    } else {
        IconSource::Theme(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Glyph {
    Package,
    Globe,
    Settings,
    Terminal,
    Calculator,
    Folder,
    Clipboard,
    Image,
    Link,
    FileText,
    Search,
    LayoutGrid,
    Zap,
}

impl Glyph {
    fn file_name(self) -> &'static str {
        match self {
            Self::Package => "package",
            Self::Globe => "globe",
            Self::Settings => "settings",
            Self::Terminal => "terminal",
            Self::Calculator => "calculator",
            Self::Folder => "folder",
            Self::Clipboard => "clipboard",
            Self::Image => "image",
            Self::Link => "link",
            Self::FileText => "file-text",
            Self::Search => "search",
            Self::LayoutGrid => "layout-grid",
            Self::Zap => "zap",
        }
    }

    fn svg(self) -> &'static str {
        noir_ui::icons::svg(self.file_name()).expect("noir-ui icon set has this glyph")
    }
}

/// Resolves an icon hint name (used by `--dmenu`) to an embedded Lucide glyph.
pub fn glyph_by_name(name: &str) -> Option<Glyph> {
    match name.trim().to_ascii_lowercase().as_str() {
        "clipboard" | "copy" => Some(Glyph::Clipboard),
        "image" => Some(Glyph::Image),
        "link" | "url" => Some(Glyph::Link),
        "file-text" | "note" | "text" => Some(Glyph::FileText),
        "terminal" => Some(Glyph::Terminal),
        "folder" => Some(Glyph::Folder),
        "globe" => Some(Glyph::Globe),
        "package" => Some(Glyph::Package),
        "settings" => Some(Glyph::Settings),
        "calculator" => Some(Glyph::Calculator),
        "search" => Some(Glyph::Search),
        "layout-grid" | "grid" => Some(Glyph::LayoutGrid),
        _ => None,
    }
}

/// Chooses the Lucide glyph for a row. Apps show their own icon and emojis
/// render their own glyph, so neither has a Lucide tile.
pub fn glyph_for(kind: &EntryKind) -> Option<Glyph> {
    match kind {
        EntryKind::App { .. } | EntryKind::Emoji { .. } => None,
        EntryKind::Calc { .. } => Some(Glyph::Calculator),
        EntryKind::Copy { .. } => Some(Glyph::Terminal),
        EntryKind::Submenu { .. } => Some(Glyph::Folder),
        EntryKind::Settings => Some(Glyph::Settings),
        EntryKind::Script { category, .. } => Some(if category.eq_ignore_ascii_case("Install") {
            Glyph::Package
        } else if category.eq_ignore_ascii_case("Webapps") {
            Glyph::Globe
        } else if category.eq_ignore_ascii_case("System") {
            Glyph::Settings
        } else {
            Glyph::Terminal
        }),
    }
}

/// Renders an embedded glyph at 18 px with the given stroke color, caching
/// the resulting texture per `(glyph, color)` so repeated rows reuse it.
pub fn glyph_image(glyph: Glyph, color: &str) -> Image {
    glyph_image_sized(glyph, color, GLYPH_SIZE)
}

/// Renders an embedded glyph at `size` px with the given stroke color, caching
/// the resulting texture per `(glyph, color, size)`.
pub fn glyph_image_sized(glyph: Glyph, color: &str, size: i32) -> Image {
    thread_local! {
        static CACHE: RefCell<HashMap<(Glyph, String, i32), gdk::Texture>> =
            RefCell::new(HashMap::new());
    }
    let cached = CACHE.with(|cache| {
        cache
            .borrow()
            .get(&(glyph, color.to_string(), size))
            .cloned()
    });
    if let Some(texture) = cached {
        return Image::from_paintable(Some(&texture));
    }
    let svg = glyph.svg().replace("currentColor", color);
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(svg.into_bytes()));
    match Pixbuf::from_stream_at_scale(&stream, size, size, true, gio::Cancellable::NONE) {
        Ok(pixbuf) => {
            let texture = gdk::Texture::for_pixbuf(&pixbuf);
            CACHE.with(|cache| {
                cache
                    .borrow_mut()
                    .insert((glyph, color.to_string(), size), texture.clone());
            });
            Image::from_paintable(Some(&texture))
        }
        Err(_) => Image::new(),
    }
}

pub fn app_icon(value: Option<&str>, display: &gdk::Display) -> Image {
    if let Some(value) = value {
        match classify_icon(value) {
            IconSource::Theme(name) if IconTheme::for_display(display).has_icon(name) => {
                return themed_icon(name);
            }
            IconSource::File(path) if path.is_file() => {
                if let Ok(pixbuf) =
                    Pixbuf::from_file_at_scale(path, APP_ICON_SIZE, APP_ICON_SIZE, true)
                {
                    return Image::from_paintable(Some(&gdk::Texture::for_pixbuf(&pixbuf)));
                }
            }
            _ => {}
        }
    }
    themed_icon(FALLBACK_ICON)
}

fn themed_icon(name: &str) -> Image {
    let image = Image::from_icon_name(name);
    image.set_pixel_size(APP_ICON_SIZE);
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_theme_names_and_absolute_icon_paths() {
        assert_eq!(classify_icon("firefox"), IconSource::Theme("firefox"));
        let path = "/usr/share/pixmaps/x.png";
        assert_eq!(classify_icon(path), IconSource::File(Path::new(path)));
    }

    #[test]
    fn inline_result_rows_use_the_terminal_tile() {
        assert_eq!(
            glyph_for(&EntryKind::Copy {
                text: "translated".to_string()
            }),
            Some(Glyph::Terminal)
        );
    }

    #[test]
    fn emojis_render_their_own_glyph_without_a_tile() {
        assert_eq!(
            glyph_for(&EntryKind::Emoji {
                glyph: "\u{1F525}".to_string()
            }),
            None
        );
    }

    #[test]
    fn treats_relative_paths_as_theme_names() {
        assert_eq!(
            classify_icon("relative/icon.png"),
            IconSource::Theme("relative/icon.png")
        );
    }

    fn script(category: &str) -> EntryKind {
        EntryKind::Script {
            path: "/x".to_string(),
            category: category.to_string(),
            terminal: false,
            output: false,
        }
    }

    #[test]
    fn every_glyph_renders_svg_from_the_crate() {
        for glyph in [
            Glyph::Package,
            Glyph::Globe,
            Glyph::Settings,
            Glyph::Terminal,
            Glyph::Calculator,
            Glyph::Folder,
            Glyph::Clipboard,
            Glyph::Image,
            Glyph::Link,
            Glyph::FileText,
            Glyph::Search,
            Glyph::LayoutGrid,
            Glyph::Zap,
        ] {
            assert!(
                glyph.svg().starts_with("<svg"),
                "{glyph:?} has no embedded svg"
            );
        }
    }

    #[test]
    fn resolves_dmenu_glyph_names() {
        assert_eq!(glyph_by_name("clipboard"), Some(Glyph::Clipboard));
        assert_eq!(glyph_by_name("image"), Some(Glyph::Image));
        assert_eq!(glyph_by_name("link"), Some(Glyph::Link));
        assert_eq!(glyph_by_name("file-text"), Some(Glyph::FileText));
        assert_eq!(glyph_by_name("unknown"), None);
    }

    #[test]
    fn maps_every_kind_and_category_to_a_glyph() {
        assert_eq!(glyph_for(&script("Install")), Some(Glyph::Package));
        assert_eq!(glyph_for(&script("Webapps")), Some(Glyph::Globe));
        assert_eq!(glyph_for(&script("System")), Some(Glyph::Settings));
        assert_eq!(glyph_for(&script("Scripts")), Some(Glyph::Terminal));
        assert_eq!(glyph_for(&script("Anything else")), Some(Glyph::Terminal));
        assert_eq!(glyph_for(&script("install")), Some(Glyph::Package));
        assert_eq!(
            glyph_for(&EntryKind::Calc {
                expression: "1+1".to_string(),
                result: "2".to_string(),
            }),
            Some(Glyph::Calculator)
        );
        assert_eq!(
            glyph_for(&EntryKind::Submenu {
                category: "Apps".to_string(),
            }),
            Some(Glyph::Folder)
        );
        assert_eq!(
            glyph_for(&EntryKind::App {
                exec: "x".to_string(),
                terminal: false,
                icon: None,
            }),
            None
        );
        assert_eq!(glyph_for(&EntryKind::Settings), Some(Glyph::Settings));
    }
}
