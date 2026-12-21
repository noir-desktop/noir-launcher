import QtQuick
import Quickshell
import Quickshell.Io
import "lib/providers.js" as Providers
import "lib/pluginsettings.js" as Settings

Scope {
    id: root
    property bool active: true
    required property string configDir
    readonly property string pluginsDir: configDir + "/plugins"
    property var records: []
    property var enabledMap: ({})
    property var settings: ({})
    property var queries: ({})
    readonly property var launcherPlugins: Providers.enabled(records, enabledMap).map(record =>
        Object.assign({}, record, { settingsSchema: record.settings, settings: settings[record.id] }))

    function localPath(path) {
        return decodeURIComponent(Qt.resolvedUrl(path).toString().replace(/^file:\/\//, ""));
    }

    function discover() {
        if (active && !discovery.running) discovery.running = true;
    }

    FileView {
        id: enabledFile
        path: root.active ? root.configDir + "/config.json" : ""
        watchChanges: root.active
        printErrors: false
        onFileChanged: reload()
        onLoaded: {
            try {
                const config = JSON.parse(text());
                root.enabledMap = config.plugins && config.plugins.enabled || {};
            } catch (_) { root.enabledMap = {}; }
            root.discover();
        }
    }

    Timer {
        interval: 5000
        repeat: true
        running: root.active
        triggeredOnStart: true
        onTriggered: root.discover()
    }

    Process {
        id: discovery
        command: ["python3", root.localPath("scripts/plugin-host.py"), "discover", "--dir", root.pluginsDir]
        stdout: StdioCollector { id: discovered }
        onExited: code => {
            if (code !== 0) return;
            try { root.records = JSON.parse(discovered.text); } catch (_) { root.records = []; }
        }
    }

    Variants {
        model: Providers.enabled(root.records, root.enabledMap).filter(record => Array.isArray(record.settings))
        delegate: Scope {
            required property var modelData
            FileView {
                path: root.configDir + "/" + modelData.slug + ".json"
                watchChanges: true
                printErrors: false
                onFileChanged: reload()
                onLoaded: apply()
                onLoadFailed: apply()
                function apply() {
                    const schema = Settings.parseSchema(modelData.settings);
                    if (!schema.ok) return;
                    const next = Object.assign({}, root.settings);
                    next[modelData.id] = Settings.resolveValues(schema.fields, text()).values;
                    root.settings = next;
                }
            }
        }
    }

    function queryLauncher(id, query, limit, callback) {
        if (queries[id]) {
            queries[id].cancelled = true;
            queries[id].running = false;
        }
        request("query", id, query, ["--limit", String(limit)], callback);
    }

    function activateLauncher(id, itemId, actionId, query, callback) {
        request("activate", id, query, ["--item-id", itemId, "--action-id", actionId], callback);
    }

    function request(kind, id, query, args, callback) {
        const plugin = launcherPlugins.find(item => item.id === id);
        if (!plugin || query.length > 200) {
            callback({ ok: false, error: "invalid request" });
            return;
        }
        const command = ["python3", localPath("scripts/plugin-host.py"), "launcher-" + kind,
            "--dir", pluginsDir + "/" + plugin.slug, "--query", query].concat(args);
        if (plugin.settings) command.push("--settings", JSON.stringify(plugin.settings));
        const process = runner.createObject(root, { command: command, pluginId: id, kind: kind, callback: callback });
        if (kind === "query") queries[id] = process;
        process.running = true;
    }

    Component {
        id: runner
        Process {
            id: process
            required property string pluginId
            required property string kind
            required property var callback
            property bool cancelled: false
            stdout: StdioCollector { id: output }
            stderr: StdioCollector { id: errorOutput }
            onExited: code => {
                if (root.queries[pluginId] === process) delete root.queries[pluginId];
                if (!cancelled) {
                    let result;
                    try {
                        result = code === 0 ? JSON.parse(output.text) : { ok: false, error: errorOutput.text.trim().replace(/^error: /, "") || "failed" };
                        if (code === 0 && kind === "query") result.ok = true;
                    } catch (_) { result = { ok: false, error: "invalid response" }; }
                    callback(result);
                }
                process.destroy();
            }
        }
    }
}
