#!/usr/bin/env python3
"""Local plugin discovery and invocation helper for Noir Shell.

Stdlib only. Used by PluginHost.qml; also exercised by
tests/test_plugin_runner.py.

Discovery layout: each direct child of the plugins directory must hold
``manifest.json`` and a user-owned executable file named ``run``.

Adapter protocol: the helper starts ``./run`` directly (fixed argv), with
its working directory set to the plugin directory, writes one JSON object
to stdin and closes it::

    {"apiVersion": 1, "action": "refresh"}

``action`` is ``refresh`` for display or a validated action ID from the
adapter's last response. The adapter answers with one JSON object on
stdout: ``{"title": ..., "detail"?: ..., "actions"?: [{id, label}]}``.
Stderr is discarded.

Symlinked plugin folders are followed so adapters can be developed in
another checkout and linked in: the link target holds ``manifest.json``
and ``run``, and ``run`` (after resolving links) must be a user-owned
executable. Dangling links report as unavailable.
"""

from __future__ import annotations

import json
import os
import re
import signal
import stat
import subprocess
import sys

API_VERSION = 1
MAX_MANIFEST_BYTES = 8 * 1024
MAX_STDOUT_BYTES = 32 * 1024
MAX_NAME_LENGTH = 80
MAX_VERSION_LENGTH = 32
MAX_TITLE_LENGTH = 80
MAX_DETAIL_LENGTH = 500
MAX_ACTIONS = 4
MAX_ICON_LENGTH = 64
MAX_SETTINGS_BYTES = 4 * 1024
ICON_PATTERN = re.compile(r"^[a-z0-9-]+$")
INVOCATION_TIMEOUT = 5.0
KILL_GRACE_SECONDS = 0.25
SLUG_CHARS = set("abcdefghijklmnopqrstuvwxyz0123456789-")


def _icon_stems() -> set[str]:
    """Icon names shipped with the shell (shell/ui/icons/*.svg)."""
    here = os.path.dirname(os.path.abspath(__file__))
    icons_dir = os.path.join(here, "..", "ui", "icons")
    try:
        names = os.listdir(icons_dir)
    except OSError:
        return set()
    return {name[:-4] for name in names if name.endswith(".svg")}


_ICON_STEMS: set[str] | None = None


def is_known_icon(value: object) -> bool:
    global _ICON_STEMS
    if _ICON_STEMS is None:
        _ICON_STEMS = _icon_stems()
    return isinstance(value, str) and value in _ICON_STEMS


def is_slug(value: object) -> bool:
    if not isinstance(value, str) or not value:
        return False
    if len(value) > 48 or not ("a" <= value[0] <= "z"):
        return False
    return all(c in SLUG_CHARS for c in value)


def _real_plugin_dir(plugins_dir: str, child: str) -> str | None:
    """Resolve a direct child to its real directory, following symlinks.

    Returns None for dangling links and non-directories: the entry reports
    as unavailable instead of failing discovery.
    """
    try:
        real = os.path.realpath(os.path.join(plugins_dir, child))
    except OSError:
        return None
    if not os.path.isdir(real):
        return None
    return real


def _is_user_owned(path: str) -> bool:
    """True when path resolves to a regular file owned by this user."""
    try:
        st = os.stat(path)
    except OSError:
        return False
    if not stat.S_ISREG(st.st_mode):
        return False
    try:
        return st.st_uid == os.getuid()
    except AttributeError:
        return True


def manifest_surfaces(data: dict) -> list[str]:
    return data.get("surfaces", ["bar"])


