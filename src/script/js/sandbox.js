const host = global.__host;
const bindings = JSON.parse(global.__bindings);
delete global.__host;
delete global.__bindings;

const info = bindings.info || {};
const runtime = { error: undefined, timers: [], clock: 0, nextTimer: 1 };

function variableScope(scope, name) {
  return {
    name,
    get: (key) => host.get(scope, String(key)),
    set: (key, value) => host.set(scope, String(key), toText(value)),
    unset: (key) => host.unset(scope, String(key)),
    has: (key) => host.get(scope, String(key)) !== undefined,
    clear: () => host.clear(scope),
    toObject: () => JSON.parse(host.all(scope)),
    toJSON: () => JSON.parse(host.all(scope)),
    replaceIn: (template) => host.interpolate(toText(template)),
  };
}

const iterationRow = info.data || {};
const vault = {
  get: async (key) => host.get("vault", String(key)),
  set: async (key, value) => host.set("vault", String(key), toText(value)),
  unset: async (key) => host.unset("vault", String(key)),
};

function runTest(name, callback) {
  const label = String(name);
  const record = (error) => host.test(label, error === undefined, error === undefined ? null : errorText(error));
  if (typeof callback !== "function") {
    host.test(label, false, "pm.test needs a function as its second argument");
    return;
  }
  try {
    if (callback.length > 0) {
      let settled = false;
      callback((error) => {
        if (settled) return;
        settled = true;
        record(error || undefined);
      });
      return;
    }
    const result = callback();
    if (result && typeof result.then === "function") result.then(() => record(undefined), (error) => record(error));
    else record(undefined);
  } catch (error) {
    record(error);
  }
}

function pmTest(name, callback) {
  runTest(name, callback);
  return pm;
}
pmTest.skip = (name) => {
  host.log("info", "skipped test: " + name);
  return pm;
};

function quickTest(name, check) {
  if (typeof check !== "function") {
    host.test(String(name), Boolean(check), null);
    return;
  }
  runTest(name, () => {
    if (check() === false) throw new AssertionError("returned false");
  });
}

function headerPairs(header) {
  if (!header) return [];
  if (typeof header === "string") {
    return header
      .split("\n")
      .map((line) => line.split(":"))
      .filter((parts) => parts.length > 1)
      .map(([key, ...rest]) => [key.trim(), rest.join(":").trim()]);
  }
  if (header instanceof PropertyList) return header.all().map((entry) => [entry.key, toText(entry.value)]);
  if (Array.isArray(header)) return header.filter((item) => !item.disabled).map((item) => [String(item.key), toText(item.value)]);
  return Object.entries(header).map(([key, value]) => [key, toText(value)]);
}

function ensureHeader(headers, name, value) {
  if (!headers.some(([key]) => key.toLowerCase() === name.toLowerCase())) headers.push([name, value]);
}

function sendPayload(request) {
  if (typeof request === "string") return { method: "GET", url: request, headers: [], body: null, form: null };
  const headers = headerPairs(request.header || request.headers);
  const payload = { method: String(request.method || "GET").toUpperCase(), url: String(request.url), headers, body: null, form: null };
  const body = request.body;
  if (body === undefined || body === null) return payload;
  if (typeof body === "string") {
    payload.body = body;
    return payload;
  }
  switch (body.mode) {
    case "urlencoded":
      payload.body = encodeForm(body.urlencoded);
      ensureHeader(headers, "Content-Type", "application/x-www-form-urlencoded");
      break;
    case "formdata":
      payload.form = (body.formdata || []).filter((item) => !item.disabled).map((item) => [String(item.key), toText(item.value)]);
      break;
    case "graphql":
      payload.body = JSON.stringify(body.graphql || {});
      ensureHeader(headers, "Content-Type", "application/json");
      break;
    case "file":
      throw new Error("pm.sendRequest does not support file bodies");
    default:
      payload.body = toText(hasOwn(body, "raw") ? body.raw : body);
  }
  return payload;
}

