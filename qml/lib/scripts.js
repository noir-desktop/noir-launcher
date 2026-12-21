.pragma library

function parse(path, content) {
    var result = { path: path, title: "", description: "", category: "Scripts", keywords: [], terminal: false, output: false };
    for (var line of content.split(/\r?\n/).slice(0, 40)) {
        line = line.trim();
        if (!line) continue;
        if (!line.startsWith("#")) break;
        var match = line.match(/^#\s*@launcher\.(\w+)\s+(.+)$/);
        if (!match) continue;
        var key = match[1], value = match[2].trim();
        if ((key === "title" || key === "category") && value) result[key] = value;
        else if (key === "description") result.description = value;
        else if (key === "keywords") result.keywords = value.replace(/^\[|\]$/g, "").split(",").map(word => word.trim().replace(/^['"]|['"]$/g, "")).filter(Boolean);
        else if (key === "terminal" || key === "output") result[key] = value.toLowerCase() === "true";
    }
    return result.title ? result : null;
}
