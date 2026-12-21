import QtQuick
import QtTest
import "../lib/providers.js" as Providers
TestCase {
    name: "Providers"
    function test_enabled() {
        var records = [
            { id: "local.a", ok: true, surfaces: ["launcher"], name: "A", icon: "package" },
            { id: "local.b", ok: true, surfaces: ["bar"], name: "B" },
            { id: "local.c", ok: false, surfaces: ["launcher"], name: "C" }
        ];
        compare(Providers.enabled(records, { "local.a": true, "local.b": true, "local.c": true }).map(row => row.id), ["local.a"]);
        compare(Providers.enabled(records, {}).length, 0);
    }
    function test_actions() {
        var item = { id: "x", title: "Item", actions: [{ id: "first", label: "First" }, { id: "second", label: "Second", primary: true, destructive: true }] };
        compare(Providers.action(item, false), "second");
        compare(Providers.action(item, true), "second");
        item.actions.pop();
        compare(Providers.action(item, false), "first");
        compare(Providers.action(item, true), null);
    }
    function test_rows() {
        var plugin = { id: "local.a", name: "A", icon: "package" };
        var rows = Providers.rows(plugin, { ok: true, items: [{ id: "x", title: "Result", actions: [{ id: "open", label: "Open" }] }] });
        compare(rows[0].pluginId, plugin.id);
        compare(rows[0].payload.id, "x");
        compare(Providers.rows(plugin, { ok: false, error: "timed out" })[0].kind, "plugin-error");
    }

    function test_active_chip() {
        compare(Providers.activeChip("All", "", true), "Scripts");
        compare(Providers.activeChip("All", "local.clipboard", false), "Clipboard");
        compare(Providers.activeChip("Applications", "", false), "Applications");
        compare(Providers.activeChip("All", "local.other", false), "All");
        compare(Providers.activeChip("All", "", false), "All");
    }

    function test_clipboard_chip_availability() {
        var basic = Providers.chips([]);
        compare(basic.map(chip => chip.name), ["Applications", "Scripts"]);
        var chips = Providers.chips([{ id: "local.clipboard", name: "Clipboard", icon: "clipboard" }]);
        compare(chips.map(chip => chip.name), ["Applications", "Scripts", "Clipboard"]);
        compare(Providers.chipSelection(chips, "All", "Clipboard"), { mode: "All", pluginMode: "local.clipboard" });
        compare(Providers.chipSelection(chips, "Clipboard", "Clipboard"), { mode: "All", pluginMode: "" });
        compare(Providers.chipSelection(chips, "Clipboard", "Applications"), { mode: "Applications", pluginMode: "" });
        compare(Providers.chipSelection(basic, "All", "Clipboard"), null);
        compare(Providers.nextChip(chips, "Scripts"), "Clipboard");
        compare(Providers.nextChip(chips, "Clipboard"), "All");
        compare(Providers.nextChip(basic, "Scripts"), "All");
    }
}
