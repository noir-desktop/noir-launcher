//! Settings loaded from `~/.config/noir-launcher/config.json`.

use crate::motion::MotionConfig;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

const MIN_WIDTH: i64 = 320;
const MAX_WIDTH: i64 = 1600;
const MIN_TOP_MARGIN: i64 = 0;
const MAX_TOP_MARGIN: i64 = 2000;
const MIN_OFFSET_X: i64 = -1000;
const MAX_OFFSET_X: i64 = 1000;
const MIN_MAX_RESULTS: i64 = 1;
const MAX_MAX_RESULTS: i64 = 20;
const MIN_RADIUS: i64 = 0;
const MAX_RADIUS: i64 = 24;
const MAX_FONT_LEN: usize = 64;
const MAX_MOTION_SPEED: f64 = 3.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowConfig {
    pub width: i64,
    pub top_margin: i64,
    pub offset_x: i64,
    pub max_results: usize,
    pub blur: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Colors {
    pub background: String,
    pub accent: String,
    pub surface: String,
    pub selected: String,
    pub border: String,
    pub foreground: String,
    pub muted: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fonts {
    pub sans: String,
    pub mono: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub colors: Colors,
    pub fonts: Fonts,
    pub radius: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub window: WindowConfig,
    pub terminal: String,
    pub script_dirs: Option<Vec<PathBuf>>,
    pub theme: Theme,
    pub motion: MotionConfig,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 640,
            top_margin: 280,
            offset_x: 0,
            max_results: 8,
            blur: true,
        }
    }
}

impl Default for Colors {
    fn default() -> Self {
        use noir_ui::tokens::dark;
        Self {
            background: dark::SURFACE_BASE.to_string(),
            accent: dark::ACCENT_PRIMARY.to_string(),
            surface: dark::SURFACE_RAISED.to_string(),
            selected: dark::SURFACE_ELEVATED.to_string(),
            border: dark::SURFACE_BORDER.to_string(),
            foreground: dark::TEXT_PRIMARY.to_string(),
            muted: dark::TEXT_MUTED.to_string(),
        }
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            sans: "Inter".to_string(),
            mono: "JetBrains Mono".to_string(),
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            colors: Colors::default(),
            fonts: Fonts::default(),
            radius: 8,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            window: WindowConfig::default(),
            terminal: "ghostty".to_string(),
            script_dirs: None,
            theme: Theme::default(),
            motion: MotionConfig::default(),
        }
    }
}

/// Resolves the config file path, ignoring a non-absolute `XDG_CONFIG_HOME`.
pub fn config_path(xdg_config_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(xdg) = xdg_config_home.filter(|path| path.is_absolute()) {
        return Some(xdg.join("noir-launcher/config.json"));
    }
    home.filter(|path| path.is_absolute())
        .map(|home| home.join(".config/noir-launcher/config.json"))
}

/// Locates the noir-shell config, whose `bar.blur` switch the launcher mirrors.
pub fn shell_config_path(xdg_config_home: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    if let Some(xdg) = xdg_config_home.filter(|path| path.is_absolute()) {
        return Some(xdg.join("noir-shell/config.json"));
    }
    home.filter(|path| path.is_absolute())
        .map(|home| home.join(".config/noir-shell/config.json"))
}

/// Reads the shell's `bar.blur` switch. Anything unreadable or invalid reads
/// as no opinion: the shell config is not ours to warn about.
fn shell_blur_at(xdg_config_home: Option<&Path>, home: Option<&Path>) -> Option<bool> {
    let path = shell_config_path(xdg_config_home, home)?;
    let content = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str::<serde_json::Value>(&content)
        .ok()?
        .get("bar")?
        .get("blur")?
        .as_bool()
}

/// Current shell `bar.blur` from the process environment.
pub fn shell_blur() -> Option<bool> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME");
    let home = std::env::var_os("HOME");
    shell_blur_at(
        xdg.as_deref().map(Path::new),
        home.as_deref().map(Path::new),
    )
}

/// Whether the pill and panel go translucent. Glass follows noir-shell:
/// a readable shell config decides, otherwise `window.blur` decides.
fn glass_for(window_blur: bool, shell: Option<bool>) -> bool {
    shell.unwrap_or(window_blur)
}

/// Translucency for this run: shell first, `window.blur` as the fallback.
pub fn glass_enabled() -> bool {
    glass_for(get().window.blur, shell_blur())
}

fn is_valid_terminal(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-'))
}

