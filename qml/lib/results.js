.pragma library
.import "search.js" as Search
.import "calc.js" as Calc

function build(mode, query, sources, limit, usage, category, browse) {
    var text = query.trim();
    var items = sources.catalog;
    if (category) {
        items = category === "Apps" ? sources.apps : sources.scripts.filter(item => item.category.toLowerCase() === category.toLowerCase());
    } else if (mode === "Applications") {
        items = sources.apps;
    } else if (mode === "Scripts") {
        items = sources.scripts;
    }
    if (!text) return category || mode !== "All" ? items : browse ? sources.categories.concat(sources.providers) : [];
    var calc = category ? null : Calc.evaluate(text);
    var ranked = Search.rank(text, items, limit - (calc === null ? 0 : 1), usage);
    return calc === null ? ranked : [{ id: "calc", kind: "calc", title: calc, subtitle: text, payload: calc }].concat(ranked);
}

function group(items, topHit, flat) {
    if (flat || !items.length) return { items: items, headers: {} };
    var labels = { app: "APPS", script: "SCRIPTS", calc: "", submenu: "CATEGORIES", plugin: "CATEGORIES", emoji: "EMOJIS", settings: "ACTIONS", copy: "ACTIONS" };
    var groups = [];
    var ordered = [];
    var headers = {};
    var first = items[0];
    if (topHit && first.kind !== "calc" && !first.group) {
        headers[0] = "TOP HIT";
        ordered.push(first);
        items = items.slice(1);
    }
    for (var item of items) {
        var label = item.group || labels[item.kind] || "";
        var section = groups.find(group => group.label === label);
        if (!section) {
            section = { label: label, items: [] };
            groups.push(section);
        }
        section.items.push(item);
    }
    for (var section of groups) {
        if (section.label) headers[ordered.length] = section.label;
        ordered = ordered.concat(section.items);
    }
    return { items: ordered, headers: headers };
}

function copyItem(output) {
    if (!output) return null;
    var count = output.split("\n").length;
    return { id: "copy", kind: "copy", title: "Copy result", subtitle: count === 1 ? "1 line" : count + " lines", icon: "clipboard", payload: output };
}
