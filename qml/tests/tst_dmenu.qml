import QtQuick
import QtTest
import "../lib/dmenu.js" as Dmenu
TestCase {
    name: "Dmenu"
    function test_parse() {
        compare(Dmenu.parse("alpha\r\n\r\n  \nbeta\r\ngamma\n").map(row => row.text), ["alpha", "beta", "gamma"]);
        var rows = Dmenu.parse("hello\0icon\x1fclipboard\n[[ binary ]]\0icon\x1fimage\nplain\n");
        compare(rows[0], { text: "hello", icon: "clipboard" });
        compare(rows[1].icon, "image");
        compare(rows[2].icon, "");
        compare(Dmenu.rank("clipboard", rows).length, 0);
        compare(Dmenu.rank("hell", rows)[0].text, "hello");
    }
    function test_rank() {
        var rows = Dmenu.parse("beta\nalpha\ngamma");
        compare(Dmenu.rank(" ", rows), rows);
        rows = Dmenu.parse("clip one\nclip two\nclear clip");
        compare(Dmenu.rank("clip", rows), rows);
        compare(Dmenu.rank("fire", Dmenu.parse("firefox\nghostty"))[0].text, "firefox");
        compare(Dmenu.rank("/clear", Dmenu.parse("https://example.org/clear\n/clear - Clear clipboard history"))[0].text, "/clear - Clear clipboard history");
    }
}
