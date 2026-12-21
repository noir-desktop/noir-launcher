import QtQuick
import QtTest
import "../lib/results.js" as Results
TestCase {
    name: "Results"
    function test_modes_and_categories() {
        var apps = Array.from({ length: 12 }, (_, index) => ({
            id: "app:" + index, kind: "app", title: "Demo app " + String(index).padStart(2, "0"), keywords: []
        }));
        var scripts = [{ id: "script:install", kind: "script", category: "Install", title: "Demo installer" }];
        var categories = [{ id: "submenu:Apps", kind: "submenu", title: "Apps" }];
        var sources = { apps: apps, scripts: scripts, categories: categories, catalog: categories.concat(scripts, apps), providers: [] };
        compare(Results.build("All", "", sources, 8, {}, "", false), []);
        compare(Results.build("All", "", sources, 8, {}, "", true), categories);
        compare(Results.build("Applications", "", sources, 8, {}, "", false), apps);
        compare(Results.build("Scripts", "", sources, 8, {}, "", false), scripts);
        compare(Results.build("All", "demo", sources, 8, {}, "Apps", true), apps.slice(0, 8));
        compare(Results.build("All", "", sources, 8, {}, "install", true), scripts);
        compare(Results.build("All", "2+2", sources, 8, {}, "Apps", true), []);
        compare(Results.build("Applications", "18*24", sources, 8, {}, "", false)[0].title, "432");
    }

    function test_rust_section_order() {
        var items = [
            { id: "app:1", kind: "app" },
            { id: "script:1", kind: "script" },
            { id: "app:2", kind: "app" },
            { id: "script:2", kind: "script" },
            { id: "plugin:1", kind: "plugin-result", group: "Clipboard" }
        ];
        var grouped = Results.group(items, true, false);
        compare(grouped.items.map(item => item.id), ["app:1", "script:1", "script:2", "app:2", "plugin:1"]);
        compare(grouped.headers, { 0: "TOP HIT", 1: "SCRIPTS", 3: "APPS", 4: "Clipboard" });
        compare(Results.group(items, true, true), { items: items, headers: {} });
        var categories = [{ id: "apps", kind: "submenu" }, { id: "clipboard", kind: "plugin" }];
        compare(Results.group(categories, false, false).headers, { 0: "CATEGORIES" });
        var calc = [{ id: "calc", kind: "calc" }, items[0]];
        compare(Results.group(calc, true, false).headers, { 1: "APPS" });
    }

    function test_inline_copy_row() {
        compare(Results.copyItem(""), null);
        compare(Results.copyItem("hello").title, "Copy result");
        compare(Results.copyItem("hello").subtitle, "1 line");
        compare(Results.copyItem("first\nsecond").subtitle, "2 lines");
        compare(Results.copyItem("first\nsecond").payload, "first\nsecond");
    }
}
