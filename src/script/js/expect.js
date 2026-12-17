class AssertionError extends Error {
  constructor(message, actual, expected) {
    super(message);
    this.name = "AssertionError";
    this.actual = actual;
    this.expected = expected;
  }
}

class Assertion {
  constructor(object, message) {
    this._object = object;
    this._message = message;
    this._flags = {};
  }

  _assert(passed, positive, negative, expected) {
    const ok = this._flags.negate ? !passed : passed;
    if (!ok) {
      const text = this._flags.negate ? negative : positive;
      throw new AssertionError(this._message ? this._message + ": " + text : text, this._object, expected);
    }
    return this;
  }

  _expect(passed, verb, expected) {
    const subject = "expected " + inspect(this._object);
    return this._assert(passed, subject + " to " + verb, subject + " not to " + verb, expected);
  }

  _target() {
    return this._flags.length ? sizeOf(this._object) : this._object;
  }

  _compare(passed, verb, expected) {
    if (this._flags.length) {
      const subject = "expected " + inspect(this._object) + " to have a length";
      return this._assert(passed, subject + " " + verb, subject + " not " + verb, expected);
    }
    return this._expect(passed, verb, expected);
  }

  _response() {
    if (!(this._object instanceof ResponseView)) {
      throw new AssertionError("expected a response object, got " + inspect(this._object));
    }
    return this._object;
  }
}

const LANGUAGE_CHAINS = [
  "to", "be", "been", "is", "that", "which", "and", "has", "have", "with",
  "at", "of", "same", "but", "does", "still", "also",
];
for (const name of LANGUAGE_CHAINS) {
  Object.defineProperty(Assertion.prototype, name, { get() { return this; } });
}

const FLAGS = { not: "negate", deep: "deep", own: "own", nested: "nested", any: "any", all: "all", ordered: "ordered" };
for (const [name, flag] of Object.entries(FLAGS)) {
  Object.defineProperty(Assertion.prototype, name, {
    get() {
      this._flags[flag] = true;
      return this;
    },
  });
}

function defineCheck(name, verb, check) {
  Object.defineProperty(Assertion.prototype, name, {
    configurable: true,
    get() {
      const description = typeof verb === "function" ? verb(this._object) : verb;
      return this._expect(check(this._object), description);
    },
  });
}

function defineMethod(names, implementation) {
  for (const name of names) {
    Object.defineProperty(Assertion.prototype, name, { value: implementation, writable: true, configurable: true });
  }
}

function defineChainable(names, implementation, chain) {
  for (const name of names) {
    Object.defineProperty(Assertion.prototype, name, {
      configurable: true,
      get() {
        const assertion = this;
        chain.call(assertion);
        const callable = function (...args) {
          return implementation.apply(assertion, args);
        };
        Object.setPrototypeOf(callable, assertion);
        return callable;
      },
    });
  }
}

const isResponse = (value) => value instanceof ResponseView;

defineCheck("ok", (value) => (isResponse(value) ? "have status code 200" : "be truthy"), (value) =>
  isResponse(value) ? value.code === 200 : Boolean(value));
defineCheck("true", "be true", (value) => value === true);
defineCheck("false", "be false", (value) => value === false);
defineCheck("null", "be null", (value) => value === null);
defineCheck("undefined", "be undefined", (value) => value === undefined);
defineCheck("NaN", "be NaN", (value) => Number.isNaN(value));
defineCheck("exist", "exist", (value) => value !== null && value !== undefined);
defineCheck("finite", "be a finite number", (value) => Number.isFinite(value));
defineCheck("empty", "be empty", (value) => sizeOf(value) === 0);
defineCheck("extensible", "be extensible", (value) => Object.isExtensible(value));
defineCheck("sealed", "be sealed", (value) => Object.isSealed(value));
defineCheck("frozen", "be frozen", (value) => Object.isFrozen(value));
defineCheck("json", "be a JSON response", (value) => isResponse(value) && value._isJson());
defineCheck("withBody", "have a body", (value) => isResponse(value) && value.text().length > 0);

