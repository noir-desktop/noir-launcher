import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "./noir-ui/qml" as NoirUi
import "lib/config.js" as Config
import "lib/search.js" as Search
import "lib/usage.js" as Usage
import "lib/exec.js" as Exec
import "lib/calc.js" as Calc
import "lib/scripts.js" as Scripts
import "lib/emojis.js" as Emojis

Scope {
    id: root

    property var shellTheme: null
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
    property var usage: Usage.parse("")
    property string focusedOutput: ""
    property bool opened: false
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
    readonly property var catalog: categories.concat(scripts, [settingsItem], apps)
    readonly property var results: buildResults()

    function buildResults() {
        const text = query.trim();
        if (inlineScript) return inlineOutput ? [{ id: "copy", kind: "copy", title: inlineOutput, payload: inlineOutput }] : [];
        if (text.startsWith(":")) return Emojis.search(text, config.window.max_results, usage);
        let items = catalog;
        if (category) items = category === "Apps" ? apps : scripts.filter(item => item.category.toLowerCase() === category.toLowerCase());
        else if (mode === "Applications") items = apps;
        else if (mode === "Scripts") items = scripts;
        if (!text) return category || mode !== "All" ? items : browse ? categories : [];
        const calc = category ? null : Calc.evaluate(text);
        const ranked = Search.rank(text, items, config.window.max_results - (calc === null ? 0 : 1), usage);
        return calc === null ? ranked : [{ id: "calc", kind: "calc", title: calc, subtitle: text, payload: calc }].concat(ranked);
    }

    function setMode(next) {
        mode = next === mode ? "All" : next;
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
        if (changed || !scripts.length) scanScripts();
        for (const warning of parsed.warnings) console.warn("noir-launcher: " + warning);
    }

    function show() {
        query = "";
        browse = false;
        mode = "All";
        category = "";
        inlineScript = null;
        inlineOutput = "";
        selected = 0;
        hadFocus = false;
        opened = true;
        input.forceActiveFocus();
    }

    function hide() {
        opened = false;
        inlineGeneration++;
        inlineTimer.stop();
        inlineProcess.running = false;
    }

    function openScript(name) {
        const item = scripts.find(item => item.title.toLowerCase() === name.toLowerCase() && item.payload.output);
        if (!item) return;
        show();
        inlineScript = item;
        inlineTimer.restart();
    }

    onQueryChanged: {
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
            inlineProcess.command = ["sh", root.localPath("scripts/inline-script"),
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

    function toggle() { if (opened) hide(); else show(); }
    function activate() {
        const item = results[selected];
        if (!item) return;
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
        visible: root.opened
        screen: Quickshell.screens.find(screen => screen.name === root.focusedOutput) || Quickshell.screens[0] || null
        anchors.top: true
        margins.top: root.config.window.top_margin
        margins.left: Math.max(0, root.config.window.offset_x * 2)
        margins.right: Math.max(0, -root.config.window.offset_x * 2)
        implicitWidth: root.config.window.width
        implicitHeight: 54 + (root.results.length ? 8 + resultsColumn.implicitHeight : 0)
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.namespace: "noir-launcher"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand

        onVisibleChanged: if (visible) input.forceActiveFocus()
        Connections {
            target: window.contentItem.Window.window
            function onActiveChanged() {
                if (window.contentItem.Window.window.active) root.hadFocus = true;
                else if (root.hadFocus) root.hide();
            }
        }

        Column {
            anchors.fill: parent
            spacing: 8

            Row {
                width: parent.width
                height: 54
                spacing: 8

                Rectangle {
                width: parent.width - 4 * 54 - 4 * parent.spacing
                height: 54
                radius: 27
                color: root.theme.background
                border.color: root.theme.primary
                border.width: 1

                TextInput {
                    id: input
                    anchors.fill: parent
                    anchors.leftMargin: 20
                    anchors.rightMargin: 20
                    verticalAlignment: TextInput.AlignVCenter
                    color: root.theme.foreground
                    selectionColor: root.theme.primary
                    font.family: root.config.theme.fonts.sans
                    font.pixelSize: 18
                    text: root.query
                    Accessible.name: "Search applications"
                    onTextEdited: { root.query = text; root.selected = 0; }
                    Keys.onEscapePressed: root.hide()
                    Keys.onTabPressed: root.setMode(root.mode === "All" ? "Applications" : root.mode === "Applications" ? "Scripts" : "All")
                    Keys.onBackPressed: if (!root.query && root.category) { root.category = ""; root.selected = 0; }
                    Keys.onPressed: event => {
                        if (event.key === Qt.Key_Backspace && !root.query && root.category) {
                            root.category = "";
                            root.selected = 0;
                            event.accepted = true;
                        }
                    }
                    Keys.onDownPressed: {
                        if (!root.browse && !root.query) root.browse = true;
                        else root.selected = Math.min(root.results.length - 1, root.selected + 1);
                    }
                    Keys.onUpPressed: root.selected = Math.max(0, root.selected - 1)
                    Keys.onReturnPressed: root.activate()
                    Keys.onEnterPressed: root.activate()
                }
                }

                Repeater {
                    model: [
                        { name: "Applications", icon: "layout-grid", available: true },
                        { name: "Files", icon: "folder", available: false },
                        { name: "Scripts", icon: "terminal", available: true },
                        { name: "Clipboard", icon: "clipboard", available: false }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        width: 54
                        height: 54
                        radius: 27
                        opacity: modelData.available ? 1 : 0.35
                        color: root.mode === modelData.name ? root.theme.elevated : root.theme.background
                        border.color: root.mode === modelData.name ? root.theme.primary : root.theme.border
                        Accessible.name: modelData.name
                        Accessible.role: Accessible.Button
                        Accessible.ignored: !modelData.available
                        NoirUi.Icon {
                            anchors.centerIn: parent
                            width: 22
                            height: 22
                            name: parent.modelData.icon
                            tint: root.theme.foreground
                        }
                        TapHandler { enabled: modelData.available; onTapped: root.setMode(modelData.name) }
                        HoverHandler { enabled: modelData.available; cursorShape: Qt.PointingHandCursor }
                    }
                }
            }

            Column {
                id: resultsColumn
                width: parent.width
                Repeater {
                    model: root.results
                    Rectangle {
                        required property var modelData
                        required property int index
                        width: resultsColumn.width
                        height: 42 + (index === 0 && root.mode === "All" && root.query.trim() ? 16 : 0)
                        radius: root.config.theme.radius
                        color: root.selected === index ? root.theme.elevated : root.theme.surface
                        Accessible.name: modelData.title
                        Accessible.role: Accessible.Button
                        Text {
                            visible: index === 0 && root.mode === "All" && root.query.trim() !== ""
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.leftMargin: 16
                            color: root.theme.mutedForeground
                            font.pixelSize: 11
                            text: "TOP HIT"
                        }
                        Text {
                            anchors.fill: parent
                            anchors.topMargin: index === 0 && root.mode === "All" && root.query.trim() ? 16 : 0
                            anchors.leftMargin: 16
                            anchors.rightMargin: 16
                            verticalAlignment: Text.AlignVCenter
                            color: root.theme.foreground
                            text: modelData.kind === "emoji" ? modelData.payload + "  " + modelData.title : modelData.title
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                        }
                        TapHandler { onTapped: { root.selected = index; root.activate(); } }
                        HoverHandler { cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) root.selected = index }
                    }
                }
            }
        }
    }
}
