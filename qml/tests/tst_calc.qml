import QtQuick
import QtTest
import "../lib/calc.js" as Calc
TestCase {
    name: "Calc"
    function test_calculate() {
        for (var pair of [["2+2", "4"], ["2+2*10", "22"], ["(2+2)*10", "40"],
            ["10/4", "2.5"], ["-5+12", "7"], ["2^8", "256"], ["10%3", "1"], ["=42", "42"],
            ["2^3^2", "512"], ["0.1+0.2", "0.3"]]) compare(Calc.evaluate(pair[0]), pair[1]);
        for (var input of ["", "42", "firefox", "10/0", "2+", "2..4", "2%0", "(".repeat(5000)]) compare(Calc.evaluate(input), null);
    }
}