const STATUS_RANGES = {
  info: [100, 199],
  success: [200, 299],
  redirection: [300, 399],
  clientError: [400, 499],
  serverError: [500, 599],
  error: [400, 599],
};
for (const [name, [low, high]] of Object.entries(STATUS_RANGES)) {
  defineCheck(name, "have a status code between " + low + " and " + high, (value) =>
    isResponse(value) && value.code >= low && value.code <= high);
}

const STATUS_CODES = {
  accepted: 202,
  withoutContent: 204,
  badRequest: 400,
  unauthorized: 401,
  forbidden: 403,
  notFound: 404,
  notAcceptable: 406,
  rateLimited: 429,
};
for (const [name, code] of Object.entries(STATUS_CODES)) {
  defineCheck(name, "have status code " + code, (value) => isResponse(value) && value.code === code);
}

defineMethod(["equal", "equals", "eq"], function (expected, message) {
  if (message) this._message = message;
  if (this._flags.deep) return this.eql(expected);
  const target = this._target();
  if (this._flags.length) return this._compare(target === expected, "of " + expected + " but got " + target, expected);
  return this._expect(target === expected, "equal " + inspect(expected), expected);
});

defineMethod(["eql", "eqls"], function (expected, message) {
  if (message) this._message = message;
  return this._expect(deepEqual(this._object, expected), "deeply equal " + inspect(expected), expected);
});

defineChainable(["a", "an"], function (type, message) {
  if (message) this._message = message;
  const expected = String(type).toLowerCase();
  const article = /^[aeiou]/.test(expected) ? "an " : "a ";
  return this._expect(typeOf(this._object) === expected, "be " + article + expected);
}, function () {});

function includes(value) {
  const object = this._object;
  const same = (left, right) => (this._flags.deep ? deepEqual(left, right) : left === right);
  if (typeof object === "string") return object.includes(String(value));
  if (Array.isArray(object)) return object.some((item) => same(item, value));
  if (object instanceof Set) return [...object].some((item) => same(item, value));
  if (object instanceof Map) return [...object.values()].some((item) => same(item, value));
  if (object !== null && typeof object === "object" && value !== null && typeof value === "object") {
    return Object.keys(value).every((key) => key in object && same(object[key], value[key]));
  }
  return false;
}

defineChainable(["include", "includes", "contain", "contains"], function (value, message) {
  if (message) this._message = message;
  return this._expect(includes.call(this, value), "include " + inspect(value), value);
}, function () {
  this._flags.contains = true;
});

defineChainable(["length", "lengthOf"], function (expected, message) {
  if (message) this._message = message;
  const size = sizeOf(this._object);
  return this._assert(
    size === expected,
    "expected " + inspect(this._object) + " to have a length of " + expected + " but got " + size,
    "expected " + inspect(this._object) + " to not have a length of " + expected,
    expected,
  );
}, function () {
  this._flags.length = true;
});

defineMethod(["above", "gt", "greaterThan"], function (bound) {
  return this._compare(this._target() > bound, "above " + bound);
});
defineMethod(["least", "gte", "greaterThanOrEqual"], function (bound) {
  return this._compare(this._target() >= bound, "at least " + bound);
});
defineMethod(["below", "lt", "lessThan"], function (bound) {
  return this._compare(this._target() < bound, "below " + bound);
});
defineMethod(["most", "lte", "lessThanOrEqual"], function (bound) {
  return this._compare(this._target() <= bound, "at most " + bound);
});
defineMethod(["within"], function (low, high) {
  const target = this._target();
  return this._compare(target >= low && target <= high, "within " + low + ".." + high);
});
defineMethod(["closeTo", "approximately"], function (expected, delta) {
  return this._expect(Math.abs(this._object - expected) <= delta, "be close to " + expected + " +/- " + delta);
});

