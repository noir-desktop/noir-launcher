.pragma library

function fuzzyScore(query, target) {
    var q = Array.from(query.trim().toLowerCase());
    var t = Array.from(target.toLowerCase());
    if (!q.length) return 0;
    var index = 0;
    var score = 0;
    var previous = -2;
    for (var i = 0; i < t.length && index < q.length; i++) {
        if (t[i] !== q[index]) continue;
        score += 10;
        if (i === 0) score += 25;
        else if (" -_.".includes(t[i - 1])) score += 15;
        if (i === previous + 1) score += 12;
        previous = i;
        index++;
    }
    return index === q.length ? score - Math.min(t.length - q.length, 40) : null;
}

function rank(query, items, limit, usage) {
    if (!query.trim()) return items.slice(0, limit);
    var scored = [];
    for (var item of items) {
        var title = fuzzyScore(query, item.title);
        var scores = [title === null ? null : title + 20, fuzzyScore(query, item.subtitle || "")];
        for (var keyword of item.keywords || []) scores.push(fuzzyScore(query, keyword));
        var matches = scores.filter(score => score !== null);
        if (matches.length) scored.push({ item: item, score: Math.max(...matches), count: usage[item.id] || 0 });
    }
    scored.sort((a, b) => b.score - a.score || b.count - a.count ||
        (a.item.title < b.item.title ? -1 : a.item.title > b.item.title ? 1 : 0));
    return scored.slice(0, limit).map(entry => entry.item);
}
