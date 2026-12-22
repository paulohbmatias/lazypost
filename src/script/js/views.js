function normalizeItem(item, value) {
  if (typeof item === "string" && value !== undefined) return { key: item, value };
  if (typeof item === "string") {
    const index = item.indexOf(":");
    return index < 0 ? { key: item.trim(), value: "" } : { key: item.slice(0, index).trim(), value: item.slice(index + 1).trim() };
  }
  return { key: String(item.key), value: item.value };
}

class PropertyList {
  constructor(store, caseInsensitive) {
    this._store = store;
    this._caseInsensitive = caseInsensitive;
  }

  _matches(entry, name) {
    const wanted = String(name);
    return this._caseInsensitive ? entry.key.toLowerCase() === wanted.toLowerCase() : entry.key === wanted;
  }

  _find(name) {
    for (let index = this._store.length - 1; index >= 0; index -= 1) {
      if (this._matches(this._store[index], name)) return this._store[index];
    }
    return undefined;
  }

  get(name) {
    const entry = this._find(name);
    return entry === undefined ? undefined : entry.value;
  }

  one(name) {
    const entry = this._find(name);
    return entry === undefined ? undefined : { key: entry.key, value: entry.value };
  }

  has(name, value) {
    return this._store.some((entry) => this._matches(entry, name) && (value === undefined || entry.value === value));
  }

  all() {
    return this._store.map((entry) => ({ key: entry.key, value: entry.value }));
  }

  toObject() {
    const object = {};
    for (const entry of this._store) object[entry.key] = entry.value;
    return object;
  }

  count() {
    return this._store.length;
  }

  each(callback) {
    this.all().forEach(callback);
  }

  map(callback) {
    return this.all().map(callback);
  }

  filter(callback) {
    return this.all().filter(callback);
  }

  find(callback) {
    return this.all().find(callback);
  }

  reduce(callback, initial) {
    return this.all().reduce(callback, initial);
  }

  idx(index) {
    return this.all()[index];
  }

  add(item, value) {
    const entry = normalizeItem(item, value);
    this._store.push({ key: entry.key, value: toText(entry.value) });
  }

  upsert(item, value) {
    const entry = normalizeItem(item, value);
    const existing = this._find(entry.key);
    if (existing === undefined) {
      this._store.push({ key: entry.key, value: toText(entry.value) });
    } else {
      existing.key = entry.key;
      existing.value = toText(entry.value);
    }
  }

  remove(predicate) {
    const kept = this._store.filter((entry) =>
      typeof predicate === "function" ? !predicate({ key: entry.key, value: entry.value }) : !this._matches(entry, predicate));
    this._store.splice(0, this._store.length, ...kept);
  }

  clear() {
    this._store.splice(0, this._store.length);
  }

  toString() {
    return this.all().map((entry) => entry.key + ": " + entry.value).join("\n");
  }

  toJSON() {
    return this.all();
  }
}

class UrlView {
  constructor(data) {
    this._data = data;
    if (!Array.isArray(data.query)) data.query = [];
    this.query = new PropertyList(data.query, false);
  }

  toString() {
    const pairs = this._data.query;
    if (pairs.length === 0) return this._data.url;
    const query = pairs.map((entry) => encodeURIComponent(entry.key) + "=" + encodeURIComponent(entry.value)).join("&");
    return this._data.url + (this._data.url.includes("?") ? "&" : "?") + query;
  }

  update(value) {
    this._data.url = String(value);
  }

  addQueryParams(params) {
    const list = typeof params === "string"
      ? params.split("&").filter(Boolean).map((pair) => {
        const [key, ...rest] = pair.split("=");
        return { key: decodeURIComponent(key), value: decodeURIComponent(rest.join("=")) };
      })
      : [].concat(params);
    for (const item of list) this.query.upsert(item);
  }

  removeQueryParams(params) {
    for (const param of [].concat(params)) this.query.remove(typeof param === "string" ? param : param.key);
  }

