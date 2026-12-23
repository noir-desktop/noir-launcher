import QtQuick
import QtTest
import ".." as LauncherUi
import "../noir-ui/qml" as NoirUi

Item {
    width: 300
    height: 150
    readonly property var theme: ({
        primary: NoirUi.Theme.primary, background: NoirUi.Theme.background,
        surface: NoirUi.Theme.surface, border: NoirUi.Theme.border,
        foreground: NoirUi.Theme.foreground, mutedForeground: NoirUi.Theme.mutedForeground,
        elevated: NoirUi.Theme.elevated
    })

    NoirUi.Button {
        id: chip
        x: 10
        y: 10
        accessibleName: "Applications"
        iconName: "layout-grid"
        variant: "default"
    }

    LauncherUi.ResultRow {
        id: row
        y: 65
        width: parent.width
        theme: parent.theme
        item: ({ kind: "submenu", title: "Apps", subtitle: "Installed applications", icon: "folder" })
        selected: false
    }

    TestCase {
        name: "LauncherChrome"
        when: windowShown

        function test_chip_fill() {
            compare(chip.background.color, NoirUi.Theme.border);
            chip.variant = "selected";
            tryCompare(chip.background, "color", Qt.alpha(NoirUi.Theme.primary, 0.18));
            compare(chip.iconItem.tint, NoirUi.Theme.primary);
            chip.variant = "default";
            tryCompare(chip.background, "color", NoirUi.Theme.border);
        }

        function test_chip_is_icon_only() {
            verify(!chip.textItem.visible, "mode chip has no label");
            compare(chip.width, chip.height);
            compare(chip.Accessible.name, "Applications");
        }

        function test_row_fill() {
            compare(row.height, 44);
            compare(row.radius, NoirUi.Tokens.radiusCard);
            compare(row.color, Qt.rgba(0, 0, 0, 0));
            row.selected = true;
            compare(row.color, row.theme.primary);
            row.selected = false;
        }
    }
}
