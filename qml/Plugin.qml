import Quickshell

Scope {
    id: root
    required property string pluginVersion
    property var theme
    property string configDir
    property var settings: ({})
    property var pluginHost: null
    function activate() { launcher.toggle(); }

    Launcher {
        id: launcher
        embedded: true
        shellTheme: root.theme
        shellPluginHost: root.pluginHost
    }
}