  _parts() {
    const match = /^(?:([a-z][a-z0-9+.-]*):)?\/\/([^/?#]*)([^?#]*)(?:\?([^#]*))?/i.exec(this.toString());
    return match
      ? { protocol: match[1] || "", host: match[2], path: match[3] || "/", query: match[4] || "" }
      : { protocol: "", host: "", path: this.toString(), query: "" };
  }

  getHost() {
    return this._parts().host;
  }

  getPath() {
    return this._parts().path;
  }

  getPathWithQuery() {
    const parts = this._parts();
    return parts.query ? parts.path + "?" + parts.query : parts.path;
  }

  getQueryString() {
    return this._parts().query;
  }

  getRaw() {
    return this.toString();
  }

  get protocol() {
    return this._parts().protocol;
  }

  get host() {
    return this.getHost().split(".");
  }

  get path() {
    return this.getPath().split("/").filter(Boolean);
  }

  toJSON() {
    return this.toString();
  }
}

class BodyView {
  constructor(data) {
    this._data = data;
  }

  get mode() {
    return this._data.body === null || this._data.body === undefined ? undefined : "raw";
  }

  get raw() {
    const body = this._data.body;
    if (body === null || body === undefined) return undefined;
    return typeof body === "string" ? body : JSON.stringify(body);
  }

  set raw(value) {
    this._data.body = toText(value);
  }

  update(value) {
    if (value !== null && typeof value === "object" && hasOwn(value, "raw")) this._data.body = toText(value.raw);
    else this._data.body = value;
  }

  isEmpty() {
    return !this.raw;
  }

  toString() {
    return this.raw || "";
  }

  toJSON() {
    return { mode: this.mode, raw: this.raw };
  }
}

class RequestView {
  constructor(data) {
    this._data = data;
    if (!Array.isArray(data.headers)) data.headers = [];
    this.headers = new PropertyList(data.headers, true);
  }

  get id() {
    return this._data.id || "";
  }

  get name() {
    return this._data.name || "";
  }

  get method() {
    return this._data.method;
  }

  set method(value) {
    this._data.method = String(value).toUpperCase();
  }

  get url() {
    return new UrlView(this._data);
  }

  set url(value) {
    this._data.url = String(value);
  }

  get body() {
    return new BodyView(this._data);
  }

  set body(value) {
    new BodyView(this._data).update(value);
  }

  addHeader(item, value) {
    this.headers.add(item, value);
  }

  upsertHeader(item, value) {
    this.headers.upsert(item, value);
  }

  removeHeader(name) {
    this.headers.remove(name);
  }

  getHeaders() {
    return this.headers.toObject();
  }

  toJSON() {
    return { method: this.method, url: this.url.toString(), header: this.headers.all(), body: this.body.toJSON() };
  }
}

function headerEntries(pairs) {
  return (pairs || []).map(([key, value]) => ({ key, value }));
}

function headerObject(pairs) {
  const headers = {};
  for (const [key, value] of pairs || []) {
    const existing = Object.keys(headers).find((name) => name.toLowerCase() === key.toLowerCase());
    if (existing === undefined) headers[key] = value;
    else headers[existing] += ", " + value;
  }
  return headers;
}

function cookieList(pairs) {
  const cookies = [];
  for (const [key, value] of pairs || []) {
    if (key.toLowerCase() !== "set-cookie") continue;
    const pair = value.split(";")[0];
    const index = pair.indexOf("=");
    if (index > 0) cookies.push({ key: pair.slice(0, index).trim(), value: pair.slice(index + 1).trim() });
  }
  return new PropertyList(cookies, false);
}

class ResponseView {
  constructor(data) {
    this._data = data;
    this.code = data.status;
    this.status = data.reason;
    this.responseTime = data.time;
    this.responseSize = data.size;
    this.messages = data.messages || [];
    this.headers = new PropertyList(headerEntries(data.header_list), true);
    this.cookies = cookieList(data.header_list);
  }

  text() {
    return this._data.body;
  }

  json() {
    return JSON.parse(this._data.body);
  }

  reason() {
    return this._data.reason;
  }

  size() {
    return { body: this._data.size, header: 0, total: this._data.size };
  }

  _isJson() {
    try {
      JSON.parse(this._data.body);
      return true;
    } catch (error) {
      return false;
    }
  }

  get to() {
    return new Assertion(this).to;
  }

  get be() {
    return new Assertion(this).be;
  }

  get have() {
    return new Assertion(this).have;
  }

  get not() {
    return new Assertion(this).not;
  }

  toJSON() {
    return { code: this.code, status: this.status, header: this.headers.all(), body: this.text(), responseTime: this.responseTime };
  }
}
