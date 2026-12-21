import QtQuick
import QtTest
import "../lib/emojis.js" as Emojis
TestCase {
    name: "Emojis"
    function test_search() {
        var fire = Emojis.search(":fire", 8, {}).find(row => row.title === "fire");
        compare(fire.payload, "🔥");
        compare(fire.subtitle, "fire");
        compare(Emojis.search(":", 8, { "emoji:🔥": 1 })[0].title, "fire");
        compare(Emojis.search(":", 8, {}).length, 8);
        compare(Emojis.search(":", 8, {}).map(row => row.title), Emojis.catalog.slice(0, 8).map(row => row.title));
        verify(Emojis.search(":smile", 8, {}).every(row => row.kind === "emoji"));
        verify(Emojis.catalog.every(row => !/[\u{1F3FB}-\u{1F3FF}]/u.test(row.payload)));
    }
}
