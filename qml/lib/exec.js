.pragma library

function appCommand(entry, terminal) {
    var command = Array.from(entry.command || []);
    if (!command.length) return [];
    if (entry.runInTerminal) command = [terminal, "-e"].concat(command);
    return ["setsid"].concat(command);
}
