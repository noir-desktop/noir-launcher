import QtQuick
import QtTest
import "../lib/scripts.js" as Scripts
TestCase {
    name: "Scripts"
    function test_headers() {
        var script = Scripts.parse("/tmp/script", "#!/bin/sh\n# @launcher.title Test\n# @launcher.description Description\n# @launcher.category System\n# @launcher.keywords [a, \"b\"]\n# @launcher.terminal true\n# @launcher.output true\necho ok");
        compare(script.title, "Test");
        compare(script.description, "Description");
        compare(script.category, "System");
        compare(script.keywords, ["a", "b"]);
        verify(script.terminal);
        verify(script.output);
        compare(Scripts.parse("/tmp/script", "echo x\n# @launcher.title Nope"), null);
    }
}
