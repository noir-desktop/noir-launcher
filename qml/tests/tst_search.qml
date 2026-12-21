import QtQuick
import QtTest
import "../lib/search.js" as Search

TestCase {
    name: "Search"
    function test_rank() {
        const items = [
            { id: "a", title: "Demo Able", subtitle: "", keywords: [] },
            { id: "b", title: "Demo Beta", subtitle: "", keywords: [] },
            { id: "s", title: "Spotify", subtitle: "Music", keywords: ["audio"] }
        ];
        compare(Search.rank("spot", items, 8, {})[0].id, "s");
        compare(Search.rank("audio", items, 8, {})[0].id, "s");
        compare(Search.rank("demo", items, 8, { b: 2 })[0].id, "b");
        compare(Search.rank("demo", items, 1, {}).length, 1);
        compare(Search.rank("xxx", items, 8, {}).length, 0);
        compare(Search.rank("", items, 2, {}).length, 2);
        verify(Search.fuzzyScore("sp", "Spotify") > Search.fuzzyScore("sp", "Desktop"));
    }
}
