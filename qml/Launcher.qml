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
    readonly property var catalog: DesktopEntries.applications.values.filter(entry => !entry.noDisplay && entry.command.length).map(entry => ({
        id: "app:" + entry.execString, title: entry.name, subtitle: entry.genericName || entry.comment,
        keywords: Array.from(entry.keywords), icon: entry.icon, kind: "app", payload: entry
    })).sort((a, b) => a.title.localeCompare(b.title))
    readonly property var results: query.trim() || browse ? Search.rank(query, catalog, config.window.max_results, usage) : []

    function reloadConfig() {
        const parsed = Config.parse(configFile.text(), home, {
            TERMINAL: Quickshell.env("TERMINAL"), NOIR_LAUNCHER_SCRIPT_DIRS: Quickshell.env("NOIR_LAUNCHER_SCRIPT_DIRS")
        }, defaultTheme);
        config = parsed.value;
        for (const warning of parsed.warnings) console.warn("noir-launcher: " + warning);
    }

    function show() {
        query = "";
        browse = false;
        selected = 0;
        hadFocus = false;
        opened = true;
        input.forceActiveFocus();
    }

    function hide() { opened = false; }
    function toggle() { if (opened) hide(); else show(); }
    function activate() {
        const item = results[selected];
        if (!item) return;
        const command = Exec.appCommand(item.payload, config.terminal);
        if (!command.length) return;
        Quickshell.execDetached({ command: command, workingDirectory: item.payload.workingDirectory });
        Usage.record(usage, item.id);
        usage = Object.assign({}, usage);
        usageWriter.createObject(root, { key: item.id }).running = true;
        hide();
    }

    Component {
        id: usageWriter
        Process {
            required property string key
            command: ["python3", Qt.resolvedUrl("scripts/record-usage.py").toString().replace(/^file:\/\//, ""), root.stateDir + "/usage.tsv", key]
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

            Rectangle {
                width: parent.width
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
                    Keys.onDownPressed: {
                        if (!root.browse && !root.query) root.browse = true;
                        else root.selected = Math.min(root.results.length - 1, root.selected + 1);
                    }
                    Keys.onUpPressed: root.selected = Math.max(0, root.selected - 1)
                    Keys.onReturnPressed: root.activate()
                    Keys.onEnterPressed: root.activate()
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
                        height: 42
                        radius: root.config.theme.radius
                        color: root.selected === index ? root.theme.elevated : root.theme.surface
                        Accessible.name: modelData.title
                        Accessible.role: Accessible.Button
                        Text {
                            anchors.fill: parent
                            anchors.leftMargin: 16
                            anchors.rightMargin: 16
                            verticalAlignment: Text.AlignVCenter
                            color: root.theme.foreground
                            text: modelData.title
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
