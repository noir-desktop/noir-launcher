.pragma library

var RESERVED_IDS = ["config", "plugins", "themes"];
var KEY_PATTERN = /^[a-z][a-z0-9_]{0,31}$/;
var ENUM_PATTERN = /^[a-z0-9_-]{1,32}$/;

function hasControlChars(text) {
  if (typeof text !== "string") {
    return true;
  }
  for (var i = 0; i < text.length; i++) {
    var code = text.charCodeAt(i);
    if (code < 32 || code === 127) {
      return true;
    }
  }
  return false;
}

function isSchemaText(text, maxLength) {
  return typeof text === "string" &&
    text.length >= 1 &&
    text.length <= maxLength &&
    !hasControlChars(text);
}

function normalizedField(field) {
  var next = Object.assign({}, field);
  if (field.type === "string") {
    next.maxLength = field.maxLength === undefined ? 120 : field.maxLength;
  }
  return next;
}

function validOptions(options) {
  if (!Array.isArray(options) || options.length < 2 || options.length > 12) {
    return false;
  }
  var seen = {};
  for (var i = 0; i < options.length; i++) {
    var option = options[i];
    if (!option || typeof option !== "object" ||
        typeof option.value !== "string" || !ENUM_PATTERN.test(option.value) ||
        !isSchemaText(option.label, 40) ||
        seen[option.value]) {
      return false;
    }
    seen[option.value] = true;
  }
  return true;
}

function parseSchema(raw) {
  if (!Array.isArray(raw) || raw.length < 1 || raw.length > 16) {
    return {ok: false, error: "invalid settings", fields: []};
  }
  try {
    if (JSON.stringify(raw).length > 8192) {
      return {ok: false, error: "settings too large", fields: []};
    }
  } catch (_) {
    return {ok: false, error: "invalid settings", fields: []};
  }
  var fields = [];
  var seen = {};
  for (var i = 0; i < raw.length; i++) {
    var field = raw[i];
    if (!field || typeof field !== "object" ||
        typeof field.key !== "string" || !KEY_PATTERN.test(field.key) ||
        seen[field.key]) {
      return {ok: false, error: "invalid settings field", fields: []};
    }
    seen[field.key] = true;
    if (!isSchemaText(field.label, 40)) {
      return {ok: false, error: "invalid settings label", fields: []};
    }
    if (field.description !== undefined &&
        (typeof field.description !== "string" ||
         field.description.length > 120 ||
         hasControlChars(field.description))) {
      return {ok: false, error: "invalid settings description", fields: []};
    }
    if (field.type === "boolean") {
      if (typeof field.default !== "boolean") {
        return {ok: false, error: "invalid settings default", fields: []};
      }
    } else if (field.type === "integer") {
      if (typeof field.min !== "number" || typeof field.max !== "number" ||
          typeof field.default !== "number" ||
          !isFinite(field.min) || !isFinite(field.max) ||
          !isFinite(field.default) ||
          Math.floor(field.min) !== field.min || Math.floor(field.max) !== field.max ||
          Math.floor(field.default) !== field.default ||
          field.min > field.max ||
          field.default < field.min || field.default > field.max ||
          field.min < -9007199254740991 || field.max > 9007199254740991) {
        return {ok: false, error: "invalid integer settings", fields: []};
      }
    } else if (field.type === "enum") {
      if (!validOptions(field.options) ||
          typeof field.default !== "string" ||
          !field.options.some(option => option.value === field.default)) {
        return {ok: false, error: "invalid enum settings", fields: []};
      }
    } else if (field.type === "string") {
      if (typeof field.default !== "string" ||
          hasControlChars(field.default) ||
          (field.maxLength !== undefined &&
           (typeof field.maxLength !== "number" ||
            !isFinite(field.maxLength) ||
            Math.floor(field.maxLength) !== field.maxLength ||
            field.maxLength < 1 || field.maxLength > 200)) ||
          field.default.length > (field.maxLength === undefined ? 120 : field.maxLength)) {
        return {ok: false, error: "invalid string settings", fields: []};
      }
    } else {
      return {ok: false, error: "unknown settings type", fields: []};
    }
    fields.push(normalizedField(field));
  }
  return {ok: true, error: "", fields: fields};
}

function parseObject(text) {
  if (text === "" || text === undefined || text === null) {
    return {valid: true, object: {}};
  }
  if (typeof text !== "string") {
    return {valid: false, object: {}};
  }
  try {
    var value = JSON.parse(text);
    if (value === null || typeof value !== "object" || Array.isArray(value)) {
      return {valid: false, object: {}};
    }
    return {valid: true, object: value};
  } catch (_) {
    return {valid: false, object: {}};
  }
}

function fieldValid(field, value) {
  if (field.type === "boolean") {
    return typeof value === "boolean";
  }
  if (field.type === "integer") {
    return typeof value === "number" && isFinite(value) &&
      Math.floor(value) === value && value >= field.min && value <= field.max;
  }
  if (field.type === "enum") {
    return typeof value === "string" &&
      field.options.some(option => option.value === value);
  }
  if (field.type === "string") {
    return typeof value === "string" &&
      value.length <= field.maxLength &&
      !hasControlChars(value);
  }
  return false;
}

function resolveValues(fields, text) {
  const parsed = parseObject(text);
  const values = {};
  for (var i = 0; i < (fields || []).length; i++) {
    const field = fields[i];
    values[field.key] = parsed.valid && fieldValid(field, parsed.object[field.key])
      ? parsed.object[field.key]
      : field.default;
  }
  return {valid: parsed.valid, values: values};
}

function setValue(text, fields, key, value) {
  const parsed = parseObject(text);
  if (!parsed.valid) {
    return {ok: false, text: ""};
  }
  var field = null;
  for (var i = 0; i < (fields || []).length; i++) {
    if (fields[i].key === key) {
      field = fields[i];
      break;
    }
  }
  if (!field || !fieldValid(field, value)) {
    return {ok: false, text: ""};
  }
  const next = Object.assign({}, parsed.object);
  next[key] = value;
  return {ok: true, text: JSON.stringify(next, null, 2)};
}

function defaultsText(text, fields) {
  const parsed = parseObject(text);
  if (!parsed.valid) {
    return {ok: false, text: ""};
  }
  const next = Object.assign({}, parsed.object);
  for (var i = 0; i < (fields || []).length; i++) {
    next[fields[i].key] = fields[i].default;
  }
  return {ok: true, text: JSON.stringify(next, null, 2)};
}

function settingsPath(configDir, id) {
  return configDir.replace(/\/$/, "") + "/" + id + ".json";
}
