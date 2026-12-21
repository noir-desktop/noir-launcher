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
