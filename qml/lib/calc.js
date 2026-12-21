.pragma library

function evaluate(input) {
    var text = input.trim();
    var expression = text.startsWith("=") ? text.slice(1).trim() : text;
    if (!expression || expression.length > 512) return null;
    var tokens = expression.match(/\d+(?:\.\d*)?|\.\d+|[+*/%^-]|[()]|\s+|./g).filter(token => !/^\s+$/.test(token));
    if (!text.startsWith("=") && (tokens.length < 3 || !tokens.some(token => /^[+*/%^-]$/.test(token)))) return null;
    var position = 0;
    function primary() {
        var token = tokens[position++];
        if (token === "(") {
            var value = expressionAt(0);
            if (tokens[position++] !== ")") throw Error("invalid expression");
            return value;
        }
        if (!token || !/^(?:\d+(?:\.\d*)?|\.\d+)$/.test(token)) throw Error("invalid number");
        return Number(token);
    }
    function unary() {
        if (tokens[position] === "+") { position++; return unary(); }
        if (tokens[position] === "-") { position++; return -unary(); }
        return primary();
    }
    var precedence = { "+": 1, "-": 1, "*": 2, "/": 2, "%": 2, "^": 3 };
    function expressionAt(minimum) {
        var left = unary();
        while (precedence[tokens[position]] >= minimum && precedence[tokens[position]] !== undefined) {
            var operator = tokens[position++];
            var right = expressionAt(precedence[operator] + (operator === "^" ? 0 : 1));
            switch (operator) {
            case "+": left += right; break;
            case "-": left -= right; break;
            case "*": left *= right; break;
            case "/": left /= right; break;
            case "%": left %= right; break;
            case "^": left = Math.pow(left, right); break;
            }
        }
        return left;
    }
    try {
        var result = expressionAt(0);
        if (position !== tokens.length || !Number.isFinite(result)) return null;
        if (Math.abs(result) < 1e-12) result = 0;
        if (Math.abs(result - Math.round(result)) < 1e-9 && Math.abs(result) < 1e15) return String(Math.round(result));
        return result.toFixed(6).replace(/0+$/, "").replace(/\.$/, "");
    } catch (_) { return null; }
}
