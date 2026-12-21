import QtQuick
import QtQuick.Controls
import "./noir-ui/qml" as NoirUi

Button {
    id: root
    required property var theme
    required property string iconName
    property bool selected: false
    readonly property bool accentFill: enabled && (selected || hovered || down)
    implicitWidth: 36
    implicitHeight: 36
    opacity: enabled ? 1 : 0.35
    hoverEnabled: true
    focusPolicy: Qt.NoFocus
    Accessible.name: text
    Accessible.checked: selected
    background: Rectangle {
        radius: NoirUi.Tokens.radiusPill
        color: root.accentFill ? root.theme.primary : "transparent"
    }
    contentItem: NoirUi.Icon {
        width: 20
        height: 20
        name: root.iconName
        tint: root.accentFill ? root.theme.background : root.theme.foreground
    }
    padding: 8
    HoverHandler { enabled: root.enabled; cursorShape: Qt.PointingHandCursor }
}
