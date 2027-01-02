//! Pure-JS replacements for the remaining built-ins that are given a script
//! function (#8430): the callbacks of typed arrays, `String.prototype.replace`
//! and `replaceAll` with a function,
//! and `JSON.stringify` with a replacer function.
//!
//! The rule of `js_callbacks.rs` holds here too: a wrapper gives the value of
//! the native built-in, or it throws. It starts a function with
//! `Reflect.apply`, which `js_callbacks_call.rs` (loaded before) counts.
//!
//! Provenance: original JS from the public ECMAScript text (ECMA-262,
//! "Properties of the %TypedArray% Prototype Object", `String.prototype.replace`, `RegExp.prototype[@@replace]` and
//! `JSON.stringify`).

pub(crate) const MORE_GUARDS_JS: &str = r#"
(function () {
  "use strict";
  var _call = Reflect.nativeCall || Function.prototype.call, _apply = Reflect.apply;
  delete Reflect.nativeCall;
  var _Array = Array, _RegExp = RegExp, _TypeError = TypeError;
  var _isArray = Array.isArray, _from = Array.from, _keys = Object.keys, _create = Object.create;
  var _defineProperty = Object.defineProperty, _descriptor = Object.getOwnPropertyDescriptor;
  var _protoOf = Object.getPrototypeOf, _floor = Math.floor, _min = Math.min, _max = Math.max;
  var _finite = Number.isFinite, _Number = Number, _String = String;
  var _iterator = Symbol.iterator, _replace = Symbol.replace, _match = Symbol.match;
  var _bindCall = _call.bind(Function.prototype.bind, _call);
  var _tag = _bindCall(Object.prototype.toString);
  var _slice = _bindCall(String.prototype.slice), _indexOf = _bindCall(String.prototype.indexOf);
  var _codePointAt = _bindCall(String.prototype.codePointAt);
  var _join = _bindCall(Array.prototype.join);
  var _booleanOf = _bindCall(Boolean.prototype.valueOf), _bigintOf = _bindCall(BigInt.prototype.valueOf);
  var _numberOf = _bindCall(Number.prototype.valueOf), _stringOf = _bindCall(String.prototype.valueOf);
  // A `toStringTag` can name any kind; only the slot makes a boxed value.
  function boxed(valueOf, o) {
    try { valueOf(o); return true; } catch (e) { return false; }
  }
  function def(target, name, fn) {
    _defineProperty(fn, "name", { value: name, configurable: true });
    _defineProperty(target, name, { value: fn, writable: true, enumerable: false, configurable: true });
  }
  function put(target, key, value) {
    _defineProperty(target, key, { __proto__: null, value: value, writable: true, enumerable: true, configurable: true });
  }
  function needFunction(fn, name) {
    if (typeof fn !== "function") throw new _TypeError(name + " callback is not a function");
    return fn;
  }

  // Typed arrays.
  var proto = _protoOf(Int8Array.prototype), base = _protoOf(Int8Array);
  var lengthOf = _bindCall(_descriptor(proto, "length").get);
  var kindOf = _bindCall(_descriptor(proto, Symbol.toStringTag).get);
  var ctors = _create(null);
  [Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array, Int32Array, Uint32Array,
    Float32Array, Float64Array].forEach(function (C) { ctors[C.name] = C; });
  if (typeof BigInt64Array === "function") { ctors.BigInt64Array = BigInt64Array; ctors.BigUint64Array = BigUint64Array; }
  // The length of a typed array; anything else is refused, as natively.
  function typed(o) {
    if (kindOf(o) === undefined) throw new _TypeError("the object is not a typed array");
    return lengthOf(o);
  }
  // The constructor of `map` and `filter`: a subclass or another species is refused.
  function kind(o) {
    var C = ctors[kindOf(o)];
    if (C === undefined || o.constructor !== C) throw new _TypeError("post script: this typed array has its own constructor");
    return C;
  }
  function walk(name, body) {
    // One declared parameter, as the native method has (also below).
    def(proto, name, function (fn) {
      var thisArg = arguments[1];
      var len = typed(this);
      needFunction(fn, name);
      return body(this, len, function (v, k, o) { return _apply(fn, thisArg, [v, k, o]); });
    });
  }
  walk("forEach", function (o, len, f) { for (var k = 0; k < len; k++) f(o[k], k, o); });
  walk("some", function (o, len, f) { for (var k = 0; k < len; k++) if (f(o[k], k, o)) return true; return false; });
  walk("every", function (o, len, f) { for (var k = 0; k < len; k++) if (!f(o[k], k, o)) return false; return true; });
  walk("find", function (o, len, f) { for (var k = 0; k < len; k++) { var v = o[k]; if (f(v, k, o)) return v; } });
  walk("findIndex", function (o, len, f) { for (var k = 0; k < len; k++) if (f(o[k], k, o)) return k; return -1; });
  walk("findLast", function (o, len, f) { for (var k = len - 1; k >= 0; k--) { var v = o[k]; if (f(v, k, o)) return v; } });
  walk("findLastIndex", function (o, len, f) { for (var k = len - 1; k >= 0; k--) if (f(o[k], k, o)) return k; return -1; });
  walk("map", function (o, len, f) {
    var C = kind(o), out = new C(len);
    for (var k = 0; k < len; k++) out[k] = f(o[k], k, o);
    return out;
  });
  walk("filter", function (o, len, f) {
    var kept = [], n = 0;
    for (var k = 0; k < len; k++) { var v = o[k]; if (f(v, k, o)) put(kept, n++, v); }
    var C = kind(o), out = new C(n);
    for (var i = 0; i < n; i++) out[i] = kept[i];
    return out;
  });
  function reducer(name, step) {
    def(proto, name, function (fn) {
      var init = arguments[1];
      var len = typed(this);
      needFunction(fn, name);
      var k = step > 0 ? 0 : len - 1, acc;
      if (arguments.length > 1) acc = init;
      else {
        if (len === 0) throw new _TypeError("reduce of an empty array with no initial value");
        acc = this[k];
        k += step;
      }
      for (; k >= 0 && k < len; k += step) acc = _apply(fn, undefined, [acc, this[k], k, this]);
      return acc;
    });
  }
  reducer("reduce", 1);
  reducer("reduceRight", -1);
  // Stable merge sort; only "less than 0" counts, as natively.
  function sorted(o, len, fn) {
    var a = new _Array(len), b = new _Array(len);
    // Own elements from the start: a setter on `Array.prototype` never runs.
    for (var i = 0; i < len; i++) { put(a, i, o[i]); put(b, i, 0); }
    for (var width = 1; width < len; width *= 2) {
      for (var lo = 0; lo < len; lo += 2 * width) {
        var mid = _min(lo + width, len), hi = _min(lo + 2 * width, len);
        var x = lo, y = mid, k = lo;
        while (x < mid && y < hi) b[k++] = +_apply(fn, undefined, [a[y], a[x]]) < 0 ? a[y++] : a[x++];
        while (x < mid) b[k++] = a[x++];
        while (y < hi) b[k++] = a[y++];
      }
      var t = a; a = b; b = t;
    }
    return a;
  }
  ["sort", "toSorted"].forEach(function (name) {
    var native = _descriptor(proto, name);
    if (native === undefined) return;
    var nativeCall = _bindCall(native.value);
    def(proto, name, function (fn) {
      if (fn === undefined) return nativeCall(this);
      needFunction(fn, name);
      var len = typed(this);
      var out = name === "sort" ? this : new (ctors[kindOf(this)])(len);
      var values = sorted(this, len, fn);
      for (var i = 0; i < len; i++) out[i] = values[i];
      return out;
    });
  });
  var nativeFrom = base.from;
  def(base, "from", function (source) {
    var fn = arguments[1], thisArg = arguments[2];
    if (fn === undefined) return _apply(nativeFrom, this, [source]);
    needFunction(fn, "from");
    var values = _from(source), len = values.length, out = new this(len);
    for (var k = 0; k < len; k++) out[k] = _apply(fn, thisArg, [values[k], k]);
    return out;
  });

  // replace and replaceAll with a function.
  var nativeRegReplace = _RegExp.prototype[_replace], nativeExec = _RegExp.prototype.exec;
  var execOf = _bindCall(nativeExec);
  function advance(s, i, unicode) {
    return i + (unicode && _codePointAt(s, i) > 0xffff ? 2 : 1);
  }
  function regReplace(re, s, fn, global, unicode) {
    if (global) re.lastIndex = 0;
    var found = [], n = 0;
    for (;;) {
      var r = execOf(re, s);
      if (r === null) break;
      put(found, n++, r);
      if (!global) break;
      if (r[0] === "") re.lastIndex = advance(s, _Number(re.lastIndex), unicode);
    }
    var out = "", next = 0;
    for (var i = 0; i < n; i++) {
      var m = found[i], matched = m[0];
      var at = _max(_min(m.index, s.length), 0);
      var args = [], a = 0;
      for (var c = 0; c < m.length; c++) put(args, a++, m[c]);
      put(args, a++, at);
      put(args, a++, s);
      if (m.groups !== undefined) put(args, a++, m.groups);
      var text = `${_apply(fn, undefined, args)}`;
      if (at >= next) {
        out += _slice(s, next, at) + text;
        next = at + matched.length;
      }
    }
    return out + _slice(s, next);
  }
  function replacer(name, all) {
    var nativeCall = _bindCall(String.prototype[name]);
    def(String.prototype, name, function (search, value) {
      if (this === null || this === undefined) throw new _TypeError(name + " of null or undefined");
      if (typeof value !== "function") return nativeCall(this, search, value);
      if (search !== null && (typeof search === "object" || typeof search === "function")) {
        var match = search[_match];
        var isRegExp = match !== undefined ? !!match : _tag(search) === "[object RegExp]";
        if (all && isRegExp && _indexOf(`${search.flags}`, "g") < 0) throw new _TypeError("replaceAll needs a global RegExp");
        var own = search[_replace];
        if (own !== undefined && own !== null) {
          if (own !== nativeRegReplace) return _apply(own, search, [this, value]);
          if (search.exec !== nativeExec) throw new _TypeError("post script: this RegExp has its own exec");
          var flags = `${search.flags}`;
          return regReplace(search, `${this}`, value, _indexOf(flags, "g") >= 0, _indexOf(flags, "u") >= 0 || _indexOf(flags, "v") >= 0);
        }
      }
      var s = `${this}`, needle = `${search}`, out = "", next = 0;
      var at = _indexOf(s, needle);
      while (at >= 0) {
        out += _slice(s, next, at) + `${_apply(value, undefined, [needle, at, s])}`;
        next = at + needle.length;
        if (!all) break;
        var from = at + _max(needle.length, 1);
        at = from > s.length ? -1 : _indexOf(s, needle, from);
      }
      return out + _slice(s, next);
    });
  }
  replacer("replace", false);
  replacer("replaceAll", true);

  // JSON.stringify with a replacer function (SerializeJSONProperty).
  var nativeStringify = JSON.stringify;
  function serialize(state, holder, key, indent) {
    var value = holder[key];
    if (value !== null && (typeof value === "object" || typeof value === "bigint")) {
      var toJSON = value.toJSON;
      if (typeof toJSON === "function") value = _apply(toJSON, value, [key]);
    }
    value = _apply(state.fn, holder, [key, value]);
    if (value !== null && typeof value === "object") {
      var tag = _tag(value);
      if (tag === "[object Number]" && boxed(_numberOf, value)) value = _Number(value);
      else if (tag === "[object String]" && boxed(_stringOf, value)) value = `${value}`;
      else if (tag === "[object Boolean]" && boxed(_booleanOf, value)) value = _booleanOf(value);
      else if (tag === "[object BigInt]" && boxed(_bigintOf, value)) value = _bigintOf(value);
    }
    if (value === null || typeof value === "boolean") return `${value}`;
    if (typeof value === "string") return nativeStringify(value);
    if (typeof value === "number") return _finite(value) ? `${value}` : "null";
    if (typeof value === "bigint") throw new _TypeError("cannot serialize a BigInt to JSON");
    if (typeof value !== "object") return undefined;
    for (var s = 0; s < state.stack.length; s++) {
      if (state.stack[s] === value) throw new _TypeError("cyclic object value");
    }
    put(state.stack, state.stack.length, value);
    var inner = indent + state.gap, parts = [], n = 0, array = _isArray(value);
    if (array) {
      var len = value.length;
      for (var i = 0; i < len; i++) {
        var item = serialize(state, value, _String(i), inner);
        put(parts, n++, item === undefined ? "null" : item);
      }
    } else {
      var names = _keys(value);
      for (var j = 0; j < names.length; j++) {
        var member = serialize(state, value, names[j], inner);
        if (member !== undefined) put(parts, n++, nativeStringify(names[j]) + (state.gap === "" ? ":" : ": ") + member);
      }
    }
    state.stack.length -= 1;
    var open = array ? "[" : "{", close = array ? "]" : "}";
    if (n === 0) return open + close;
    if (state.gap === "") return open + _join(parts, ",") + close;
    return open + "\n" + inner + _join(parts, ",\n" + inner) + "\n" + indent + close;
  }
  def(JSON, "stringify", function (value, fn, space) {
    if (typeof fn !== "function") return nativeStringify(value, fn, space);
    if (space !== null && typeof space === "object") {
      var tag = _tag(space);
      if (tag === "[object Number]") space = _Number(space);
      else if (tag === "[object String]") space = `${space}`;
    }
    var gap = "";
    if (typeof space === "number") {
      for (var i = 0; i < _min(10, _floor(space)); i++) gap += " ";
    } else if (typeof space === "string") gap = _slice(space, 0, 10);
    var root = {};
    put(root, "", value);
    return serialize({ fn: fn, gap: gap, stack: [] }, root, "", "");
  });
})();
"#;

#[cfg(test)]
#[path = "js_callbacks_more_tests.rs"]
mod tests;