function sendRequest(request, callback) {
  let result;
  try {
    result = JSON.parse(host.send(JSON.stringify(sendPayload(request))));
  } catch (error) {
    result = { error: errorText(error) };
  }
  const error = result.error ? new Error(result.error) : null;
  const response = error ? null : new ResponseView(result.response);
  if (typeof callback === "function") {
    callback(error, response);
    return undefined;
  }
  return error ? Promise.reject(error) : Promise.resolve(response);
}

const pm = {
  info: {
    requestName: info.requestName || "",
    requestId: info.requestId || "",
    eventName: info.eventName || "",
    iteration: info.iteration || 0,
    iterationCount: info.iterationCount || 1,
  },
  environment: variableScope("environment", info.environment || ""),
  collectionVariables: variableScope("collection", "collection"),
  globals: variableScope("globals", "globals"),
  variables: variableScope("all", "variables"),
  iterationData: {
    get: (key) => (hasOwn(iterationRow, key) ? iterationRow[key] : undefined),
    has: (key) => hasOwn(iterationRow, key),
    unset: (key) => {
      delete iterationRow[key];
    },
    toObject: () => ({ ...iterationRow }),
    toJSON: () => ({ ...iterationRow }),
  },
  vault,
  test: pmTest,
  expect,
  sendRequest,
  execution: {
    location: [info.requestName || ""],
    setNextRequest: (name) => host.next(name === null || name === undefined ? null : String(name)),
    skipRequest: () => host.skip(),
  },
  visualizer: {
    set: (template, data) => host.visualize(String(template), JSON.stringify(data === undefined ? {} : data)),
    clear: () => host.visualize(null, "null"),
  },
  require: () => {
    throw new Error("pm.require (Postman package library) is not supported, use require() for bundled modules");
  },
  cookies: cookieList(bindings.response ? bindings.response.header_list : []),
};
if (bindings.request) pm.request = new RequestView(bindings.request);
if (bindings.response) pm.response = new ResponseView(bindings.response);

const consoleObject = { clear() {} };
for (const level of ["log", "info", "warn", "error", "debug", "trace"]) {
  consoleObject[level] = (...values) => host.log(level, consoleText(values));
}

class Ajv {
  constructor() {
    this.errors = null;
  }

  compile(schema) {
    const validate = (data) => {
      const errors = validateSchema(data, schema);
      validate.errors = errors.length ? errors.map((message) => ({ message })) : null;
      return errors.length === 0;
    };
    validate.errors = null;
    return validate;
  }

  validate(schema, data) {
    const validate = this.compile(schema);
    const valid = validate(data);
    this.errors = validate.errors;
    return valid;
  }

  addSchema() {
    return this;
  }

  addFormat() {
    return this;
  }

  errorsText(errors) {
    const list = errors === undefined ? this.errors : errors;
    return list ? list.map((error) => error.message).join(", ") : "No errors";
  }
}

const tv4 = {
  error: null,
  validate(data, schema) {
    const errors = validateSchema(data, schema);
    this.error = errors.length ? { message: errors[0] } : null;
    return errors.length === 0;
  },
  validateResult(data, schema) {
    const valid = this.validate(data, schema);
    return { valid, error: this.error, missing: [] };
  },
  validateMultiple(data, schema) {
    const errors = validateSchema(data, schema);
    return { valid: errors.length === 0, errors: errors.map((message) => ({ message })), missing: [] };
  },
};

function loadVendored(name) {
  const module = { exports: {} };
  new Function("module", "exports", "define", host.module(name))(module, module.exports, undefined);
  return module.exports;
}

const MODULES = {
  lodash: () => loadVendored("lodash"),
  "crypto-js": () => loadVendored("crypto-js"),
  moment: () => loadVendored("moment"),
  uuid: () => ({ v4: () => host.uuid() }),
  chai: () => ({ expect, assert, AssertionError, Assertion }),
  ajv: () => Ajv,
  tv4: () => tv4,
  atob: () => atob,
  btoa: () => btoa,
};
const moduleCache = {};

function requireModule(name) {
  const key = String(name);
  if (!hasOwn(MODULES, key)) throw new Error("Cannot find module '" + key + "'");
  if (!hasOwn(moduleCache, key)) moduleCache[key] = MODULES[key]();
  return moduleCache[key];
}

