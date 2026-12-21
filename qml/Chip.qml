import QtQuick
import QtQuick.Controls
import "./noir-ui/qml" as NoirUi

Button {
    id: root
    required property var theme
    required property string iconName
    property bool selected: false
    implicitWidth: 54
    implicitHeight: 54
    opacity: enabled ? 1 : 0.35
    focusPolicy: Qt.NoFocus
    Accessible.name: text
    Accessible.checked: selected
    background: Rectangle {
        radius: NoirUi.Tokens.radiusPill
        color: root.selected ? root.theme.elevated : root.theme.background
        border.color: root.selected || root.hovered ? root.theme.primary : root.theme.border
    }
    contentItem: NoirUi.Icon {
        width: 22
        height: 22
        name: root.iconName
        tint: root.theme.foreground
    }
    padding: 16
    HoverHandler { enabled: root.enabled; cursorShape: Qt.PointingHandCursor }
}