def validate_manifest(data: object, dir_name: str) -> tuple[bool, str]:
    if not isinstance(data, dict):
        return False, "invalid manifest"
    if data.get("apiVersion") != API_VERSION:
        return False, "unsupported version"
    plugin_id = data.get("id")
    name = data.get("name")
    version = data.get("version")
    if not isinstance(plugin_id, str) or not isinstance(name, str) or not isinstance(version, str):
        return False, "invalid manifest"
    if not is_slug(plugin_id) or plugin_id != dir_name:
        return False, "invalid id"
    if plugin_id in ("config", "plugins", "themes"):
        return False, "reserved settings id"
    if not 1 <= len(name) <= MAX_NAME_LENGTH:
        return False, "invalid name"
    if not 1 <= len(version) <= MAX_VERSION_LENGTH:
        return False, "invalid version"
    surfaces = manifest_surfaces(data)
    if (not isinstance(surfaces, list) or not 1 <= len(surfaces) <= 2
            or any(surface not in ("bar", "launcher") for surface in surfaces)
            or len(set(surfaces)) != len(surfaces)):
        return False, "invalid surfaces"
    kind = data.get("kind", "adapter")
    if kind not in ("adapter", "qml"):
        return False, "invalid kind"
    if kind == "qml" and surfaces != ["bar"]:
        return False, "invalid surfaces"
    icon = data.get("icon")
    if not isinstance(icon, str) or not 1 <= len(icon) <= MAX_ICON_LENGTH \
            or not ICON_PATTERN.match(icon):
        return False, "invalid icon"
    if not is_known_icon(icon):
        return False, "unknown icon"
    refresh = data.get("refreshSeconds")
    if "refreshSeconds" in data:
        if "bar" not in surfaces:
            return False, "invalid refresh"
        if not isinstance(refresh, int) or isinstance(refresh, bool):
            return False, "invalid refresh"
        if refresh < 30 or refresh > 3600:
            return False, "invalid refresh"
    if ("background" in data and "bar" not in surfaces) or not isinstance(data.get("background", False), bool):
        return False, "invalid background"
    if data.get("background") and refresh is None:
        return False, "background requires refresh"
    return True, ""


def shell_noir_ui(shell_dir: str | None) -> str | None:
    """Locate the noir-ui copy the running shell loads its theme from.

    The shell imports it as "ui" (a symlink next to the shell surfaces),
    falling back to vendor/noir-ui for packaged layouts. Either way the
    directory must hold the qml module marker.
    """
    if not shell_dir:
        return None
    candidates = [os.path.join(shell_dir, "vendor", "noir-ui")]
    ui_dir = os.path.join(shell_dir, "ui")
    if os.path.islink(ui_dir) or os.path.isdir(ui_dir):
        candidates.insert(0, os.path.dirname(os.path.realpath(ui_dir)))
    for path in candidates:
        if os.path.isfile(os.path.join(path, "qml", "qmldir")):
            return path
    return None


def ensure_noir_ui_link(plugindir: str, shell_dir: str | None) -> None:
    """Point <plugindir>/noir-ui at the shell's noir-ui copy.

    QML plugins import "noir-ui/qml" through paths that must resolve inside
    the plugin folder, so the host keeps one shared link instead of one
    vendored copy per plugin. A real file or directory owned by the user
    always wins and is never touched.
    """
    source = shell_noir_ui(shell_dir)
    if source is None:
        return
    link = os.path.join(plugindir, "noir-ui")
    try:
        if os.path.islink(link):
            if os.path.realpath(link) == os.path.realpath(source):
                return
            os.unlink(link)
        elif os.path.lexists(link):
            return
        os.symlink(source, link)
    except OSError:
        return


def discover_plugins(plugins_dir: str, shell_dir: str | None = None) -> list[dict]:
    """List local plugin entries. Invalid entries carry ok False + error."""
    entries: list[dict] = []
    seen: set[str] = set()
    try:
        children = sorted(os.listdir(plugins_dir))
    except OSError:
        return []
    for child in children:
        record: dict = {
            "slug": child,
            "id": "local." + child,
            "ok": False,
            "name": child,
            "version": "",
            "refreshSeconds": 0,
            "error": "",
        }
        if not is_slug(child):
            record["error"] = "invalid id"
            entries.append(record)
            continue
        plugindir = _real_plugin_dir(plugins_dir, child)
        if plugindir is None:
            record["error"] = "invalid path"
            entries.append(record)
            continue
        manifest_path = os.path.join(plugindir, "manifest.json")
        run_path = os.path.join(plugindir, "run")
        try:
            size = os.path.getsize(manifest_path)
        except OSError:
            record["error"] = "invalid manifest"
            entries.append(record)
            continue
        if size > MAX_MANIFEST_BYTES:
            record["error"] = "invalid manifest"
            entries.append(record)
            continue
        try:
            with open(manifest_path, "r", encoding="utf-8") as handle:
                data = json.load(handle)
        except (OSError, ValueError, UnicodeDecodeError):
            record["error"] = "invalid manifest"
            entries.append(record)
            continue
        ok, err = validate_manifest(data, child)
        if not ok:
            record["error"] = err
            entries.append(record)
            continue
        kind = data.get("kind", "adapter")
        entry_path = os.path.join(plugindir, "Plugin.qml") if kind == "qml" else run_path
        required_access = os.R_OK if kind == "qml" else os.X_OK
        if not _is_user_owned(entry_path) or not os.access(entry_path, required_access):
            record["error"] = "invalid native entry" if kind == "qml" else "not executable"
            entries.append(record)
            continue
        if record["id"] in seen:
            record["error"] = "duplicate id"
            entries.append(record)
            continue
        seen.add(record["id"])
        record["ok"] = True
        if kind == "qml":
            ensure_noir_ui_link(plugindir, shell_dir)
        record["name"] = data["name"]
        record["version"] = data["version"]
        record["icon"] = data["icon"]
        record["kind"] = kind
        record["surfaces"] = manifest_surfaces(data)
        record["refreshSeconds"] = int(data.get("refreshSeconds") or 0)
        record["background"] = data.get("background", False)
        if "settings" in data:
            try:
                settings_text = json.dumps(data["settings"], ensure_ascii=False)
            except (TypeError, ValueError):
                settings_text = ""
            if len(settings_text.encode("utf-8")) <= MAX_MANIFEST_BYTES:
                record["settings"] = data["settings"]
        entries.append(record)
    return entries


