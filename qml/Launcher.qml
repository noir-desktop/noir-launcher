import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "./noir-ui/qml" as NoirUi
import "lib/config.js" as Config
import "lib/usage.js" as Usage
import "lib/exec.js" as Exec
import "lib/results.js" as Results
import "lib/scripts.js" as Scripts
import "lib/emojis.js" as Emojis
import "lib/providers.js" as Providers
import "lib/dmenu.js" as Dmenu

Scope {
    id: root

    property string dmenuId: ""
    property var dmenuEntries: []
    property var dmenuOptions: ({})
    readonly property string runtimeDir: Quickshell.env("XDG_RUNTIME_DIR") + "/noir-launcher"

    function startDmenu(id) {
        if (!/^request\.[a-zA-Z0-9]{8}$/.test(id) || !Quickshell.env("XDG_RUNTIME_DIR")) return;
        if (dmenuId) finishDmenu(false, "");
        show();
        dmenuId = id;
        dmenuInput.path = runtimeDir + "/" + id + ".in";
        dmenuConfig.path = runtimeDir + "/" + id + ".json";
        try {
            dmenuOptions = JSON.parse(dmenuConfig.text());
            dmenuEntries = Dmenu.parse(dmenuInput.text());
        } catch (_) {
            finishDmenu(false, "");
            return;
        }
        if (dmenuOptions.autopick === true && dmenuEntries.length) finishDmenu(true, dmenuEntries[0].text);
    }

    function finishDmenu(ok, text) {
        if (!dmenuId) return;
        const path = runtimeDir + "/" + dmenuId + ".out";
        dmenuId = "";
        dmenuEntries = [];
        const writer = dmenuWriter.createObject(root, { command: ["timeout", "15s", "tee", path], response: ok ? "OK\n" + text + "\n" : "CANCEL\n" });
        writer.running = true;
        hide();
    }

    function deleteDmenu() {
        const row = results[selected];
        if (!row || typeof dmenuOptions.on_delete !== "string" || !dmenuOptions.on_delete || dmenuDelete.running) return;
        dmenuDelete.targetRow = row.payload;
        dmenuDelete.requestId = dmenuId;
        dmenuDelete.command = ["sh", "-c", dmenuOptions.on_delete + ' "$1"', "noir-launcher", row.payload.text];
        dmenuDelete.running = true;
    }

    FileView { id: dmenuInput; blockAllReads: true; printErrors: false }
    FileView { id: dmenuConfig; blockAllReads: true; printErrors: false }
    Component {
        id: dmenuWriter
        Process {
            required property string response
            stdinEnabled: true
            onStarted: { write(response); stdinEnabled = false; }
            stdout: StdioCollector {}
            onExited: destroy()
        }
    }
    Process {
        id: dmenuDelete
        property var targetRow: null
        property string requestId: ""
        onExited: code => {
            if (code === 0 && requestId === root.dmenuId) {
                const index = root.dmenuEntries.indexOf(targetRow);
                if (index >= 0) {
                    const next = root.dmenuEntries.slice();
                    next.splice(index, 1);
                    root.dmenuEntries = next;
                    root.selected = Math.max(0, Math.min(root.selected, root.results.length - 1));
                }
            }
        }
    }

    property var shellTheme: null
    property bool embedded: false
    property var shellPluginHost: null
    readonly property var providerHost: embedded ? shellPluginHost : standaloneHost
    readonly property var launcherPlugins: providerHost ? providerHost.launcherPlugins : []
    property string pluginMode: ""
    property var providerResults: ({})
    property int providerGeneration: 0
    readonly property var providerRows: launcherPlugins.map(plugin => Providers.topLevel(plugin))
    readonly property var visibleChips: dmenuId ? [] : Providers.chips(launcherPlugins)
    readonly property string activeChip: Providers.activeChip(mode, pluginMode, !!inlineScript)

    ProviderHost {
        id: standaloneHost
        active: !root.embedded
        configDir: (Config.absolute(Quickshell.env("XDG_CONFIG_HOME")) ? Quickshell.env("XDG_CONFIG_HOME") : root.home + "/.config") + "/noir-shell"
    }

    function refreshProviders() {
        providerGeneration++;
        providerResults = {};
        providerTimer.stop();
        if (opened && !dmenuId && (pluginMode || (mode === "All" && !category && !inlineScript && query.trim().length >= 2 && !query.startsWith(":"))))
            providerTimer.restart();
    }

    onLauncherPluginsChanged: {
        if (pluginMode && !launcherPlugins.some(plugin => plugin.id === pluginMode)) {
            pluginMode = "";
            selected = 0;
        }
        refreshProviders();
    }
    onPluginModeChanged: refreshProviders()
    onModeChanged: refreshProviders()
    onCategoryChanged: refreshProviders()

    Timer {
        id: providerTimer
        interval: 150
        onTriggered: {
            if (!root.providerHost) return;
            const generation = root.providerGeneration;
            const plugins = root.pluginMode ? root.launcherPlugins.filter(plugin => plugin.id === root.pluginMode) : root.launcherPlugins;
            for (const plugin of plugins) {
                root.providerHost.queryLauncher(plugin.id, root.query, root.pluginMode ? root.config.window.max_results : 5, response => {
                    if (generation !== root.providerGeneration || !root.opened) return;
                    const next = Object.assign({}, root.providerResults);
                    next[plugin.id] = Providers.rows(plugin, response);
                    root.providerResults = next;
                });
            }
        }
    }

    function openPlugin(id) {
        if (!launcherPlugins.some(plugin => plugin.id === id)) return;
        show();
        pluginMode = id;
        refreshProviders();
    }

    function activateProvider(item, destructive) {
        const action = Providers.action(item.payload, destructive);
        if (!action || !providerHost) return;
        const generation = providerGeneration;
        providerHost.activateLauncher(item.pluginId, item.payload.id, action, query, response => {
            if (generation !== providerGeneration || !opened) return;
            if (response.ok && response.close !== false) hide();
            else if (response.ok) refreshProviders();
            else {
                const plugin = launcherPlugins.find(plugin => plugin.id === item.pluginId);
                const next = Object.assign({}, providerResults);
                next[item.pluginId] = Providers.rows(plugin, response);
                providerResults = next;
            }
        });
    }
    readonly property string home: Quickshell.env("HOME")
    readonly property string configDir: (Config.absolute(Quickshell.env("XDG_CONFIG_HOME")) ? Quickshell.env("XDG_CONFIG_HOME") : home + "/.config") + "/noir-launcher"
    readonly property string stateDir: (Config.absolute(Quickshell.env("XDG_STATE_HOME")) ? Quickshell.env("XDG_STATE_HOME") : home + "/.local/state") + "/noir-launcher"
    readonly property var defaultTheme: ({
        background: NoirUi.Theme.background, surface: NoirUi.Theme.surface,
        elevated: NoirUi.Theme.elevated, border: NoirUi.Theme.border,
        foreground: NoirUi.Theme.foreground, mutedForeground: NoirUi.Theme.mutedForeground,
        primary: NoirUi.Theme.primary
    })
    property var config: Config.parse("", home, {}, defaultTheme).value
    readonly property var theme: shellTheme || config.theme
    readonly property var fonts: embedded ? ({ sans: "Inter", mono: "JetBrains Mono" }) : config.theme.fonts
    property var usage: Usage.parse("")
    property string focusedOutput: ""
    property bool opened: false
    property bool presented: false
    property bool framePending: false
    readonly property var panelMotion: embedded && shellPluginHost ? shellPluginHost.launcherMotion : NoirUi.Motion
    readonly property int motionDuration: panelMotion.duration(panelMotion.fadeMs, "panel")
    readonly property real motionDistance: panelMotion.speed("panel") === 0 ? 0 : panelMotion.riseDistance
    property bool browse: false
    property bool hadFocus: false
    property int selected: 0
    property string query: ""
    property string mode: "All"
    property string category: ""
    property var scripts: []
    property var inlineScript: null
    property string inlineOutput: ""
    property int inlineGeneration: 0
    readonly property var settingsItem: ({ id: "settings", kind: "settings", title: "Settings", subtitle: "Open config.json in the default editor", keywords: ["settings", "config", "config.json", "theme", "preferences"], icon: "settings" })
    readonly property var categories: [
        { title: "Apps", subtitle: "Installed applications" },
        { title: "Scripts", subtitle: "Scripts from ~/.dotfiles" },
        { title: "Install", subtitle: "Install programs and packages" },
        { title: "System", subtitle: "Maintenance, backup and cleanup" }
    ].map(item => ({ id: "submenu:" + item.title, kind: "submenu", title: item.title,
        subtitle: item.subtitle, category: item.title, keywords: [item.title.toLowerCase(), "menu"], icon: "folder" }))
    readonly property var apps: DesktopEntries.applications.values.filter(entry => !entry.noDisplay && entry.command.length).map(entry => ({
        id: "app:" + entry.execString, title: entry.name, subtitle: entry.genericName || entry.comment,
        keywords: Array.from(entry.keywords), icon: entry.icon, kind: "app", payload: entry
    })).sort((a, b) => a.title.localeCompare(b.title))
    readonly property var catalog: categories.concat(providerRows, scripts, [settingsItem], apps)
    readonly property bool topHit: mode === "All" && query.trim() !== "" && !category && !inlineScript && !pluginMode && !dmenuId
    readonly property var resultPresentation: Results.group(buildResults(), topHit, !!dmenuId || !!pluginMode)
    readonly property var results: resultPresentation.items
    readonly property bool showEmptyResults: !dmenuId && !results.length &&
        (inlineScript ? !!query.trim() && !inlineTimer.running && !inlineProcess.running :
            pluginMode ? providerResults[pluginMode] !== undefined : mode !== "All" || !!category || browse || query.trim() !== "")
    readonly property bool panelVisible: results.length > 0 || showEmptyResults
    readonly property string searchBadge: {
        if (dmenuId) return dmenuOptions.prompt || "";
        if (inlineScript) return inlineScript.title;
        if (pluginMode) {
            const plugin = launcherPlugins.find(item => item.id === pluginMode);
            return plugin ? plugin.name : "";
        }
        return category;
    }
    onResultsChanged: selected = Math.max(0, Math.min(selected, results.length - 1))

    function buildResults() {
        const text = query.trim();
        if (dmenuId) return Dmenu.rank(query, dmenuEntries).map((entry, index) => ({
            id: "dmenu:" + index, kind: "dmenu", title: entry.text, icon: entry.icon, payload: entry
        }));
        if (pluginMode) return providerResults[pluginMode] || [];
        if (inlineScript) {
            const copy = Results.copyItem(inlineOutput);
            return copy ? [copy] : [];
        }
        if (text.startsWith(":")) return Emojis.search(text, config.window.max_results, usage);
        let output = Results.build(mode, query, {
            catalog: catalog, apps: apps, scripts: scripts, categories: categories, providers: providerRows
        }, config.window.max_results, usage, category, browse);
        if (mode === "All" && !category && text.length >= 2) {
            for (const plugin of launcherPlugins) {
                const group = providerResults[plugin.id];
                if (group && group.length) output = output.concat(group.slice(0, 5));
            }
        }
        return output;
    }

    function setMode(next) {
        const selection = Providers.chipSelection(visibleChips, activeChip, next);
        if (!selection) return;
        if (inlineScript) {
            inlineGeneration++;
            inlineTimer.stop();
            inlineProcess.running = false;
            inlineScript = null;
            inlineOutput = "";
        }
        mode = selection.mode;
        pluginMode = selection.pluginMode;
        category = "";
        browse = false;
        selected = 0;
        input.forceActiveFocus();
    }

    function scanScripts() {
        if (scanner.running) scanner.running = false;
        scanner.command = ["sh", localPath("scripts/scan-scripts")].concat(config.script_dirs);
        scanner.running = true;
    }

    function localPath(path) {
        return decodeURIComponent(Qt.resolvedUrl(path).toString().replace(/^file:\/\//, ""));
    }

    Process {
        id: scanner
        stdout: StdioCollector { id: scanOutput }
        onExited: code => {
            if (code !== 0) return;
            const fields = scanOutput.text.split("\0");
            let items = [];
            for (let i = 0; i + 1 < fields.length; i += 2) {
                const script = Scripts.parse(fields[i], fields[i + 1]);
                if (script) items.push({ id: "script:" + script.path, kind: "script", title: script.title,
                    subtitle: script.description, category: script.category, keywords: script.keywords,
                    icon: "terminal", payload: script });
            }
            root.scripts = items.sort((a, b) => a.title.localeCompare(b.title));
        }
    }

    function reloadConfig() {
        const parsed = Config.parse(configFile.text(), home, {
            TERMINAL: Quickshell.env("TERMINAL"), NOIR_LAUNCHER_SCRIPT_DIRS: Quickshell.env("NOIR_LAUNCHER_SCRIPT_DIRS")
        }, defaultTheme);
        const changed = JSON.stringify(config.script_dirs) !== JSON.stringify(parsed.value.script_dirs);
        config = parsed.value;
        if (!embedded) NoirUi.Motion.configure(config.motion);
        if (changed || !scripts.length) scanScripts();
        for (const warning of parsed.warnings) console.warn("noir-launcher: " + warning);
    }

    function show() {
        query = "";
        browse = false;
        mode = "All";
        category = "";
        inlineScript = null;
        pluginMode = "";
        inlineOutput = "";
        selected = 0;
        hadFocus = false;
        framePending = true;
        presented = true;
        opened = true;
        closeTimer.stop();
        input.forceActiveFocus();
    }

    function hide() {
        if (dmenuId) { finishDmenu(false, ""); return; }
        opened = false;
        refreshProviders();
        if (motionDuration === 0) presented = false;
        else closeTimer.restart();
        inlineGeneration++;
        inlineTimer.stop();
        inlineProcess.running = false;
    }

    function openScript(name) {
        const item = scripts.find(item => item.title.toLowerCase() === name.toLowerCase() && item.payload.output);
        if (!item) {
            const plugin = launcherPlugins.find(plugin => plugin.name.toLowerCase() === name.toLowerCase());
            if (plugin) openPlugin(plugin.id);
            return;
        }
        show();
        inlineScript = item;
        inlineTimer.restart();
    }

    onQueryChanged: {
        refreshProviders();
        if (!inlineScript) return;
        inlineOutput = "";
        inlineGeneration++;
        inlineProcess.running = false;
        inlineTimer.restart();
    }

    Timer {
        id: inlineTimer
        interval: 300
        onTriggered: {
            if (inlineProcess.running) { restart(); return; }
            if (!root.inlineScript || !root.opened) return;
            inlineProcess.generation = root.inlineGeneration;
            inlineProcess.command = ["python3", root.localPath("scripts/inline-script"),
                root.inlineScript.payload.path, root.query].concat(root.config.script_dirs);
            inlineProcess.running = true;
        }
    }

    Process {
        id: inlineProcess
        property int generation: -1
        stdout: StdioCollector { id: inlineStdout }
        onExited: code => {
            if (code === 0 && generation === root.inlineGeneration && root.opened) {
                root.inlineOutput = inlineStdout.text.slice(0, 65536).split(/\r?\n/).map(line => line.trim()).filter(Boolean).join("\n");
            }
        }
    }

    Timer {
        id: closeTimer
        interval: Math.min(100, root.motionDuration)
        onTriggered: root.presented = false
    }

    function toggle() { if (opened) hide(); else show(); }
    function activate() {
        const item = results[selected];
        if (dmenuId) {
            finishDmenu(true, item ? item.payload.text : query);
            return;
        }
        if (!item) return;
        if (item.kind === "plugin") { openPlugin(item.payload); return; }
        if (item.kind === "plugin-result") { activateProvider(item, false); return; }
        if (item.kind === "plugin-error") return;
        if (item.kind === "submenu") {
            category = item.category;
            query = "";
            selected = 0;
            return;
        }
        if (item.kind === "settings") {
            const defaults = Config.parse("", home, {}, defaultTheme).value;
            const colors = defaults.theme;
            const file = { window: defaults.window, terminal: defaults.terminal, script_dirs: defaults.script_dirs,
                theme: { colors: { background: String(colors.background), surface: String(colors.surface),
                    selected: String(colors.elevated), border: String(colors.border), foreground: String(colors.foreground),
                    muted: String(colors.mutedForeground), accent: String(colors.primary) }, fonts: colors.fonts, radius: colors.radius } };
            Quickshell.execDetached(["sh", localPath("scripts/open-config"), configDir + "/config.json", JSON.stringify(file, null, 2)]);
            hide();
            return;
        }
        if (item.kind === "script" && item.payload.output) {
            openScript(item.title);
            return;
        }
        if (item.kind === "calc" || item.kind === "copy" || item.kind === "emoji") {
            if (item.kind === "emoji") {
                Usage.record(usage, item.id);
                usage = Object.assign({}, usage);
                usageWriter.createObject(root, { key: item.id }).running = true;
            }
            Quickshell.execDetached(["wl-copy", "--", item.payload]);
            hide();
            return;
        }
        let command = item.kind === "script"
            ? ["setsid", "sh", localPath("scripts/run-script"), item.payload.path].concat(config.script_dirs)
            : Exec.appCommand(item.payload, config.terminal);
        if (item.kind === "script" && item.payload.terminal) command = ["setsid", config.terminal, "-e"].concat(command.slice(1));
        if (!command.length) return;
        Quickshell.execDetached({ command: command, workingDirectory: item.payload.workingDirectory || "" });
        Usage.record(usage, item.id);
        usage = Object.assign({}, usage);
        usageWriter.createObject(root, { key: item.id }).running = true;
        hide();
    }

    Component {
        id: usageWriter
        Process {
            required property string key
            command: ["python3", root.localPath("scripts/record-usage.py"), root.stateDir + "/usage.tsv", key]
            onExited: destroy()
        }
    }

    FileView {
        id: configFile
        path: root.configDir + "/config.json"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: root.reloadConfig()
        onLoadFailed: root.reloadConfig()
    }
    FileView {
        id: usageFile
        path: root.stateDir + "/usage.tsv"
        watchChanges: true
        printErrors: false
        onFileChanged: reload()
        onLoaded: root.usage = Usage.parse(text())
    }

    IpcHandler {
        target: "launcher"
        function toggle(): void { root.toggle(); }
        function show(): void { root.show(); }
        function hide(): void { root.hide(); }
        function emoji(): void { root.show(); root.query = ":"; }
        function script(name: string): void { root.openScript(name); }
        function openPlugin(id: string): void { root.openPlugin(id); }
        function dmenu(id: string): void { root.startDmenu(id); }
        function status(): string { return root.opened ? "visible" : "hidden"; }
    }

    Process {
        running: true
        command: ["umbriel", "subscribe", "outputs"]
        stdout: SplitParser {
            onRead: line => {
                try {
                    const snapshot = JSON.parse(line);
                    if (snapshot.event !== "outputs" || !Array.isArray(snapshot.data)) return;
                    const focused = snapshot.data.find(output => output && output.focused === true);
                    root.focusedOutput = focused && typeof focused.name === "string" ? focused.name : "";
                } catch (_) {}
            }
        }
    }

    PanelWindow {
        id: window
        visible: root.presented
        screen: Quickshell.screens.find(screen => screen.name === root.focusedOutput) || Quickshell.screens[0] || null
        anchors.top: true
        margins.top: root.config.window.top_margin
        margins.left: Math.max(0, root.config.window.offset_x * 2)
        margins.right: Math.max(0, -root.config.window.offset_x * 2)
        implicitWidth: root.config.window.width
        implicitHeight: 54 + root.motionDistance + (root.panelVisible ? 12 + resultPanel.height : 0)
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "noir-launcher"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand

        onVisibleChanged: if (visible) input.forceActiveFocus()
        Connections {
            target: window.contentItem.Window.window
            function onFrameSwapped() {
                if (root.opened && root.framePending && outerColumn.opacity > 0.05) {
                    root.framePending = false;
                    if (Quickshell.env("NOIR_LAUNCHER_LOG") === "1") console.log("visible " + Date.now());
                }
            }
            function onActiveChanged() {
                if (window.contentItem.Window.window.active) root.hadFocus = true;
                else if (root.hadFocus) root.hide();
            }
        }

        Column {
            id: outerColumn
            width: parent.width
            y: root.opened ? 0 : root.motionDistance
            opacity: root.opened ? 1 : root.presented ? 0 : 0.15
            spacing: 12
            Behavior on y {
                NumberAnimation { duration: root.opened ? root.motionDuration : Math.min(100, root.motionDuration); easing.type: Easing.OutCubic }
            }
            Behavior on opacity {
                enabled: root.presented
                NumberAnimation { duration: root.opened ? root.motionDuration : Math.min(100, root.motionDuration); easing.type: Easing.OutCubic }
            }

            Rectangle {
                id: searchBar
                width: parent.width
                height: 54
                radius: NoirUi.Tokens.radiusPill
                color: root.theme.surface
                border.color: root.theme.primary
                border.width: input.activeFocus && input.Window.window && input.Window.window.active ? 1 : 0

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 20
                    anchors.rightMargin: 10
                    spacing: 12

                    NoirUi.Icon {
                        Layout.preferredWidth: 20
                        Layout.preferredHeight: 20
                        name: "search"
                        tint: root.theme.mutedForeground
                    }

                    Rectangle {
                        visible: root.searchBadge !== ""
                        Layout.preferredWidth: Math.min(badgeLabel.implicitWidth + 16, searchBar.width * 0.25)
                        Layout.preferredHeight: badgeLabel.implicitHeight + 4
                        radius: Math.max(0, (root.embedded ? 8 : root.config.theme.radius) - 2)
                        color: Qt.alpha(root.theme.primary, 0.15)
                        Text {
                            id: badgeLabel
                            anchors.fill: parent
                            anchors.leftMargin: 8
                            anchors.rightMargin: 8
                            verticalAlignment: Text.AlignVCenter
                            text: root.searchBadge
                            color: root.theme.primary
                            font.family: root.fonts.sans
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                        }
                    }

                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Text {
                            anchors.left: input.left
                            anchors.leftMargin: 0
                            anchors.right: input.right
                            anchors.rightMargin: 4
                            anchors.verticalCenter: parent.verticalCenter
                            visible: input.text.length === 0
                            text: root.dmenuId ? (root.dmenuOptions.placeholder || "Search") : root.pluginMode === "local.clipboard" ? "Search clipboard history" : (root.inlineScript ? "Type text" : "Search applications or calculate…")
                            color: root.theme.mutedForeground
                            font.family: root.fonts.sans
                            font.pixelSize: 16
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                        }
                        TextInput {
                            id: input
                            anchors.fill: parent
                            anchors.leftMargin: 0
                            anchors.rightMargin: 4
                            verticalAlignment: TextInput.AlignVCenter
                            color: root.theme.foreground
                            selectionColor: root.theme.primary
                            selectedTextColor: root.theme.background
                            font.family: root.fonts.sans
                            font.pixelSize: 16
                            font.weight: Font.Normal
                            text: root.query
                            maximumLength: root.dmenuId ? 32768 : 200
                            Accessible.name: root.dmenuId ? (root.dmenuOptions.placeholder || root.dmenuOptions.prompt || "Search candidates") : root.pluginMode === "local.clipboard" ? "Search clipboard history" : "Search applications"
                            onTextEdited: { root.query = text; root.selected = 0; }
                            Keys.onEscapePressed: root.hide()
                            Keys.onTabPressed: if (!root.dmenuId) root.setMode(Providers.nextChip(root.visibleChips, root.activeChip))
                            Keys.onBacktabPressed: if (!root.dmenuId) {
                                const modes = ["All"].concat(root.visibleChips.map(chip => chip.name));
                                root.setMode(modes[(modes.indexOf(root.activeChip) + modes.length - 1) % modes.length]);
                            }
                            Keys.onBackPressed: if (!root.query && root.category) { root.category = ""; root.selected = 0; }
                            Keys.onPressed: event => {
                                if (event.key === Qt.Key_Delete && root.dmenuId) {
                                    root.deleteDmenu();
                                    event.accepted = true;
                                } else if (event.key === Qt.Key_Delete && root.results[root.selected] && root.results[root.selected].kind === "plugin-result") {
                                    root.activateProvider(root.results[root.selected], true);
                                    event.accepted = true;
                                } else if (event.key === Qt.Key_Backspace && !root.query && root.pluginMode) {
                                    root.pluginMode = "";
                                    root.selected = 0;
                                    event.accepted = true;
                                } else if (event.key === Qt.Key_Backspace && !root.query && root.category) {
                                    root.category = "";
                                    root.selected = 0;
                                    event.accepted = true;
                                } else if (event.key === Qt.Key_Backspace && !root.query && root.inlineScript) {
                                    root.setMode("All");
                                    event.accepted = true;
                                }
                            }
                            Keys.onDownPressed: {
                                if (root.mode === "All" && !root.pluginMode && !root.inlineScript && !root.category && !root.dmenuId && !root.browse && !root.query.trim()) root.browse = true;
                                else root.selected = Math.max(0, Math.min(root.results.length - 1, root.selected + 1));
                            }
                            Keys.onUpPressed: root.selected = Math.max(0, root.selected - 1)
                            Keys.onReturnPressed: root.activate()
                            Keys.onEnterPressed: root.activate()
                        }
                    }

                    Row {
                        visible: root.visibleChips.length > 0
                        Layout.alignment: Qt.AlignVCenter
                        spacing: 6
                        Repeater {
                            model: root.visibleChips
                            delegate: NoirUi.Button {
                                required property var modelData
                                label: modelData.name
                                iconName: modelData.icon === "terminal" ? "zap" : modelData.icon
                                variant: root.activeChip === modelData.name ? "selected" : "default"
                                focusPolicy: Qt.NoFocus
                                accessibleName: modelData.name
                                onClicked: root.setMode(modelData.name)
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: resultPanel
                visible: root.panelVisible
                width: parent.width
                readonly property real maxPanelHeight: Math.max(70, window.screen ? window.screen.height - root.config.window.top_margin - 90 : 450)
                height: panelContent.implicitHeight + 12
                radius: NoirUi.Tokens.radiusFrame
                color: root.theme.surface

                Column {
                    id: panelContent
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    anchors.topMargin: 8
                    spacing: 8

                    Rectangle {
                        id: inlineBlock
                        visible: !!root.inlineScript && root.inlineOutput !== ""
                        width: parent.width
                        height: visible ? Math.min(280, inlineText.implicitHeight + 24, Math.max(0, resultPanel.maxPanelHeight - 100)) : 0
                        radius: root.embedded ? 8 : root.config.theme.radius
                        color: root.theme.background
                        border.color: root.theme.border

                        Flickable {
                            id: inlineScroll
                            anchors.fill: parent
                            contentHeight: inlineText.implicitHeight + 24
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            Text {
                                id: inlineText
                                x: 16
                                y: 12
                                width: Math.max(0, inlineScroll.width - 32)
                                text: root.inlineOutput
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: root.theme.foreground
                                font.family: root.fonts.mono
                                font.pixelSize: 14
                                lineHeight: 1.57
                            }
                        }
                    }

                    Flickable {
                        id: scrolling
                        visible: root.results.length > 0
                        width: parent.width
                        height: visible ? Math.min(360, resultsColumn.implicitHeight, Math.max(44, resultPanel.maxPanelHeight - 12 - (inlineBlock.visible ? inlineBlock.height + panelContent.spacing : 0))) : 0
                        contentHeight: resultsColumn.implicitHeight
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds

                        Column {
                            id: resultsColumn
                            width: scrolling.width
                            spacing: 2

                            Repeater {
                                model: root.results
                                Column {
                                    id: resultDelegate
                                    required property var modelData
                                    required property int index
                                    width: resultsColumn.width
                                    spacing: 2
                                    Text {
                                        width: parent.width
                                        visible: text !== ""
                                        text: root.resultPresentation.headers[resultDelegate.index] || ""
                                        leftPadding: 12
                                        topPadding: 9
                                        bottomPadding: 5
                                        color: root.theme.faintForeground || NoirUi.Theme.faintForeground
                                        font.family: root.fonts.sans
                                        font.pixelSize: 11
                                        font.weight: Font.DemiBold
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                    }
                                    ResultRow {
                                        width: resultDelegate.width
                                        theme: root.theme
                                        item: resultDelegate.modelData
                                        appIconSource: item.kind === "app" ? Quickshell.iconPath(item.icon || "application-x-executable", true) : ""
                                        fontFamily: root.fonts.sans
                                        monoFamily: root.fonts.mono
                                        selected: root.selected === resultDelegate.index
                                        onActivated: { root.selected = resultDelegate.index; root.activate(); }
                                        onHovered: root.selected = resultDelegate.index
                                        onSelectedChanged: if (selected) {
                                            if (resultDelegate.y < scrolling.contentY) scrolling.contentY = resultDelegate.y;
                                            else if (resultDelegate.y + resultDelegate.height > scrolling.contentY + scrolling.height)
                                                scrolling.contentY = resultDelegate.y + resultDelegate.height - scrolling.height;
                                        }
                                    }
                                }
                            }
                        }
                    }

                    Item {
                        visible: root.showEmptyResults
                        width: parent.width
                        height: visible ? 84 : 0
                        Row {
                            anchors.centerIn: parent
                            spacing: 8
                            NoirUi.Icon {
                                width: 20
                                height: 20
                                anchors.verticalCenter: parent.verticalCenter
                                name: "search"
                                tint: root.theme.mutedForeground
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.min(implicitWidth, panelContent.width - 48)
                                text: root.query.trim() ? "No results for " + root.query.trim() : "No results"
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: root.theme.foreground
                                font.family: root.fonts.sans
                                font.pixelSize: 20
                                font.weight: Font.DemiBold
                            }
                        }
                    }
                }
            }
        }
    }
}
