.pragma library

function unescapeKey(key) {
    var output = "";
    for (var i = 0; i < key.length; i++) {
        if (key[i] !== "\\") {
            output += key[i];
            continue;
        }
        var escapes = { "\\": "\\", t: "\t", n: "\n", r: "\r" };
        if (!Object.prototype.hasOwnProperty.call(escapes, key[++i])) return null;
        output += escapes[key[i]];
    }
    return output;
}

function parse(text) {
    var counts = Object.create(null);
    for (var line of text.split(/\r?\n/)) {
        var separator = line.indexOf("\t");
        if (separator <= 0) continue;
        var key = unescapeKey(line.slice(0, separator));
        var raw = line.slice(separator + 1);
        var count = Number(raw);
        if (key !== null && /^\d+$/.test(raw) && Number.isSafeInteger(count)) counts[key] = count;
    }
    return counts;
}

function record(counts, key) {
    counts[key] = Math.min(Number.MAX_SAFE_INTEGER, (counts[key] || 0) + 1);
}

function serialize(counts) {
    return Object.keys(counts).sort().map(key =>
        key.replace(/\\/g, "\\\\").replace(/\t/g, "\\t").replace(/\n/g, "\\n").replace(/\r/g, "\\r")
        + "\t" + counts[key] + "\n").join("");
}