def _has_control_chars(text: str) -> bool:
    for char in text:
        code = ord(char)
        if code < 32 or code == 127:
            return True
    return False


def valid_text(value: object, minimum: int, maximum: int) -> bool:
    return isinstance(value, str) and minimum <= len(value) <= maximum and not _has_control_chars(value)


def validate_launcher_response(data: object) -> tuple[bool, str, dict]:
    if not isinstance(data, dict) or not isinstance(data.get("items"), list):
        return False, "invalid response", {}
    if len(data["items"]) > 50:
        return False, "too many items", {}
    items = []
    seen = set()
    for item in data["items"]:
        if (not isinstance(item, dict) or not valid_text(item.get("id"), 1, 128)
                or not valid_text(item.get("title"), 1, 120)
                or not valid_text(item.get("subtitle", ""), 0, 160)
                or ("icon" in item and not is_known_icon(item["icon"]))):
            return False, "invalid item", {}
        if item["id"] in seen:
            return False, "duplicate item id", {}
        seen.add(item["id"])
        actions = item.get("actions")
        if not isinstance(actions, list):
            return False, "invalid action", {}
        if len(actions) > MAX_ACTIONS:
            return False, "too many actions", {}
        cleaned_actions = []
        action_ids = set()
        for action in actions:
            if (not isinstance(action, dict) or not is_slug(action.get("id"))
                    or not valid_text(action.get("label"), 1, 40)
                    or any(flag in action and type(action[flag]) is not bool
                           for flag in ("primary", "destructive"))):
                return False, "invalid action", {}
            if action["id"] in action_ids:
                return False, "invalid action", {}
            action_ids.add(action["id"])
            cleaned_actions.append({key: action[key] for key in
                                    ("id", "label", "primary", "destructive") if key in action})
        for flag in ("primary", "destructive"):
            if sum(action.get(flag, False) for action in cleaned_actions) > 1:
                return False, f"multiple {flag} actions", {}
        cleaned = {"id": item["id"], "title": item["title"], "actions": cleaned_actions}
        for key in ("subtitle", "icon"):
            if item.get(key):
                cleaned[key] = item[key]
        items.append(cleaned)
    return True, "", {"items": items}


def validate_activate_response(data: object) -> tuple[bool, str, dict]:
    if (not isinstance(data, dict) or type(data.get("ok")) is not bool
            or type(data.get("close", True)) is not bool
            or not valid_text(data.get("message", ""), 0, 120)):
        return False, "invalid response", {}
    cleaned = {"ok": data["ok"], "close": data.get("close", True)}
    if "message" in data:
        cleaned["message"] = data["message"]
    return True, "", cleaned