function defineLazyGlobal(name, load) {
  Object.defineProperty(global, name, {
    configurable: true,
    get() {
      Object.defineProperty(global, name, { value: undefined, writable: true, configurable: true });
      const value = load();
      Object.defineProperty(global, name, { value, writable: true, configurable: true });
      return value;
    },
    set(value) {
      Object.defineProperty(global, name, { value, writable: true, configurable: true });
    },
  });
}

function setTimer(callback, delay, args) {
  const id = runtime.nextTimer++;
  runtime.timers.push({ id, at: runtime.clock + Math.max(0, Number(delay) || 0), run: () => callback(...args) });
  return id;
}

Object.assign(global, {
  pm,
  console: consoleObject,
  require: requireModule,
  expect,
  assert,
  atob,
  btoa,
  tv4,
  test: quickTest,
  log: (...values) => consoleObject.log(...values),
  get: (key) => host.get("all", String(key)),
  set: (key, value) => host.set("runtime", String(key), toText(value)),
  unset: (key) => host.unset("runtime", String(key)),
  has: (key) => host.get("all", String(key)) !== undefined,
  env: (name) => host.env(String(name)),
  uuid: () => host.uuid(),
  setTimeout: (callback, delay, ...args) => setTimer(callback, delay, args),
  setImmediate: (callback, ...args) => setTimer(callback, 0, args),
  clearTimeout: (id) => {
    runtime.timers = runtime.timers.filter((timer) => timer.id !== id);
  },
  postman: {
    setEnvironmentVariable: (key, value) => pm.environment.set(key, value),
    getEnvironmentVariable: (key) => pm.environment.get(key),
    clearEnvironmentVariable: (key) => pm.environment.unset(key),
    clearEnvironmentVariables: () => pm.environment.clear(),
    setGlobalVariable: (key, value) => pm.globals.set(key, value),
    getGlobalVariable: (key) => pm.globals.get(key),
    clearGlobalVariable: (key) => pm.globals.unset(key),
    clearGlobalVariables: () => pm.globals.clear(),
    setNextRequest: (name) => pm.execution.setNextRequest(name),
    getResponseHeader: (name) => (pm.response ? pm.response.headers.get(name) : undefined),
    getResponseCookie: (name) => {
      const cookie = pm.cookies.one(name);
      return cookie ? { name: cookie.key, value: cookie.value } : undefined;
    },
  },
  tests: {},
  iteration: info.iteration || 0,
  data: iterationRow,
  environment: pm.environment.toObject(),
  globals: pm.globals.toObject(),
});
defineLazyGlobal("_", () => requireModule("lodash"));
defineLazyGlobal("CryptoJS", () => requireModule("crypto-js"));
global.request = bindings.request || {};
if (bindings.response) {
  const response = bindings.response;
  Object.assign(global, {
    response,
    responseBody: response.body,
    responseCode: { code: response.status, name: response.reason, detail: response.reason },
    responseHeaders: headerObject(response.header_list),
    responseTime: response.time,
    responseCookies: pm.cookies.all().map((cookie) => ({ name: cookie.key, value: cookie.value })),
  });
}

global.__lp = {
  run(body) {
    try {
      const result = body();
      if (result && typeof result.then === "function") {
        result.then(undefined, (error) => {
          if (runtime.error === undefined) runtime.error = error;
        });
      }
    } catch (error) {
      runtime.error = error;
    }
  },
  tick() {
    if (runtime.timers.length === 0) return false;
    runtime.timers.sort((left, right) => left.at - right.at || left.id - right.id);
    const timer = runtime.timers.shift();
    if (timer.at > runtime.clock) {
      host.sleep(timer.at - runtime.clock);
      runtime.clock = timer.at;
    }
    try {
      timer.run();
    } catch (error) {
      if (runtime.error === undefined) runtime.error = error;
    }
    return true;
  },
  finish() {
    for (const [name, passed] of Object.entries(global.tests || {})) host.test(name, Boolean(passed), null);
    return JSON.stringify({
      error: runtime.error === undefined ? null : errorText(runtime.error) + scriptLocation(runtime.error),
      request: bindings.request === undefined ? null : bindings.request,
    });
  },
};
