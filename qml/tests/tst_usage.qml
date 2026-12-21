import QtQuick
import QtTest
import "../lib/usage.js" as Usage

TestCase {
    name: "Usage"
    function test_roundtrip() {
        var counts = Usage.parse("bad\napp:good\t4\napp:bad\tword\n\t3\n");
        compare(counts["app:good"], 4);
        compare(Object.keys(counts).length, 1);
        var key = "script:line\tbreak\nwith\\slash";
        Usage.record(counts, key);
        Usage.record(counts, key);
        compare(Usage.parse(Usage.serialize(counts))[key], 2);
    }
}
