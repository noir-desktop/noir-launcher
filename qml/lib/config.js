.pragma library

function absolute(path) {
    return typeof path === "string" && path.startsWith("/") && path.length > 1 && !/[\x00-\x1f\x7f]/.test(path);
}

function parse(text, home, env, defaults) {
    var warnings = [];
    var raw;
    try { raw = text.trim() ? JSON.parse(text) : {}; } catch (_) { raw = null; }
    function object(value, name) {
        if (value === undefined) return {};
        if (value && typeof value === "object" && !Array.isArray(value)) return value;
        warnings.push(name + ": invalid object, using defaults");
        return {};
    }
    raw = object(raw, "config");
    function field(source, key, fallback, validate, prefix) {
        if (source[key] === undefined) return fallback;
        if (validate(source[key])) return source[key];
        warnings.push(prefix + key + ": invalid value, using default");
        return fallback;
    }
    function range(min, max) { return value => Number.isInteger(value) && value >= min && value <= max; }
    var window = object(raw.window, "window");
    var terminalPattern = value => typeof value === "string" && /^[a-zA-Z0-9._/-]+$/.test(value);
    var terminal = field(raw, "terminal", "ghostty", terminalPattern, "");
    if (terminalPattern(env.TERMINAL)) terminal = env.TERMINAL;
    function expand(path) {
        if (typeof path === "string" && path.startsWith("~/") && absolute(home)) return home + path.slice(1);
        return path;
    }
    var dirs = field(raw, "script_dirs", null, value => Array.isArray(value) && value.length > 0 && value.every(path => absolute(expand(path))), "");
    dirs = dirs ? dirs.map(expand) : (absolute(home) ? [home + "/.dotfiles/bin/sys", home + "/.dotfiles/bin/utils", home + "/.dotfiles/configs/launcher/scripts", home + "/.local/share/noir-launcher/scripts"] : []);
    if (typeof env.NOIR_LAUNCHER_SCRIPT_DIRS === "string") {
        var override = env.NOIR_LAUNCHER_SCRIPT_DIRS.split(":").filter(Boolean).map(expand);
        if (override.every(absolute)) dirs = override;
    }
    var theme = object(raw.theme, "theme");
    var colors = object(theme.colors, "theme.colors");
    var fonts = object(theme.fonts, "theme.fonts");
    var roles = { background: "background", surface: "surface", selected: "elevated", border: "border", foreground: "foreground", muted: "mutedForeground", accent: "primary" };
    var mapped = {};
    for (var key of Object.keys(roles)) {
        mapped[roles[key]] = field(colors, key, defaults[roles[key]], value => typeof value === "string" && /^#(?:[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$/.test(value), "theme.colors.");
    }
    var font = value => typeof value === "string" && /^[a-zA-Z0-9 _-]{1,64}$/.test(value);
    mapped.fonts = { sans: field(fonts, "sans", "Inter", font, "theme.fonts."), mono: field(fonts, "mono", "JetBrains Mono", font, "theme.fonts.") };
    mapped.radius = field(theme, "radius", 8, range(0, 24), "theme.");
    var motion = object(raw.motion, "motion");
    var surfaces = object(motion.surfaces, "motion.surfaces");
    var speed = value => typeof value === "number" && Number.isFinite(value) && value >= 0 && value <= 3;
    var motionSettings = {
        reduce: field(motion, "reduce", false, value => typeof value === "boolean", "motion."),
        speed: field(motion, "speed", 1, speed, "motion."),
        surfaces: {
            panel: field(surfaces, "window", 1, speed, "motion.surfaces."),
            list: field(surfaces, "list", 1, speed, "motion.surfaces.")
        }
    };
    return { value: {
        window: {
            width: field(window, "width", 640, range(320, 1600), "window."),
            top_margin: field(window, "top_margin", 280, range(0, 2000), "window."),
            offset_x: field(window, "offset_x", 0, range(-1000, 1000), "window."),
            max_results: field(window, "max_results", 8, range(1, 20), "window.")
        },
        terminal: terminal, script_dirs: dirs, theme: mapped, motion: motionSettings
    }, warnings: warnings };
}