fn is_valid_color(value: &str) -> bool {
    let digits = value.strip_prefix('#').unwrap_or("");
    (digits.len() == 6 || digits.len() == 8) && digits.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_valid_font(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_FONT_LEN
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'))
}

fn read_integer(value: &serde_json::Value) -> Option<i64> {
    value.as_i64()
}

fn parse_window(value: &serde_json::Value, config: &mut Config, warnings: &mut Vec<String>) {
    let Some(window) = value.get("window") else {
        return;
    };
    let Some(object) = window.as_object() else {
        warnings.push("window: invalid object, using defaults".to_string());
        return;
    };
    if let Some(raw) = object.get("width") {
        match read_integer(raw) {
            Some(width) if (MIN_WIDTH..=MAX_WIDTH).contains(&width) => {
                config.window.width = width;
            }
            _ => warnings.push("window.width: invalid value, using default".to_string()),
        }
    }
    if let Some(raw) = object.get("top_margin") {
        match read_integer(raw) {
            Some(margin) if (MIN_TOP_MARGIN..=MAX_TOP_MARGIN).contains(&margin) => {
                config.window.top_margin = margin;
            }
            _ => warnings.push("window.top_margin: invalid value, using default".to_string()),
        }
    }
    if let Some(raw) = object.get("offset_x") {
        match read_integer(raw) {
            Some(offset) if (MIN_OFFSET_X..=MAX_OFFSET_X).contains(&offset) => {
                config.window.offset_x = offset;
            }
            _ => warnings.push("window.offset_x: invalid value, using default".to_string()),
        }
    }
    if let Some(raw) = object.get("blur") {
        match raw.as_bool() {
            Some(blur) => config.window.blur = blur,
            None => warnings.push("window.blur: invalid value, using default".to_string()),
        }
    }
    if let Some(raw) = object.get("max_results") {
        match read_integer(raw) {
            Some(limit) if (MIN_MAX_RESULTS..=MAX_MAX_RESULTS).contains(&limit) => {
                config.window.max_results = limit as usize;
            }
            _ => warnings.push("window.max_results: invalid value, using default".to_string()),
        }
    }
}

fn parse_terminal(value: &serde_json::Value, config: &mut Config, warnings: &mut Vec<String>) {
    let Some(raw) = value.get("terminal") else {
        return;
    };
    match raw.as_str() {
        Some(terminal) if is_valid_terminal(terminal) => {
            config.terminal = terminal.to_string();
        }
        _ => warnings.push("terminal: invalid value, using default".to_string()),
    }
}

fn parse_script_dirs(
    value: &serde_json::Value,
    home: Option<&Path>,
    config: &mut Config,
    warnings: &mut Vec<String>,
) {
    let Some(raw) = value.get("script_dirs") else {
        return;
    };
    let Some(entries) = raw.as_array() else {
        warnings.push("script_dirs: invalid value, using default".to_string());
        return;
    };
    if entries.is_empty() {
        warnings.push("script_dirs: empty array, using default".to_string());
        return;
    }
    let mut dirs = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        let Some(text) = entry.as_str() else {
            warnings.push(format!(
                "script_dirs[{index}]: invalid value, using default"
            ));
            return;
        };
        if let Some(rest) = text.strip_prefix("~/") {
            let Some(home) = home else {
                warnings.push(format!(
                    "script_dirs[{index}]: invalid value, using default"
                ));
                return;
            };
            if rest.is_empty() {
                warnings.push(format!(
                    "script_dirs[{index}]: invalid value, using default"
                ));
                return;
            }
            dirs.push(home.join(rest));
        } else if text.starts_with('/') && text.len() > 1 {
            dirs.push(PathBuf::from(text));
        } else {
            warnings.push(format!(
                "script_dirs[{index}]: invalid value, using default"
            ));
            return;
        }
    }
    config.script_dirs = Some(dirs);
}

fn parse_color_field(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    slot: &mut String,
    warnings: &mut Vec<String>,
) {
    let Some(raw) = object.get(key) else {
        return;
    };
    match raw.as_str() {
        Some(color) if is_valid_color(color) => {
            *slot = color.to_string();
        }
        _ => warnings.push(format!("theme.colors.{key}: invalid value, using default")),
    }
}

fn parse_font_field(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    slot: &mut String,
    warnings: &mut Vec<String>,
) {
    let Some(raw) = object.get(key) else {
        return;
    };
    match raw.as_str() {
        Some(font) if is_valid_font(font) => {
            *slot = font.to_string();
        }
        _ => warnings.push(format!("theme.fonts.{key}: invalid value, using default")),
    }
}

fn parse_theme(value: &serde_json::Value, config: &mut Config, warnings: &mut Vec<String>) {
    let Some(theme) = value.get("theme") else {
        return;
    };
    let Some(object) = theme.as_object() else {
        warnings.push("theme: invalid object, using defaults".to_string());
        return;
    };
    if let Some(colors) = object.get("colors") {
        if let Some(map) = colors.as_object() {
            let current = &mut config.theme.colors;
            parse_color_field(map, "background", &mut current.background, warnings);
            parse_color_field(map, "accent", &mut current.accent, warnings);
            parse_color_field(map, "surface", &mut current.surface, warnings);
            parse_color_field(map, "selected", &mut current.selected, warnings);
            parse_color_field(map, "border", &mut current.border, warnings);
            parse_color_field(map, "foreground", &mut current.foreground, warnings);
            parse_color_field(map, "muted", &mut current.muted, warnings);
        } else {
            warnings.push("theme.colors: invalid object, using defaults".to_string());
        }
    }
    if let Some(fonts) = object.get("fonts") {
        if let Some(map) = fonts.as_object() {
            let current = &mut config.theme.fonts;
            parse_font_field(map, "sans", &mut current.sans, warnings);
            parse_font_field(map, "mono", &mut current.mono, warnings);
        } else {
            warnings.push("theme.fonts: invalid object, using defaults".to_string());
        }
    }
    if let Some(raw) = object.get("radius") {
        match read_integer(raw) {
            Some(radius) if (MIN_RADIUS..=MAX_RADIUS).contains(&radius) => {
                config.theme.radius = radius;
            }
            _ => warnings.push("theme.radius: invalid value, using default".to_string()),
        }
    }
}

