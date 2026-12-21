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

    LauncherUi.Chip {
        id: chip
        x: 10
        y: 10
        theme: parent.theme
        text: "Applications"
        iconName: "layout-grid"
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
            mouseMove(chip.parent, 250, 10);
            compare(chip.implicitWidth, 36);
            compare(chip.background.color, Qt.rgba(0, 0, 0, 0));
            mouseMove(chip, 10, 10);
            tryCompare(chip.background, "color", chip.theme.primary);
            compare(chip.contentItem.tint, chip.theme.background);
            mouseMove(chip.parent, 250, 10);
            chip.selected = true;
            compare(chip.background.color, chip.theme.primary);
            compare(chip.contentItem.tint, chip.theme.background);
            chip.selected = false;
            compare(chip.background.color, Qt.rgba(0, 0, 0, 0));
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
