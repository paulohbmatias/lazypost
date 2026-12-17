const hasOwn = (object, key) => Object.prototype.hasOwnProperty.call(object, key);

function typeOf(value) {
  if (value === null) return "null";
  if (Array.isArray(value)) return "array";
  if (value instanceof RegExp) return "regexp";
  if (value instanceof Date) return "date";
  if (value instanceof Map) return "map";
  if (value instanceof Set) return "set";
  if (value instanceof Error) return "error";
  if (value instanceof Promise) return "promise";
  return typeof value;
}

function inspect(value) {
  if (typeof value === "string") return "'" + value + "'";
  if (value === undefined) return "undefined";
  if (typeof value === "function") return "[Function" + (value.name ? ": " + value.name : "") + "]";
  if (value instanceof RegExp || value instanceof Error) return String(value);
  if (typeof value === "number" || typeof value === "bigint" || typeof value === "boolean") return String(value);
  if (value instanceof ResponseView) return "response (" + value.code + " " + value.status + ")";
  try {
    const text = JSON.stringify(value);
    if (text === undefined) return String(value);
    return text.length > 200 ? text.slice(0, 197) + "..." : text;
  } catch (error) {
    return String(value);
  }
}

function deepEqual(left, right) {
  if (left === right) return true;
  if (typeof left === "number" && typeof right === "number") return Number.isNaN(left) && Number.isNaN(right);
  if (typeof left !== "object" || typeof right !== "object" || left === null || right === null) return false;
  if (Array.isArray(left) !== Array.isArray(right)) return false;
  if (left instanceof Date || right instanceof Date) {
    return left instanceof Date && right instanceof Date && left.getTime() === right.getTime();
  }
  const leftKeys = Object.keys(left);
  const rightKeys = Object.keys(right);
  return leftKeys.length === rightKeys.length && leftKeys.every((key) => hasOwn(right, key) && deepEqual(left[key], right[key]));
}

function toText(value) {
  if (value === undefined || value === null) return "";
  if (typeof value === "string") return value;
  if (typeof value === "object") return JSON.stringify(value);
  return String(value);
}

function consoleText(values) {
  return values
    .map((value) => {
      if (typeof value === "string") return value;
      if (value instanceof Error) return errorText(value);
      if (value !== null && typeof value === "object") {
        try {
          return JSON.stringify(value, null, 2);
        } catch (error) {
          return String(value);
        }
      }
      return String(value);
    })
    .join(" ");
}

function errorText(error) {
  if (error instanceof Error) {
    const prefix = error.name && error.name !== "Error" ? error.name + ": " : "";
    return prefix + error.message;
  }
  return toText(error);
}

function scriptLocation(error) {
  const stack = error instanceof Error && typeof error.stack === "string" ? error.stack : "";
  const match = /eval_script:(\d+):(\d+)/.exec(stack);
  if (!match || Number(match[1]) < 2) return "";
  return " (line " + (Number(match[1]) - 1) + ", column " + match[2] + ")";
}

function readPath(object, path) {
  const keys = Array.isArray(path)
    ? path
    : String(path).replace(/\[(\w+)\]/g, ".$1").split(".").filter(Boolean);
  let current = object;
  for (const key of keys) {
    if (current === null || current === undefined || !(key in Object(current))) return { found: false };
    current = current[key];
  }
  return { found: true, value: current };
}

function sizeOf(value) {
  if (value instanceof Map || value instanceof Set) return value.size;
  if (typeof value === "string" || Array.isArray(value)) return value.length;
  if (value !== null && typeof value === "object") return "length" in value ? value.length : Object.keys(value).length;
  return undefined;
}

const BASE64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

function btoa(input) {
  const text = String(input);
  let output = "";
  for (let index = 0; index < text.length; index += 3) {
    const bytes = [text.charCodeAt(index), text.charCodeAt(index + 1), text.charCodeAt(index + 2)];
    if (bytes.some((byte) => byte > 255)) {
      throw new Error("btoa: the string contains characters outside of the Latin1 range");
    }
    const [first, second, third] = bytes;
    const triple = (first << 16) | ((second || 0) << 8) | (third || 0);
    output += BASE64_ALPHABET[(triple >> 18) & 63] + BASE64_ALPHABET[(triple >> 12) & 63];
    output += Number.isNaN(second) ? "=" : BASE64_ALPHABET[(triple >> 6) & 63];
    output += Number.isNaN(third) ? "=" : BASE64_ALPHABET[triple & 63];
  }
  return output;
}

