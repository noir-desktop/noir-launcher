.pragma library
.import "search.js" as Search

function parse(input) {
    var entries = [];
    for (var line of input.split(/\r?\n/)) {
        var marker = line.indexOf("\0icon\x1f");
        var text = marker < 0 ? line : line.slice(0, marker);
        var icon = marker < 0 ? "" : line.slice(marker + 6).trim();
        if (text.trim()) entries.push({ text: text, icon: icon });
    }
    return entries;
}

function rank(query, entries) {
    if (!query.trim()) return entries.slice();
    var scored = entries.map((entry, index) => ({ entry: entry, index: index, score: Search.fuzzyScore(query, entry.text) }));
    return scored.filter(item => item.score !== null).sort((a, b) => b.score - a.score || a.index - b.index).map(item => item.entry);
}
