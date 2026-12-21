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
    function test_motion() {
        var result = Config.parse('{"motion":{"reduce":true,"speed":2,"surfaces":{"window":0,"list":1.5}}}', "", {}, {});
        compare(result.value.motion, { reduce: true, speed: 2, surfaces: { panel: 0, list: 1.5 } });
        result = Config.parse('{"motion":{"speed":4,"reduce":"yes","surfaces":{"window":-1}}}', "", {}, {});
        compare(result.value.motion, { reduce: false, speed: 1, surfaces: { panel: 1, list: 1 } });
        compare(result.warnings.length, 3);
    }
    function test_defaults_and_invalid_values() {
        for (var width of [-5, 0, "big", 720.5, 5000]) {
            var result = Config.parse(JSON.stringify({ window: { width: width } }), "", {}, {});
            compare(result.value.window.width, 640);
            compare(result.warnings.length, 1);
        }
        var valid = Config.parse('{"window":{"width":720,"blur":false},"theme":{"colors":{"accent":"#00FF88"},"fonts":{"sans":"Noto Sans"},"radius":12}}', "", {}, {});
        compare(valid.value.window.width, 720);
        compare(valid.value.theme.primary, "#00FF88");
        compare(valid.value.theme.fonts.sans, "Noto Sans");
        compare(valid.value.theme.radius, 12);
        compare(valid.warnings.length, 0);
        compare(Config.parse("{oops", "", {}, {}).warnings.length, 1);
        compare(Config.parse('{"script_dirs":["/user/scripts"]}', "", { NOIR_LAUNCHER_SCRIPT_DIRS: "" }, {}).value.script_dirs, []);
        compare(Config.parse('{}', "", { NOIR_LAUNCHER_SCRIPT_DIRS: "/a::/b" }, {}).value.script_dirs, ["/a", "/b"]);
    }
    function test_overrides() {
        var result = Config.parse('{"terminal":"foot","script_dirs":["~/scripts","/opt/scripts"],"theme":{"colors":{"accent":"#123456"}}}', "/home/test", { TERMINAL: "kitty", NOIR_LAUNCHER_SCRIPT_DIRS: "/tmp/a:/tmp/b" }, {});
        compare(result.value.terminal, "kitty");
        compare(result.value.script_dirs, ["/tmp/a", "/tmp/b"]);
        compare(result.value.theme.primary, "#123456");
    }
}