function atob(input) {
  const text = String(input).replace(/[\s=]+/g, "");
  let output = "";
  let buffer = 0;
  let bits = 0;
  for (const char of text) {
    const value = BASE64_ALPHABET.indexOf(char);
    if (value < 0) throw new Error("atob: the string is not valid base64");
    buffer = (buffer << 6) | value;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      output += String.fromCharCode((buffer >> bits) & 255);
      buffer &= (1 << bits) - 1;
    }
  }
  return output;
}

function encodeForm(entries) {
  const pairs = Array.isArray(entries)
    ? entries.filter((item) => !item.disabled).map((item) => [item.key, item.value])
    : Object.entries(entries || {});
  return pairs.map(([key, value]) => encodeURIComponent(key) + "=" + encodeURIComponent(toText(value))).join("&");
}

function validateSchema(value, schema, path) {
  const where = path || "$";
  const errors = [];
  if (!schema || typeof schema !== "object") return errors;
  if (schema.type !== undefined) {
    const expected = [].concat(schema.type);
    const actual = typeOf(value);
    const matches = expected.some((type) => type === actual || (type === "integer" && Number.isInteger(value)));
    if (!matches) {
      errors.push(where + " should be " + expected.join(" or ") + ", got " + actual);
      return errors;
    }
  }
  if (schema.enum && !schema.enum.some((option) => deepEqual(option, value))) {
    errors.push(where + " should be one of " + inspect(schema.enum));
  }
  if (hasOwn(schema, "const") && !deepEqual(schema.const, value)) {
    errors.push(where + " should be " + inspect(schema.const));
  }
  if (typeof value === "string") {
    if (schema.minLength !== undefined && value.length < schema.minLength) errors.push(where + " is shorter than " + schema.minLength);
    if (schema.maxLength !== undefined && value.length > schema.maxLength) errors.push(where + " is longer than " + schema.maxLength);
    if (schema.pattern !== undefined && !new RegExp(schema.pattern).test(value)) errors.push(where + " should match " + schema.pattern);
  }
  if (typeof value === "number") {
    if (schema.minimum !== undefined && value < schema.minimum) errors.push(where + " should be >= " + schema.minimum);
    if (schema.maximum !== undefined && value > schema.maximum) errors.push(where + " should be <= " + schema.maximum);
  }
  if (Array.isArray(value)) {
    if (schema.minItems !== undefined && value.length < schema.minItems) errors.push(where + " should have at least " + schema.minItems + " items");
    if (schema.maxItems !== undefined && value.length > schema.maxItems) errors.push(where + " should have at most " + schema.maxItems + " items");
    if (schema.items) value.forEach((item, index) => errors.push(...validateSchema(item, schema.items, where + "[" + index + "]")));
  } else if (value !== null && typeof value === "object") {
    const properties = schema.properties || {};
    for (const key of schema.required || []) {
      if (!hasOwn(value, key)) errors.push(where + " should have required property '" + key + "'");
    }
    for (const [key, child] of Object.entries(properties)) {
      if (hasOwn(value, key)) errors.push(...validateSchema(value[key], child, where + "." + key));
    }
    if (schema.additionalProperties === false) {
      for (const key of Object.keys(value)) {
        if (!hasOwn(properties, key)) errors.push(where + " should not have additional property '" + key + "'");
      }
    }
  }
  for (const child of schema.allOf || []) errors.push(...validateSchema(value, child, where));
  if (schema.anyOf && !schema.anyOf.some((child) => validateSchema(value, child, where).length === 0)) {
    errors.push(where + " should match some schema in anyOf");
  }
  if (schema.oneOf && schema.oneOf.filter((child) => validateSchema(value, child, where).length === 0).length !== 1) {
    errors.push(where + " should match exactly one schema in oneOf");
  }
  return errors;
}