fn read_speed(value: &serde_json::Value) -> Option<f64> {
    value
        .as_f64()
        .filter(|speed| speed.is_finite() && (0.0..=MAX_MOTION_SPEED).contains(speed))
}

fn parse_motion(value: &serde_json::Value, config: &mut Config, warnings: &mut Vec<String>) {
    let Some(motion) = value.get("motion") else {
        return;
    };
    let Some(object) = motion.as_object() else {
        warnings.push("motion: invalid object, using defaults".to_string());
        return;
    };
    if let Some(raw) = object.get("reduce") {
        match raw.as_bool() {
            Some(reduce) => config.motion.reduce = reduce,
            None => warnings.push("motion.reduce: invalid value, using default".to_string()),
        }
    }
    if let Some(raw) = object.get("speed") {
        match read_speed(raw) {
            Some(speed) => config.motion.speed = speed,
            None => warnings.push("motion.speed: invalid value, using default".to_string()),
        }
    }
    if let Some(raw) = object.get("surfaces") {
        let Some(surfaces) = raw.as_object() else {
            warnings.push("motion.surfaces: invalid object, using defaults".to_string());
            return;
        };
        for (name, raw) in surfaces {
            let slot = match name.as_str() {
                "window" => &mut config.motion.window,
                "list" => &mut config.motion.list,
                _ => continue,
            };
            match read_speed(raw) {
                Some(speed) => *slot = speed,
                None => warnings.push(format!(
                    "motion.surfaces.{name}: invalid value, using default"
                )),
            }
        }
    }
}

/// Parses config JSON leniently: one bad key never discards the whole file.
pub fn parse_config(json: &str, home: Option<&Path>) -> (Config, Vec<String>) {
    let value: serde_json::Value = match serde_json::from_str(json) {
        Ok(value) => value,
        Err(error) => {
            return (
                Config::default(),
                vec![format!("invalid JSON, using defaults: {error}")],
            );
        }
    };
    let mut config = Config::default();
    let mut warnings = Vec::new();
    parse_window(&value, &mut config, &mut warnings);
    parse_terminal(&value, &mut config, &mut warnings);
    parse_script_dirs(&value, home, &mut config, &mut warnings);
    parse_theme(&value, &mut config, &mut warnings);
    parse_motion(&value, &mut config, &mut warnings);
    (config, warnings)
}

const DEFAULT_CONFIG_JSON: &str = r##"{
  "window": { "width": 640, "top_margin": 280, "offset_x": 0, "max_results": 8, "blur": true },
  "terminal": "ghostty",
  "theme": {
    "colors": {
      "background": "#0B0B0C",
      "accent": "#F5A623",
      "surface": "#121214",
      "selected": "#18181B",
      "border": "#222226",
      "foreground": "#F4F4F5",
      "muted": "#A1A1AA"
    },
    "fonts": { "sans": "Inter", "mono": "JetBrains Mono" },
    "radius": 8
  }
}
"##;

/// Resolves the active config path from the current process environment.
pub fn resolved_config_path() -> Option<PathBuf> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME");
    let home = std::env::var_os("HOME");
    config_path(
        xdg.as_deref().map(Path::new),
        home.as_deref().map(Path::new),
    )
}

/// Creates `path` with the default config template if it does not exist yet.
pub fn ensure_config_file(path: &Path) -> std::io::Result<()> {
    use std::io::Write as _;

    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => file.write_all(DEFAULT_CONFIG_JSON.as_bytes()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

fn load() -> Config {
    let xdg = std::env::var_os("XDG_CONFIG_HOME");
    let home = std::env::var_os("HOME");
    let Some(path) = config_path(
        xdg.as_deref().map(Path::new),
        home.as_deref().map(Path::new),
    ) else {
        return Config::default();
    };
    let content = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Config::default();
        }
        Err(error) => {
            eprintln!(
                "noir-launcher: config: could not read {}: {error}",
                path.display()
            );
            return Config::default();
        }
    };
    let home_path = home.as_deref().map(Path::new);
    let (config, warnings) = parse_config(&content, home_path);
    for warning in &warnings {
        eprintln!("noir-launcher: config: {warning}");
    }
    config
}

/// Renders the CSS template with validated theme values. Every value was
/// checked at parse time (hex colors, safe font names, bounded radius),
/// so substitution cannot inject CSS. The launcher placeholder names stay
/// valid by passing them as `extras` to the shared renderer.
pub fn render_css(template: &str, theme: &Theme) -> String {
    render_css_with_variant(template, theme, noir_ui::css::Variant::Dark)
}

