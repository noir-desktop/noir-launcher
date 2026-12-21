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
}