defineMethod(["property"], function (name, ...rest) {
  const object = this._object;
  let lookup = { found: false };
  if (this._flags.nested) {
    lookup = readPath(object, name);
  } else if (object !== null && object !== undefined) {
    const present = this._flags.own ? hasOwn(Object(object), name) : name in Object(object);
    if (present) lookup = { found: true, value: object[name] };
  }
  if (rest.length === 0) {
    this._expect(lookup.found, "have " + (this._flags.own ? "own " : "") + "property " + inspect(name));
  } else {
    const expected = rest[0];
    const same = lookup.found && (this._flags.deep ? deepEqual(lookup.value, expected) : lookup.value === expected);
    const got = lookup.found ? ", but got " + inspect(lookup.value) : "";
    this._expect(same, "have property " + inspect(name) + " of " + inspect(expected) + got, expected);
  }
  if (!this._flags.negate && lookup.found) this._object = lookup.value;
  return this;
});
defineMethod(["ownProperty", "haveOwnProperty"], function (name, ...rest) {
  this._flags.own = true;
  return this.property(name, ...rest);
});
defineMethod(["nestedProperty"], function (name, ...rest) {
  this._flags.nested = true;
  return this.property(name, ...rest);
});

defineMethod(["keys", "key"], function (...keys) {
  let expected = keys;
  if (keys.length === 1 && Array.isArray(keys[0])) expected = keys[0];
  else if (keys.length === 1 && keys[0] !== null && typeof keys[0] === "object") expected = Object.keys(keys[0]);
  const object = this._object;
  const actual = object instanceof Map ? [...object.keys()] : Object.keys(Object(object));
  const present = expected.filter((key) => actual.includes(key));
  let passed;
  if (this._flags.any) passed = present.length > 0;
  else if (this._flags.contains) passed = present.length === expected.length;
  else passed = present.length === expected.length && actual.length === expected.length;
  return this._expect(passed, "have " + (this._flags.any ? "any of " : "") + "keys " + expected.map(inspect).join(", "));
});

defineMethod(["members"], function (expected) {
  const actual = Array.isArray(this._object) ? this._object : [];
  const same = (left, right) => (this._flags.deep ? deepEqual(left, right) : left === right);
  const containsAll = expected.every((item) => actual.some((candidate) => same(candidate, item)));
  let passed = containsAll;
  if (!this._flags.contains) {
    passed = containsAll && actual.length === expected.length && actual.every((item) => expected.some((candidate) => same(candidate, item)));
  }
  if (this._flags.ordered) passed = passed && expected.every((item, index) => same(actual[index], item));
  const verb = this._flags.contains ? "be a superset of " : "have the same members as ";
  return this._expect(passed, verb + inspect(expected), expected);
});

defineMethod(["oneOf"], function (list) {
  const same = (item) => (this._flags.deep ? deepEqual(item, this._object) : item === this._object);
  return this._expect(list.some(same), "be one of " + inspect(list));
});
defineMethod(["match", "matches"], function (pattern) {
  return this._expect(pattern.test(String(this._object)), "match " + String(pattern));
});
defineMethod(["string"], function (text) {
  return this._expect(String(this._object).includes(text), "contain " + inspect(text));
});
defineMethod(["instanceOf", "instanceof"], function (constructor) {
  return this._expect(this._object instanceof constructor, "be an instance of " + (constructor.name || "the constructor"));
});
defineMethod(["satisfy", "satisfies"], function (predicate) {
  return this._expect(Boolean(predicate(this._object)), "satisfy " + inspect(predicate));
});
defineMethod(["throw", "throws", "Throw"], function (expected) {
  let thrown;
  let didThrow = false;
  try {
    this._object();
  } catch (error) {
    didThrow = true;
    thrown = error;
  }
  let passed = didThrow;
  if (didThrow && expected !== undefined) {
    const message = thrown instanceof Error ? thrown.message : String(thrown);
    if (typeof expected === "string") passed = message.includes(expected);
    else if (expected instanceof RegExp) passed = expected.test(message);
    else if (typeof expected === "function") passed = thrown instanceof expected;
  }
  return this._expect(passed, "throw" + (expected === undefined ? "" : " " + inspect(expected)));
});
defineMethod(["respondTo", "respondsTo"], function (method) {
  return this._expect(typeof Object(this._object)[method] === "function", "respond to " + inspect(method));
});