pub fn render_css_with_variant(
    template: &str,
    theme: &Theme,
    variant: noir_ui::css::Variant,
) -> String {
    let radius = theme.radius.to_string();
    let radius_small = (theme.radius - 2).max(0).to_string();
    let extras = [
        ("background", theme.colors.background.as_str()),
        ("accent", theme.colors.accent.as_str()),
        ("surface", theme.colors.surface.as_str()),
        ("selected", theme.colors.selected.as_str()),
        ("border", theme.colors.border.as_str()),
        ("foreground", theme.colors.foreground.as_str()),
        ("muted", theme.colors.muted.as_str()),
        ("font_sans", theme.fonts.sans.as_str()),
        ("font_mono", theme.fonts.mono.as_str()),
        ("radius", radius.as_str()),
        ("radius_small", radius_small.as_str()),
    ];
    noir_ui::css::render(template, variant, &extras)
}

fn slot() -> &'static RwLock<&'static Config> {
    static SLOT: OnceLock<RwLock<&'static Config>> = OnceLock::new();
    SLOT.get_or_init(|| RwLock::new(Box::leak(Box::new(load()))))
}

/// Stores `next` in `slot` and returns it. The old value stays allocated
/// because callers may still hold a `&'static Config`; a reload is rare and
/// the struct is small.
fn swap(slot: &RwLock<&'static Config>, next: Config) -> &'static Config {
    let leaked: &'static Config = Box::leak(Box::new(next));
    match slot.write() {
        Ok(mut guard) => *guard = leaked,
        Err(poisoned) => *poisoned.into_inner() = leaked,
    }
    leaked
}

/// Returns the current process-wide config: loaded on first use and replaced by `reload`.
pub fn get() -> &'static Config {
    match slot().read() {
        Ok(guard) => *guard,
        Err(poisoned) => *poisoned.into_inner(),
    }
}

