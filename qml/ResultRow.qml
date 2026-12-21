import QtQuick
import QtQuick.Layouts
import Quickshell
import "./noir-ui/qml" as NoirUi

Rectangle {
    id: root
    required property var theme
    required property var item
    required property bool selected
    property bool topHit: false
    property string fontFamily: "Inter"
    property color onAccent: theme.background
    signal activated()
    signal hovered()

    height: 42
    radius: 14
    color: selected ? theme.primary : theme.surface
    Accessible.role: Accessible.Button
    Accessible.name: item.title
    Accessible.description: item.subtitle || ""
    Accessible.selected: selected
    Accessible.onPressAction: activated()

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        spacing: 10

        Image {
            visible: root.item.kind === "app"
            source: visible ? Quickshell.iconPath(root.item.icon || "application-x-executable", true) : ""
            Layout.preferredWidth: 26
            Layout.preferredHeight: 26
            fillMode: Image.PreserveAspectFit
        }

        NoirUi.Icon {
            visible: root.item.kind !== "app" && root.item.kind !== "emoji"
            Layout.preferredWidth: 20
            Layout.preferredHeight: 20
            name: root.item.icon && /^[a-z0-9-]+$/.test(root.item.icon) ? root.item.icon : (root.item.kind === "calc" ? "calculator" : "package")
            tint: root.selected ? root.onAccent : root.theme.foreground
        }

        Text {
            visible: root.item.kind === "emoji"
            text: visible ? root.item.payload : ""
            font.pixelSize: 22
        }

        Text {
            Layout.maximumWidth: root.width * 0.55
            text: root.item.title
            textFormat: Text.PlainText
            color: root.selected ? root.onAccent : root.theme.foreground
            font.family: root.fontFamily
            font.pixelSize: 14
            font.weight: Font.DemiBold
            elide: Text.ElideRight
        }

        Text {
            Layout.fillWidth: true
            text: root.item.subtitle || ""
            textFormat: Text.PlainText
            color: root.selected ? root.onAccent : root.theme.mutedForeground
            font.family: root.fontFamily
            font.pixelSize: 12
            elide: Text.ElideRight
        }

        Text {
            text: ({ app: "Application", script: "Script", calc: "Calculator", submenu: "Category", copy: "Copy", settings: "Settings", emoji: "Emoji", dmenu: "" })[root.item.kind] || "Plugin"
            color: root.selected ? root.onAccent : root.theme.mutedForeground
            font.family: root.fontFamily
            font.pixelSize: 12
        }

        NoirUi.Icon {
            visible: root.selected
            Layout.preferredWidth: 14
            Layout.preferredHeight: 14
            name: "arrow-right"
            tint: root.onAccent
        }
    }
    TapHandler { onTapped: root.activated() }
    HoverHandler { cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) root.hovered() }
}
