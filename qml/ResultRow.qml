import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import "./noir-ui/qml" as NoirUi

Rectangle {
    id: root
    required property var theme
    required property var item
    required property bool selected
    property string fontFamily: "Inter"
    property string monoFamily: "JetBrains Mono"
    property string appIconSource: ""
    property color onAccent: theme.background
    readonly property string trailingLabel: {
        if (item.kind === "calc") return item.subtitle || "";
        if (item.kind === "script" && /^(install|system)$/i.test(item.category || "")) return item.category;
        const labels = { app: "Application", script: "Script", submenu: "Menu", copy: "Action", settings: "Action", emoji: "Emoji", dmenu: "", plugin: "Plugin", "plugin-result": "Plugin", "plugin-error": "Plugin" };
        return labels[item.kind] || "";
    }
    signal activated()
    signal hovered()

    height: 44
    radius: NoirUi.Tokens.radiusCard
    color: selected ? theme.primary : "transparent"
    Accessible.role: Accessible.Button
    Accessible.name: item.title
    Accessible.description: item.subtitle || ""
    Accessible.selected: selected
    Accessible.onPressAction: activated()

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        spacing: 8

        Item {
            Layout.preferredWidth: 24
            Layout.preferredHeight: 24

            Image {
                anchors.centerIn: parent
                visible: root.item.kind === "app"
                source: visible ? root.appIconSource : ""
                width: 20
                height: 20
                fillMode: Image.PreserveAspectFit
            }

            NoirUi.Icon {
                anchors.centerIn: parent
                visible: root.item.kind !== "app" && root.item.kind !== "emoji"
                width: 20
                height: 20
                name: root.item.icon && /^[a-z0-9-]+$/.test(root.item.icon) ? root.item.icon : (root.item.kind === "calc" ? "calculator" : "package")
                tint: root.selected ? root.onAccent : root.theme.mutedForeground
            }

            Text {
                anchors.centerIn: parent
                visible: root.item.kind === "emoji"
                text: visible ? root.item.payload : ""
                font.pixelSize: 20
            }
        }

        Text {
            Layout.fillWidth: true
            text: root.item.title
            textFormat: Text.PlainText
            color: root.selected ? root.onAccent : root.theme.foreground
            font.family: root.fontFamily
            font.pixelSize: 14
            font.weight: Font.Medium
            elide: Text.ElideRight
        }

        Text {
            visible: root.trailingLabel !== ""
            Layout.maximumWidth: root.width * 0.35
            text: root.trailingLabel
            textFormat: Text.PlainText
            color: root.selected ? root.onAccent : root.theme.mutedForeground
            font.family: root.fontFamily
            font.pixelSize: 12
            elide: Text.ElideRight
        }

        Text {
            visible: root.selected
            text: "enter"
            color: root.onAccent
            font.family: root.monoFamily
            font.pixelSize: 11
        }
    }
    TapHandler { onTapped: root.activated() }
    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) root.hovered() }
    ToolTip {
        id: subtitleTip
        visible: hover.hovered && !!root.item.subtitle
        delay: 700
        text: root.item.subtitle || ""
        contentItem: Text {
            text: subtitleTip.text
            textFormat: Text.PlainText
            color: root.theme.foreground
            font.family: root.fontFamily
            font.pixelSize: 12
            width: Math.min(implicitWidth, root.width)
            wrapMode: Text.Wrap
        }
        background: Rectangle {
            color: root.theme.surface
            border.color: root.theme.border
            radius: 6
        }
    }
}