def validate_response(data: object) -> tuple[bool, str, dict]:
    """Validate one adapter response object. Returns (ok, error, cleaned)."""
    if not isinstance(data, dict):
        return False, "invalid data", {}
    title = data.get("title")
    if not valid_text(title, 1, MAX_TITLE_LENGTH):
        return False, "invalid data", {}
    detail = data.get("detail", "")
    if detail is None:
        detail = ""
    if not valid_text(detail, 0, MAX_DETAIL_LENGTH):
        return False, "invalid data", {}
    actions_raw = data.get("actions", [])
    if actions_raw is None:
        actions_raw = []
    if not isinstance(actions_raw, list) or len(actions_raw) > MAX_ACTIONS:
        return False, "invalid data", {}
    seen: set[str] = set()
    actions: list[dict] = []
    for item in actions_raw:
        if not isinstance(item, dict):
            return False, "invalid data", {}
        action_id = item.get("id")
        label = item.get("label")
        if not isinstance(action_id, str) or not isinstance(label, str):
            return False, "invalid data", {}
        if action_id == "refresh" or not is_slug(action_id) or action_id in seen:
            return False, "invalid data", {}
        if not valid_text(label, 1, MAX_TITLE_LENGTH):
            return False, "invalid data", {}
        seen.add(action_id)
        actions.append({"id": action_id, "label": label})
    cleaned = {"title": title, "detail": detail, "actions": actions}
    if "deadlineMs" in data:
        deadline = data["deadlineMs"]
        if type(deadline) is not int or not 0 < deadline <= 9007199254740991:
            return False, "invalid data", {}
        cleaned["deadlineMs"] = deadline
    if "durationMs" in data or "remainingMs" in data:
        duration = data.get("durationMs")
        remaining = data.get("remainingMs")
        if type(duration) is not int or not 0 < duration <= 9007199254740991:
            return False, "invalid data", {}
        if type(remaining) is not int or not 0 <= remaining <= duration:
            return False, "invalid data", {}
        cleaned["durationMs"] = duration
        cleaned["remainingMs"] = remaining
    return True, "", cleaned


