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
