.pragma library

function enabled(records, map) {
    return records.filter(record => record.ok && record.kind !== "qml" &&
        Array.isArray(record.surfaces) && record.surfaces.includes("launcher") &&
        map[record.id] === true);
}

function action(item, destructive) {
    if (!item || !Array.isArray(item.actions) || !item.actions.length) return null;
    var selected = item.actions.find(action => destructive ? action.destructive === true : action.primary === true);
    return selected ? selected.id : destructive ? null : item.actions[0].id;
}

function rows(plugin, response) {
    if (!response.ok) return [{ id: plugin.id + ":error", kind: "plugin-error", pluginId: plugin.id, title: response.error || response.message || "Failed", subtitle: plugin.name, group: plugin.name, icon: plugin.icon }];
    return response.items.map(item => ({
        id: plugin.id + ":" + item.id, kind: "plugin-result", title: item.title,
        subtitle: item.subtitle || "", group: plugin.name, icon: item.icon || plugin.icon, pluginId: plugin.id, payload: item
    }));
}

function topLevel(plugin) {
    return { id: plugin.id, kind: "plugin", title: plugin.name, subtitle: "", icon: plugin.icon, keywords: [], payload: plugin.id };
}

function chips(plugins) {
    var result = [
        { name: "Applications", icon: "layout-grid" },
        { name: "Scripts", icon: "terminal" }
    ];
    if (plugins.some(plugin => plugin.id === "local.clipboard")) {
        result.push({ name: "Clipboard", icon: "clipboard", providerId: "local.clipboard" });
    }
    return result;
}

function activeChip(mode, pluginMode, inlineScript) {
    if (inlineScript) return "Scripts";
    if (pluginMode === "local.clipboard") return "Clipboard";
    return pluginMode ? "All" : mode;
}

function chipSelection(chips, current, next) {
    if (next === "All" || next === current) return { mode: "All", pluginMode: "" };
    var chip = chips.find(item => item.name === next);
    if (!chip) return null;
    return { mode: chip.providerId ? "All" : chip.name, pluginMode: chip.providerId || "" };
}

function nextChip(chips, current) {
    var modes = ["All"].concat(chips.map(chip => chip.name));
    return modes[(modes.indexOf(current) + 1) % modes.length];
}