defineMethod(["status"], function (expected) {
  const response = this._response();
  const passed = typeof expected === "number" ? response.code === expected : response.status === expected;
  return this._assert(
    passed,
    "expected response to have status code " + inspect(expected) + " but got " + response.code,
    "expected response to not have status code " + inspect(expected),
    expected,
  );
});
defineMethod(["statusCode", "code"], function (expected) {
  return this.status(Number(expected));
});
defineMethod(["reason"], function (expected) {
  const response = this._response();
  return this._expect(response.status === expected, "have status reason " + inspect(expected));
});
defineMethod(["header"], function (name, ...rest) {
  const response = this._response();
  const present = response.headers.has(name);
  if (rest.length === 0) {
    return this._assert(
      present,
      "expected response to have header with key " + inspect(name),
      "expected response to not have header with key " + inspect(name),
    );
  }
  const expected = rest[0];
  const actual = response.headers.get(name);
  const passed = present && (expected instanceof RegExp ? expected.test(actual) : actual === expected);
  return this._assert(
    passed,
    "expected response to have header " + inspect(name) + " with value " + inspect(expected) + ", got " + inspect(actual),
    "expected response to not have header " + inspect(name) + " with value " + inspect(expected),
    expected,
  );
});
defineMethod(["body"], function (...args) {
  const response = this._response();
  const text = response.text();
  if (args.length === 0) return this._expect(text.length > 0, "have a body");
  const expected = args[0];
  let passed;
  if (expected instanceof RegExp) passed = expected.test(text);
  else if (typeof expected === "string") passed = text === expected;
  else passed = response._isJson() && deepEqual(response.json(), expected);
  return this._assert(passed, "expected response body to equal " + inspect(expected), "expected response body to not equal " + inspect(expected), expected);
});
defineMethod(["jsonBody"], function (...args) {
  const response = this._response();
  if (!response._isJson()) {
    return this._assert(false, "expected response body to be valid JSON", "expected response body not to be valid JSON");
  }
  const body = response.json();
  if (args.length === 0) return this._assert(true, "", "expected response body not to be valid JSON");
  if (typeof args[0] !== "string") {
    return this._assert(deepEqual(body, args[0]), "expected response body to equal " + inspect(args[0]), "expected response body to not equal " + inspect(args[0]), args[0]);
  }
  const lookup = readPath(body, args[0]);
  if (args.length === 1) {
    return this._assert(lookup.found, "expected response body to have path " + inspect(args[0]), "expected response body not to have path " + inspect(args[0]));
  }
  const passed = lookup.found && deepEqual(lookup.value, args[1]);
  return this._assert(
    passed,
    "expected response body to have " + inspect(args[0]) + " of " + inspect(args[1]) + (lookup.found ? ", got " + inspect(lookup.value) : ""),
    "expected response body not to have " + inspect(args[0]) + " of " + inspect(args[1]),
    args[1],
  );
});
defineMethod(["jsonSchema"], function (schema) {
  const response = this._response();
  const errors = response._isJson() ? validateSchema(response.json(), schema) : ["response body is not valid JSON"];
  return this._assert(errors.length === 0, "expected response to match the schema: " + errors.join("; "), "expected response not to match the schema");
});
defineMethod(["responseTime"], function () {
  this._object = this._response().responseTime;
  return this;
});

function expect(value, message) {
  return new Assertion(value, message);
}
expect.fail = function (actual, expected, message) {
  const text = arguments.length === 1 ? String(actual) : message || "expected " + inspect(actual) + " to equal " + inspect(expected);
  throw new AssertionError(text, actual, expected);
};