/// Reads `config.json` again and makes it the current config. Invalid values fall back
/// to defaults and print a warning, exactly as at startup.
pub fn reload() -> &'static Config {
    swap(slot(), load())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_hardcoded_values() {
        let (config, warnings) = parse_config("{}", None);
        assert!(warnings.is_empty());
        assert_eq!(config, Config::default());
        assert_eq!(config.window.width, 640);
        assert_eq!(config.window.top_margin, 280);
        assert_eq!(config.window.max_results, 8);
        assert_eq!(config.terminal, "ghostty");
        assert_eq!(config.script_dirs, None);
    }

    #[test]
    fn default_colors_match_noir_ui_tokens() {
        use noir_ui::tokens::dark;
        let colors = Colors::default();
        assert_eq!(colors.background, dark::SURFACE_BASE);
        assert_eq!(colors.accent, dark::ACCENT_PRIMARY);
        assert_eq!(colors.surface, dark::SURFACE_RAISED);
        assert_eq!(colors.selected, dark::SURFACE_ELEVATED);
        assert_eq!(colors.border, dark::SURFACE_BORDER);
        assert_eq!(colors.foreground, dark::TEXT_PRIMARY);
        assert_eq!(colors.muted, dark::TEXT_MUTED);
    }

    #[test]
    fn valid_width_keeps_other_defaults() {
        let (config, warnings) = parse_config("{\"window\":{\"width\":720}}", None);
        assert!(warnings.is_empty());
        assert_eq!(config.window.width, 720);
        assert_eq!(config.window.top_margin, 280);
        assert_eq!(config.window.max_results, 8);
    }

    #[test]
    fn malformed_json_returns_defaults_plus_warning() {
        let (config, warnings) = parse_config("{oops", None);
        assert_eq!(config, Config::default());
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn invalid_width_values_keep_default_and_warn() {
        for json in [
            "{\"window\":{\"width\":-5}}",
            "{\"window\":{\"width\":0}}",
            "{\"window\":{\"width\":\"big\"}}",
            "{\"window\":{\"width\":720.5}}",
            "{\"window\":{\"width\":5000}}",
        ] {
            let (config, warnings) = parse_config(json, None);
            assert_eq!(config.window.width, 640, "for {json}");
            assert!(
                warnings.iter().any(|w| w.contains("window.width")),
                "for {json}"
            );
        }
    }

    #[test]
    fn invalid_window_margins_and_limits_keep_defaults() {
        let (config, warnings) =
            parse_config("{\"window\":{\"top_margin\":-1,\"max_results\":0}}", None);
        assert_eq!(config.window.top_margin, 280);
        assert_eq!(config.window.max_results, 8);
        assert!(warnings.iter().any(|w| w.contains("window.top_margin")));
        assert!(warnings.iter().any(|w| w.contains("window.max_results")));
        let (config, warnings) = parse_config(
            "{\"window\":{\"top_margin\":2001,\"max_results\":21}}",
            None,
        );
        assert_eq!(config.window.top_margin, 280);
        assert_eq!(config.window.max_results, 8);
        assert_eq!(warnings.len(), 2);
    }

    #[test]
    fn blur_defaults_to_true() {
        let (config, warnings) = parse_config("{}", None);
        assert!(warnings.is_empty());
        assert!(config.window.blur);
    }

    #[test]
    fn blur_accepts_true_and_false() {
        for (json, expected) in [
            ("{\"window\":{\"blur\":true}}", true),
            ("{\"window\":{\"blur\":false}}", false),
        ] {
            let (config, warnings) = parse_config(json, None);
            assert!(warnings.is_empty(), "for {json}");
            assert_eq!(config.window.blur, expected, "for {json}");
        }
    }

    #[test]
    fn invalid_blur_values_keep_default_and_warn() {
        for json in [
            "{\"window\":{\"blur\":\"yes\"}}",
            "{\"window\":{\"blur\":1}}",
            "{\"window\":{\"blur\":null}}",
        ] {
            let (config, warnings) = parse_config(json, None);
            assert!(config.window.blur, "for {json}");
            assert!(
                warnings.iter().any(|w| w.contains("window.blur")),
                "for {json}"
            );
        }
    }

    #[test]
    fn shell_config_path_mirrors_launcher_layout() {
        let home = Path::new("/home/user");
        assert_eq!(
            shell_config_path(None, Some(home)),
            Some(home.join(".config/noir-shell/config.json"))
        );
        assert_eq!(shell_config_path(None, None), None);
    }

    #[test]
    fn shell_blur_reads_the_shell_bar_switch() {
        let base =
            std::env::temp_dir().join(format!("noir-launcher-shell-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join(".config/noir-shell")).unwrap();
        let home = Some(base.as_path());
        assert_eq!(shell_blur_at(None, home), None);
        for (content, expected) in [
            ("{\"bar\":{\"blur\":true}}", Some(true)),
            ("{\"bar\":{\"blur\":false}}", Some(false)),
            ("{\"bar\":{}}", None),
            ("{\"bar\":{\"blur\":\"yes\"}}", None),
            ("not json", None),
        ] {
            std::fs::write(base.join(".config/noir-shell/config.json"), content).unwrap();
            assert_eq!(shell_blur_at(None, home), expected, "for {content}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn glass_follows_the_shell_and_falls_back_to_window_blur() {
        assert!(glass_for(true, Some(true)));
        assert!(!glass_for(true, Some(false)));
        assert!(glass_for(false, Some(true)));
        assert!(!glass_for(false, Some(false)));
        assert!(glass_for(true, None));
        assert!(!glass_for(false, None));
    }

    #[test]
    fn invalid_script_dirs_keep_default_and_warn() {
        let home = Path::new("/home/user");
        for json in [
            "{\"script_dirs\":[]}",
            "{\"script_dirs\":\"/tmp\"}",
            "{\"script_dirs\":[42]}",
            "{\"script_dirs\":[\"relative/dir\"]}",
        ] {
            let (config, warnings) = parse_config(json, Some(home));
            assert_eq!(config.script_dirs, None, "for {json}");
            assert!(
                warnings.iter().any(|w| w.contains("script_dirs")),
                "for {json}"
            );
        }
    }

    #[test]
    fn valid_script_dirs_expand_tilde() {
        let home = Path::new("/home/user");
        let (config, warnings) = parse_config(
            "{\"script_dirs\":[\"~/.dotfiles/bin/utils\",\"/opt/scripts\"]}",
            Some(home),
        );
        assert!(warnings.is_empty());
        assert_eq!(
            config.script_dirs,
            Some(vec![
                PathBuf::from("/home/user/.dotfiles/bin/utils"),
                PathBuf::from("/opt/scripts"),
            ])
        );
    }

    #[test]
    fn invalid_terminal_keeps_default_and_warns() {
        for json in ["{\"terminal\":\"\"}", "{\"terminal\":\"ghostty -e\"}"] {
            let (config, warnings) = parse_config(json, None);
            assert_eq!(config.terminal, "ghostty", "for {json}");
            assert!(
                warnings.iter().any(|w| w.contains("terminal")),
                "for {json}"
            );
        }
    }

    #[test]
    fn config_path_ignores_relative_xdg() {
        let home = Path::new("/home/user");
        assert_eq!(
            config_path(Some(Path::new("relative")), Some(home)),
            Some(home.join(".config/noir-launcher/config.json"))
        );
        assert_eq!(
            config_path(None, Some(home)),
            Some(home.join(".config/noir-launcher/config.json"))
        );
        assert_eq!(
            config_path(Some(Path::new("/etc/xdg")), Some(home)),
            Some(PathBuf::from("/etc/xdg/noir-launcher/config.json"))
        );
        assert_eq!(config_path(None, None), None);
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let (config, warnings) = parse_config(
            "{\"future\":{\"nested\":true},\"window\":{\"width\":720}}",
            None,
        );
        assert_eq!(config.window.width, 720);
        assert!(warnings.is_empty());
    }

    #[test]
    fn invalid_theme_values_keep_defaults_and_warn() {
        let (config, warnings) = parse_config(
            "{\"theme\":{\"colors\":{\"accent\":\"red\"},\"radius\":99,\"fonts\":{\"sans\":\"A;B\"}}}",
            None,
        );
        assert_eq!(config.theme.colors.accent, "#F5A623");
        assert_eq!(config.theme.fonts.sans, "Inter");
        assert!(warnings.iter().any(|w| w.contains("theme.colors.accent")));
        assert!(warnings.iter().any(|w| w.contains("theme.fonts.sans")));
    }

    #[test]
    fn valid_theme_values_apply() {
        let (config, warnings) = parse_config(
            "{\"theme\":{\"colors\":{\"accent\":\"#00FF88\"},\"fonts\":{\"sans\":\"Noto Sans\"},\"radius\":12}}",
            None,
        );
        assert!(warnings.is_empty());
        assert_eq!(config.theme.colors.accent, "#00FF88");
        assert_eq!(config.theme.fonts.sans, "Noto Sans");
        assert_eq!(config.theme.radius, 12);
    }

    #[test]
    fn swap_replaces_the_stored_config_and_returns_it() {
        let slot: RwLock<&'static Config> = RwLock::new(Box::leak(Box::new(Config::default())));
        let mut next = Config::default();
        next.window.width = 777;

        let stored = swap(&slot, next);

        assert_eq!(stored.window.width, 777);
        assert_eq!(slot.read().unwrap().window.width, 777);
    }

    #[test]
    fn parse_after_edit_reflects_the_new_value() {
        let (first, _) = parse_config("{\"window\":{\"width\":700}}", None);
        let (second, _) = parse_config("{\"window\":{\"width\":900}}", None);
        assert_eq!(first.window.width, 700);
        assert_eq!(second.window.width, 900);
    }

    #[test]
    fn ensure_config_file_creates_defaults_and_preserves_existing() {
        let dir = std::env::temp_dir().join(format!("noir-config-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("noir-launcher/config.json");

        ensure_config_file(&path).unwrap();
        let created = std::fs::read_to_string(&path).unwrap();
        let (parsed, warnings) = parse_config(&created, None);
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(parsed, Config::default());

        std::fs::write(&path, "{\"window\":{\"width\":720}}").unwrap();
        ensure_config_file(&path).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\"window\":{\"width\":720}}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    const ORIGINAL_CSS: &str = r##"window {
  background-color: transparent;
}

.launcher-box {
  background-color: transparent;
  border: none;
  padding: 0;
}

.search-row {
  background: transparent;
}

.search-bar {
  background-color: #121214;
  border: none;
  border-radius: 9999px;
  min-height: 54px;
  padding: 0 10px 0 20px;
}

.search-bar.focused {
  box-shadow: inset 0 0 0 1px #F5A623;
}

.search-bar.glass {
  background-color: alpha(#121214, 0.5);
}

button.chrome-button {
  background: none;
  background-color: transparent;
  color: #F4F4F5;
  border: none;
  outline: none;
  box-shadow: none;
  border-radius: 9999px;
  min-width: 36px;
  min-height: 36px;
  padding: 0;
}

button.chrome-button:hover {
  background-color: alpha(#F4F4F5, 0.08);
}

button.chrome-button.active {
  background-color: #F5A623;
  color: #0B0B0C;
}

button.chrome-button:disabled {
  opacity: 0.45;
}

.results-panel {
  background-color: #121214;
  border: none;
  border-radius: 26px;
  padding: 8px 8px 12px;
}

.results-panel.glass {
  background-color: alpha(#121214, 0.5);
}

.search-icon {
  color: #A1A1AA;
}

.submenu-badge {
  color: #F5A623;
  background-color: alpha(#F5A623, 0.15);
  border-radius: 6px;
  padding: 2px 8px;
  font-family: "Inter", sans-serif;
  font-size: 12px;
  font-weight: 600;
  margin-right: 4px;
}

entry.search-input {
  background: transparent;
  background-color: transparent;
  color: #F4F4F5;
  caret-color: #F5A623;
  font-family: "Inter", sans-serif;
  font-size: 16px;
  font-weight: 400;
  border: none;
  outline: none;
  box-shadow: none;
  min-height: 54px;
  padding: 0 4px;
}

entry.search-input text {
  background: transparent;
}

entry.search-input placeholder {
  color: #A1A1AA;
  opacity: 1;
}

button.grid-chip {
  background: none;
  background-color: #18181B;
  color: #A1A1AA;
  border: none;
  outline: none;
  box-shadow: none;
  border-radius: 999px;
  min-width: 28px;
  min-height: 28px;
  padding: 0;
}

button.grid-chip.active {
  background-color: alpha(#F5A623, 0.15);
  color: #F5A623;
}

.section-divider {
  background-color: #222226;
  min-height: 1px;
}

.section-header {
  color: #6B6B74;
  font-family: "Inter", sans-serif;
  font-size: 11px;
  font-weight: 600;
  padding: 8px 12px 4px;
}

.results-scroll {
  background: transparent;
  margin-bottom: -8px;
  margin-top: 0;
}

list.results-list {
  background: transparent;
}

list.results-list row.result-row {
  background: transparent;
  border-radius: 16px;
  min-height: 44px;
  padding: 0 12px;
}

list.results-list row.result-row + row.result-row {
  margin-top: 2px;
}

list.results-list row.result-row:selected {
  background-color: #F5A623;
}

list.results-list row.result-row:selected .row-title {
  color: #0B0B0C;
}

list.results-list row.section-header-row {
  background: transparent;
  padding: 2px 0;
  min-height: 20px;
}

list.results-list row.section-divider-row {
  background: transparent;
  padding: 4px 0;
  min-height: 9px;
}

.row-title {
  color: #F4F4F5;
  font-family: "Inter", sans-serif;
  font-size: 14px;
  font-weight: 500;
}

.row-subtitle {
  color: #A1A1AA;
  font-family: "Inter", sans-serif;
  font-size: 12px;
}

.row-category {
  color: #A1A1AA;
  font-family: "Inter", sans-serif;
  font-size: 12px;
}

list.results-list row.result-row:selected .row-category {
  color: #0B0B0C;
}

list.results-list row.result-row:selected .enter-hint {
  color: #0B0B0C;
}

.enter-hint {
  color: #0B0B0C;
  font-family: "JetBrains Mono", monospace;
  font-size: 11px;
}

.calc-result {
  color: #F4F4F5;
  font-family: "JetBrains Mono", monospace;
  font-size: 16px;
  font-weight: 500;
}

flowbox.grid-list {
  background: transparent;
}

flowbox.grid-list flowboxchild.grid-item {
  background-color: #0B0B0C;
  border: 1px solid #222226;
  border-radius: 12px;
  padding: 12px 8px;
}

flowbox.grid-list flowboxchild.grid-item:selected {
  background-color: #18181B;
  border-color: #F5A623;
}

flowbox.grid-list .emoji-glyph {
  font-size: 32px;
}

.app-icon {
  color: #A1A1AA;
}

.glyph-tile {
  background-color: #121214;
  border: 1px solid #222226;
  border-radius: 6px;
}

.emoji-glyph {
  color: #F4F4F5;
  font-size: 20px;
}

.empty-state {
  padding: 32px 0;
}

.empty-title {
  color: #F4F4F5;
  font-family: "Inter", sans-serif;
  font-size: 20px;
  font-weight: 600;
}

.empty-subtitle {
  color: #A1A1AA;
  font-family: "Inter", sans-serif;
  font-size: 12px;
}

.panel-footer {
  padding: 8px 16px 0;
}

.launcher-footer {
  color: #6B6B74;
  font-family: "JetBrains Mono", monospace;
  font-size: 11px;
}

.inline-output-section {
  padding-top: 4px;
  margin-bottom: 4px;
}

.inline-output-scroll {
  background-color: #0B0B0C;
  border: 1px solid #222226;
  border-radius: 8px;
}

.inline-output {
  color: #F4F4F5;
  font-family: "JetBrains Mono", monospace;
  font-size: 14px;
  line-height: 1.57;
  padding: 12px 16px;
}
"##;

    #[test]
    fn theme_render_matches_golden_default_css() {
        let rendered = render_css(include_str!("style.css"), &Theme::default());
        assert_eq!(rendered, ORIGINAL_CSS);
    }

    #[test]
    fn offset_default_and_valid_values() {
        let (cfg, warnings) = parse_config("{}", None);
        assert_eq!(cfg.window.offset_x, 0);
        assert!(warnings.is_empty());

        for val in [-1000, 0, 120, 1000] {
            let json = format!("{{\"window\":{{\"offset_x\":{val}}}}}");
            let (cfg, warnings) = parse_config(&json, None);
            assert_eq!(cfg.window.offset_x, val);
            assert!(warnings.is_empty(), "unexpected warnings for {val}");
        }
    }

    #[test]
    fn offset_invalid_values_warn_and_keep_default() {
        for raw in ["-1001", "1001", "\"5\"", "1.5", "null"] {
            let json = format!("{{\"window\":{{\"offset_x\":{raw}}}}}");
            let (cfg, warnings) = parse_config(&json, None);
            assert_eq!(cfg.window.offset_x, 0, "for {raw}");
            assert!(
                warnings
                    .iter()
                    .any(|w| w == "window.offset_x: invalid value, using default"),
                "missing warning for {raw}: {warnings:?}"
            );
        }
    }

    #[test]
    fn chrome_css_renders_for_every_variant() {
        let tpl = include_str!("style.css");
        for variant in [noir_ui::css::Variant::Dark, noir_ui::css::Variant::Light] {
            let rendered = render_css_with_variant(tpl, &Theme::default(), variant);
            assert!(!rendered.contains("{{"));
            assert!(!rendered.contains("}}"));
            assert!(rendered.contains("border-radius: 9999px;"));
            assert!(rendered.contains("border-radius: 26px;"));
            assert!(rendered.contains("border-radius: 16px;"));
            for sel in [
                ".search-row",
                ".search-bar",
                ".search-bar.focused",
                ".search-bar.glass",
                ".results-panel.glass",
                "button.chrome-button",
                "button.chrome-button.active",
                "button.chrome-button:disabled",
                ".results-panel",
                "row.result-row:selected",
                ".panel-footer",
                ".enter-hint",
            ] {
                assert!(rendered.contains(sel), "missing selector {sel}");
            }
        }
    }

    #[test]
    fn result_rows_apply_selection_without_a_transition() {
        // Filter and arrow-key feedback must land on the first frame: no CSS
        // transition may delay a result row's selected background or its
        // foreground colors.
        let rendered = render_css(include_str!("style.css"), &Theme::default());
        assert!(
            !rendered.contains("transition:"),
            "result-row selection must not wait for a CSS transition"
        );
    }

    #[test]
    fn focused_search_bar_uses_amber_ring_and_glass_is_translucent() {
        // Same pattern as noir-lock's password pill: an inset box-shadow ring
        // in accent, so the focused ring paints without resizing the pill.
        let rendered = render_css(include_str!("style.css"), &Theme::default());
        assert!(rendered.contains(".search-bar.focused"));
        assert!(rendered.contains("box-shadow: inset 0 0 0 1px #F5A623;"));
        assert!(rendered.contains(".search-bar.glass"));
        assert!(rendered.contains(".results-panel.glass"));
        assert!(rendered.contains("alpha(#121214, 0.5)"));
    }

    #[test]
    fn theme_accent_override_replaces_every_amber() {
        let mut theme = Theme::default();
        theme.colors.accent = "#00FF88".to_string();
        let rendered = render_css(include_str!("style.css"), &theme);
        assert!(!rendered.contains("#F5A623"));
        assert!(rendered.contains("#00FF88"));
    }

    #[test]
    fn theme_rejects_css_injection_in_colors() {
        let (config, warnings) = parse_config(
            "{\"theme\":{\"colors\":{\"accent\":\"red; } window { display: none\",\"background\":\"#12\"}}}",
            None,
        );
        assert_eq!(config.theme.colors.accent, "#F5A623");
        assert_eq!(config.theme.colors.background, "#0B0B0C");
        assert!(warnings.iter().any(|w| w.contains("theme.colors.accent")));
        let rendered = render_css("a{color:{{accent}};}", &config.theme);
        assert_eq!(rendered, "a{color:#F5A623;}");
    }

    #[test]
    fn theme_rejects_unsafe_font_family() {
        for font in ["", "A;B", "A{B}", "x".repeat(65).as_str()] {
            let json = format!("{{\"theme\":{{\"fonts\":{{\"sans\":\"{font}\"}}}}}}");
            let (config, warnings) = parse_config(&json, None);
            assert_eq!(config.theme.fonts.sans, "Inter", "for {font:?}");
            assert!(
                warnings.iter().any(|w| w.contains("theme.fonts.sans")),
                "for {font:?}"
            );
        }
        let rendered = render_css(include_str!("style.css"), &Theme::default());
        assert!(rendered.contains("\"Inter\", sans-serif"));
        assert!(rendered.contains("\"JetBrains Mono\", monospace"));
    }

    #[test]
    fn theme_radius_mapping_uses_small_variant() {
        let mut theme = Theme::default();
        theme.radius = 12;
        let rendered = render_css(include_str!("style.css"), &theme);
        assert!(rendered.contains("border-radius: 12px;"));
        assert!(rendered.contains("border-radius: 10px;"));
        theme.radius = 1;
        let rendered = render_css(include_str!("style.css"), &theme);
        assert!(rendered.contains("border-radius: 1px;"));
        assert!(rendered.contains("border-radius: 0px;"));
    }

    #[test]
    fn theme_render_leaves_no_placeholders() {
        let (config, _) = parse_config(
            "{\"theme\":{\"colors\":{\"accent\":\"#00FF88\"},\"radius\":4}}",
            None,
        );
        let rendered = render_css(include_str!("style.css"), &config.theme);
        assert!(!rendered.contains("{{"));
        assert!(!rendered.contains("}}"));
    }

    #[test]
    fn motion_defaults_are_normal_speed() {
        let (config, warnings) = parse_config("{}", None);
        assert!(warnings.is_empty());
        assert_eq!(config.motion, MotionConfig::default());
    }

    #[test]
    fn motion_block_is_parsed() {
        let json = r#"{"motion":{"reduce":true,"speed":1.5,"surfaces":{"window":0,"list":2}}}"#;
        let (config, warnings) = parse_config(json, None);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(config.motion.reduce);
        assert_eq!(config.motion.speed, 1.5);
        assert_eq!(config.motion.window, 0.0);
        assert_eq!(config.motion.list, 2.0);
    }

    #[test]
    fn motion_invalid_values_warn_and_keep_defaults() {
        let json = r#"{"motion":{"reduce":"yes","speed":9,"surfaces":{"window":-1,"dock":1}}}"#;
        let (config, warnings) = parse_config(json, None);
        assert_eq!(config.motion, MotionConfig::default());
        assert_eq!(warnings.len(), 3, "{warnings:?}");
    }

    #[test]
    fn motion_bad_object_warns() {
        let (config, warnings) = parse_config(r#"{"motion":3}"#, None);
        assert_eq!(config.motion, MotionConfig::default());
        assert_eq!(warnings.len(), 1);
    }
}