def _stop_process_group(pid: int) -> None:
    """Stop one adapter process group: TERM, 250 ms grace, then KILL."""
    try:
        os.killpg(pid, signal.SIGTERM)
    except (ProcessLookupError, PermissionError):
        return
    import time as _time

    _time.sleep(KILL_GRACE_SECONDS)
    try:
        os.killpg(pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        return


def invoke_adapter(plugindir: str, action: str, settings: dict | None = None,
                   timeout: float = INVOCATION_TIMEOUT, *, launcher_args: dict | None = None) -> tuple[bool, str, dict]:
    """Run one adapter and return (ok, error, response). Stderr is discarded.

    Traps TERM so a host-side cancel (disable, last panel close) stops the
    adapter process group before exit instead of orphaning it. Symlinked
    plugin folders are followed; paths are revalidated on every call.
    """
    realdir = os.path.realpath(plugindir)
    if not os.path.isdir(realdir):
        return False, "invalid path", {}
    run_path = os.path.join(realdir, "run")
    if not _is_user_owned(run_path) or not os.access(run_path, os.X_OK):
        return False, "not executable", {}
    if launcher_args is None and action != "refresh" and not is_slug(action):
        return False, "invalid action", {}
    request = {"apiVersion": API_VERSION, "action": action}
    if launcher_args is not None:
        request.update(launcher_args)
    if settings is not None:
        request["settings"] = settings
    payload = json.dumps(request).encode("utf-8")
    try:
        proc = subprocess.Popen(
            ["./run"],
            cwd=realdir,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            start_new_session=True,
            text=False,
        )
    except OSError:
        return False, "failed to start", {}
    cancelled = {"value": False}
    previous = signal.getsignal(signal.SIGTERM)

    def _on_term(signum, frame):
        cancelled["value"] = True
        _stop_process_group(proc.pid)

    signal.signal(signal.SIGTERM, _on_term)
    try:
        try:
            out, _ = proc.communicate(payload, timeout=timeout)
        except subprocess.TimeoutExpired:
            _stop_process_group(proc.pid)
            out, _ = proc.communicate()
            return False, "timed out", {}
        if cancelled["value"]:
            return False, "cancelled", {}
        if proc.returncode != 0:
            return False, "failed", {}
        if out is None:
            return False, "invalid data", {}
        if len(out) > MAX_STDOUT_BYTES:
            return False, "response too large", {}
        try:
            data = json.loads(out.decode("utf-8"))
        except (ValueError, UnicodeDecodeError):
            return False, "invalid data", {}
        validator = {"launcher.query": validate_launcher_response,
                     "launcher.activate": validate_activate_response}.get(action, validate_response)
        ok, err, cleaned = validator(data)
        if not ok:
            return False, err, {}
        return True, "", cleaned
    finally:
        signal.signal(signal.SIGTERM, previous)
        if proc.poll() is None:
            try:
                os.killpg(proc.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
            proc.wait()


def cmd_discover(argv: list[str]) -> int:
    if "--dir" not in argv:
        print("error: --dir is required", file=sys.stderr)
        return 2
    plugins_dir = argv[argv.index("--dir") + 1]
    shell_dir: str | None = None
    if "--shell-dir" in argv:
        at = argv.index("--shell-dir") + 1
        shell_dir = argv[at] if at < len(argv) else None
    print(json.dumps(discover_plugins(plugins_dir, shell_dir)))
    return 0


def parse_settings(argv: list[str]) -> dict | None:
    settings = None
    if "--settings" in argv:
        try:
            text = argv[argv.index("--settings") + 1]
        except IndexError:
            print("error: --settings requires a value", file=sys.stderr)
            raise ValueError
        encoded = text.encode("utf-8")
        if len(encoded) > MAX_SETTINGS_BYTES:
            print("error: invalid settings", file=sys.stderr)
            raise ValueError
        try:
            parsed = json.loads(text)
        except (ValueError, UnicodeDecodeError):
            print("error: invalid settings", file=sys.stderr)
            raise ValueError
        if parsed is None or not isinstance(parsed, dict):
            print("error: invalid settings", file=sys.stderr)
            raise ValueError
        settings = parsed
    return settings


def cmd_invoke(argv: list[str]) -> int:
    try:
        plugindir = argv[argv.index("--dir") + 1]
        action = argv[argv.index("--action") + 1]
    except (ValueError, IndexError):
        print("error: --dir and --action are required", file=sys.stderr)
        return 2
    try:
        settings = parse_settings(argv)
    except ValueError:
        return 2
    ok, err, cleaned = invoke_adapter(plugindir, action, settings)
    if not ok:
        print("error: " + err, file=sys.stderr)
        return 1
    print(json.dumps(cleaned))
    return 0


def cmd_launcher(argv: list[str], action: str) -> int:
    def fail(message: str, code: int = 1) -> int:
        print("error: " + message, file=sys.stderr)
        return code

    allowed = {"--dir", "--query", "--settings"}
    allowed.update({"--limit"} if action == "launcher.query" else {"--item-id", "--action-id"})
    if len(argv) % 2:
        return fail("missing required argument", 2)
    options = {}
    for name, value in zip(argv[::2], argv[1::2]):
        if name not in allowed or name in options:
            return fail("invalid argument", 2)
        options[name] = value
    try:
        directory = options["--dir"]
        query = options["--query"]
        if action == "launcher.query":
            limit_text = options["--limit"]
        else:
            item_id = options["--item-id"]
            action_id = options["--action-id"]
    except KeyError:
        return fail("missing required argument", 2)
    if len(query) > 200:
        return fail("invalid query")
    args = {"query": query}
    if action == "launcher.query":
        try:
            limit = int(limit_text)
        except ValueError:
            return fail("invalid limit")
        if not 1 <= limit <= 50:
            return fail("invalid limit")
        args["limit"] = limit
    else:
        if not valid_text(item_id, 1, 128):
            return fail("invalid item id")
        if not is_slug(action_id):
            return fail("invalid action")
        args.update(itemId=item_id, actionId=action_id)
    try:
        settings = parse_settings(["--settings", options["--settings"]] if "--settings" in options else [])
    except ValueError:
        return 2
    manifest = os.path.join(directory, "manifest.json")
    try:
        with open(manifest, encoding="utf-8") as handle:
            data = json.loads(handle.read(MAX_MANIFEST_BYTES + 1))
        if os.path.getsize(manifest) > MAX_MANIFEST_BYTES:
            return fail("invalid manifest")
    except (OSError, ValueError):
        return fail("invalid manifest")
    if not isinstance(data, dict) or data.get("kind", "adapter") != "adapter":
        return fail("surface not enabled")
    ok, error = validate_manifest(data, os.path.basename(os.path.normpath(directory)))
    if not ok:
        return fail(error)
    if "launcher" not in manifest_surfaces(data):
        return fail("surface not enabled")
    ok, error, value = invoke_adapter(directory, action, settings, launcher_args=args)
    if not ok:
        return fail(error)
    print(json.dumps(value))
    return 0


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print("usage: plugin-host.py {discover|invoke} ...", file=sys.stderr)
        return 2
    if argv[1] == "discover":
        return cmd_discover(argv[2:])
    if argv[1] == "invoke":
        return cmd_invoke(argv[2:])
    if argv[1] in ("launcher-query", "launcher-activate"):
        return cmd_launcher(argv[2:], argv[1].replace("-", "."))
    print("error: unknown command " + argv[1], file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