function assert(condition, message) {
  if (!condition) throw new AssertionError(message || "assertion failed", condition, true);
}
const check = (value, message) => new Assertion(value, message);
Object.assign(assert, {
  ok: (value, message) => assert(value, message || "expected " + inspect(value) + " to be truthy"),
  isOk: (value, message) => assert(value, message || "expected " + inspect(value) + " to be truthy"),
  notOk: (value, message) => assert(!value, message || "expected " + inspect(value) + " to be falsy"),
  isNotOk: (value, message) => assert(!value, message || "expected " + inspect(value) + " to be falsy"),
  equal: (actual, expected, message) =>
    assert(actual == expected, message || "expected " + inspect(actual) + " to equal " + inspect(expected)),
  notEqual: (actual, expected, message) =>
    assert(actual != expected, message || "expected " + inspect(actual) + " to not equal " + inspect(expected)),
  strictEqual: (actual, expected, message) => check(actual, message).to.equal(expected),
  notStrictEqual: (actual, expected, message) => check(actual, message).to.not.equal(expected),
  deepEqual: (actual, expected, message) => check(actual, message).to.eql(expected),
  notDeepEqual: (actual, expected, message) => check(actual, message).to.not.eql(expected),
  isTrue: (value, message) => check(value, message).to.be.true,
  isFalse: (value, message) => check(value, message).to.be.false,
  isNull: (value, message) => check(value, message).to.be.null,
  isNotNull: (value, message) => check(value, message).to.not.be.null,
  isUndefined: (value, message) => check(value, message).to.be.undefined,
  isDefined: (value, message) => check(value, message).to.not.be.undefined,
  exists: (value, message) => check(value, message).to.exist,
  notExists: (value, message) => check(value, message).to.not.exist,
  isArray: (value, message) => check(value, message).to.be.an("array"),
  isObject: (value, message) => check(value, message).to.be.an("object"),
  isString: (value, message) => check(value, message).to.be.a("string"),
  isNumber: (value, message) => check(value, message).to.be.a("number"),
  isBoolean: (value, message) => check(value, message).to.be.a("boolean"),
  isFunction: (value, message) => check(value, message).to.be.a("function"),
  typeOf: (value, type, message) => check(value, message).to.be.a(type),
  instanceOf: (value, constructor, message) => check(value, message).to.be.instanceOf(constructor),
  include: (haystack, needle, message) => check(haystack, message).to.include(needle),
  notInclude: (haystack, needle, message) => check(haystack, message).to.not.include(needle),
  match: (value, pattern, message) => check(value, message).to.match(pattern),
  notMatch: (value, pattern, message) => check(value, message).to.not.match(pattern),
  property: (object, name, message) => check(object, message).to.have.property(name),
  propertyVal: (object, name, value, message) => check(object, message).to.have.property(name, value),
  lengthOf: (value, length, message) => check(value, message).to.have.lengthOf(length),
  isEmpty: (value, message) => check(value, message).to.be.empty,
  isNotEmpty: (value, message) => check(value, message).to.not.be.empty,
  isAbove: (value, bound, message) => check(value, message).to.be.above(bound),
  isBelow: (value, bound, message) => check(value, message).to.be.below(bound),
  isAtLeast: (value, bound, message) => check(value, message).to.be.at.least(bound),
  isAtMost: (value, bound, message) => check(value, message).to.be.at.most(bound),
  oneOf: (value, list, message) => check(value, message).to.be.oneOf(list),
  hasAllKeys: (object, keys, message) => check(object, message).to.have.all.keys(keys),
  hasAnyKeys: (object, keys, message) => check(object, message).to.have.any.keys(keys),
  sameMembers: (actual, expected, message) => check(actual, message).to.have.members(expected),
  sameDeepMembers: (actual, expected, message) => check(actual, message).to.have.deep.members(expected),
  throws: (callback, expected, message) => check(callback, message).to.throw(expected),
  doesNotThrow: (callback, message) => check(callback, message).to.not.throw(),
  fail: (message) => {
    throw new AssertionError(message || "assert.fail()");
  },
});
