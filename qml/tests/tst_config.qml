import QtQuick
import QtTest
import "../lib/config.js" as Config

TestCase {
    name: "Config"
    function test_defaults() {
        var result = Config.parse("{}", "/home/test", {}, {});
        compare(result.value.window.width, 640);
        compare(result.value.window.max_results, 8);
        compare(result.value.terminal, "ghostty");
    }
    function test_validation() {
        var result = Config.parse('{"window":{"width":10,"top_margin":300,"max_results":21},"terminal":"bad shell","script_dirs":["relative"]}', "/home/test", {}, {});
        compare(result.value.window.width, 640);
        compare(result.value.window.top_margin, 300);
        compare(result.value.window.max_results, 8);
        compare(result.value.terminal, "ghostty");
        compare(result.warnings.length, 4);
    }
    function test_overrides() {
        var result = Config.parse('{"terminal":"foot","script_dirs":["~/scripts","/opt/scripts"],"theme":{"colors":{"accent":"#123456"}}}', "/home/test", { TERMINAL: "kitty", NOIR_LAUNCHER_SCRIPT_DIRS: "/tmp/a:/tmp/b" }, {});
        compare(result.value.terminal, "kitty");
        compare(result.value.script_dirs, ["/tmp/a", "/tmp/b"]);
        compare(result.value.theme.primary, "#123456");
    }
}
