//! #8430: each wrapper of [`CALL_GUARDS_JS`] gives the value of the native
//! Boa built-in, or the same kind of error.
//! Provenance: our own expressions; the native Boa result is the reference.

use super::CALL_GUARDS_JS;
use crate::post::js::limits::callbacks::tests::run;

const TABLE: &[&str] = &[
    "Object.defineProperty(Object.prototype, 'get', {configurable: true, value: 1}); Object.defineProperty(Object.prototype, 'set', {configurable: true, value: 1}); function f(a) { return a; } var r = [f.call(null, 1), f.apply(null, [2]), 'x'.replace.call('Y1.50', '50', '5'), JSON.parse('{\\\"a\\\":1}', function (k, v) { return v; })]; delete Object.prototype.get; delete Object.prototype.set; return r;",
    "Object.defineProperty(Array.prototype, '1', {configurable: true, get: function () { return 'bad'; }, set: function () {}}); function f(a, b) { return [a, b]; } var r = [f.call(null, 'good', 2), Math.max.apply(null, {length: 1, 0: 5})]; delete Array.prototype[1]; return r;",
    "function f(a, b) { return [this === undefined ? 'u' : typeof this, a, b, arguments.length]; } return [f.call(), f.call(null, 1), f.call({}, 1, 2), f.call(7, undefined, 3, 4)];",
    "function f() { 'use strict'; return [this, arguments.length]; } return [f.call(), f.call(null), f.call(7, 1), f.apply(false), f.apply('s', null), f.apply(1, undefined)];",
    "return Math.max.apply(null, [3, 9, 2]);",
    "return Math.max.apply(Math, {length: 3, 0: 1, 1: 5});",
    "function f() { return [].slice.call(arguments); } return f.apply(null, [1, , 3]);",
    "function f() { return arguments.length; } return f.apply(null, {length: '2'});",
    "return Math.max.apply(null, 5);",
    "return Math.max.apply(null, 'ab');",
    "return Function.prototype.call.call(5);",
    "return Function.prototype.apply.call({}, null, []);",
    "return Object.prototype.hasOwnProperty.call({a: 1}, 'a');",
    "return Array.prototype.slice.call([1, 2, 3], 1);",
    "Array.prototype.forEach.call({length: 2, 0: 'a', 1: 'b'}, function (v) { log.push(v); }); return log;",
    "function B() { this.x = 1; } function C() { B.call(this); } return new C();",
    "return Reflect.apply(Math.min, null, [4, 2]);",
    "return Reflect.apply(Math.min, null);",
    "return Reflect.apply(Math.min, null, null);",
    "return Reflect.apply(5, null, []);",
    "return [Function.prototype.call.name, Function.prototype.apply.name, Map.prototype.forEach.name, JSON.parse.name];",
    "var m = new Map([[1, 'a'], [2, 'b']]); m.forEach(function (v, k, map) { log.push(k, v, map === m, this.z); }, {z: 5}); return log;",
    "var m = new Map([[1, 1]]); m.forEach(function (v, k) { log.push(k); if (k < 3) m.set(k + 1, 1); if (k === 1) m.delete(1); }); return log;",
    "new Set([4, 5]).forEach(function (v, k, s) { log.push(v, k, s.size); }); return log;",
    "new Map().forEach(5); return 1;",
    "Map.prototype.forEach.call({}, function () {}); return 1;",
    "Set.prototype.forEach.call(new Map(), function () {}); return 1;",
    "return JSON.parse('[1,{\"a\":2}]');",
    "return JSON.parse('{\"a\":1,\"b\":[2,3],\"c\":{\"d\":4}}', function (k, v) { log.push(k); return typeof v === 'number' ? v * 10 : v; });",
    "return [JSON.parse('{\"a\":1,\"b\":2}', function (k, v) { return k === 'a' ? undefined : v; }), log];",
    "return JSON.parse('[1,2]', function (k, v) { return k === '0' ? undefined : v; });",
    "return JSON.parse('1', function () { return this['']; });",
    "return JSON.parse('{\"a\":1,\"b\":2}', function (k, v) { if (k === 'a') { Object.defineProperty(this, 'a', {configurable: false}); return undefined; } return v; });",
    "return JSON.parse('[1,2]', function (k, v) { if (k === '0') { Object.defineProperty(this, '0', {configurable: false}); return undefined; } return v; });",
    "return JSON.parse('{', function (k, v) { return v; });",
    "return JSON.parse('2', 5);",
];

#[test]
fn each_call_wrapper_gives_the_value_of_the_native_built_in() {
    let mut wrong = Vec::new();
    for body in TABLE {
        let (native, wrapped) = (run("", body), run(CALL_GUARDS_JS, body));
        assert!(!native.starts_with("outside") && native != "not a string", "the case itself is bad: {body}: {native}");
        if native != wrapped {
            wrong.push(format!("{body}\n   native  {native}\n   wrapper {wrapped}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), TABLE.len(), wrong.join("\n"));
}

/// `bind` reads `length` and `name`, the native built-ins do not. A getter
/// there must not run: the wrapper refuses the function by name.
#[test]
fn a_function_with_a_getter_for_name_or_length_is_refused_and_the_getter_does_not_run() {
    let refused = run("", "log.push('TypeError', 0); return log;");
    for key in ["name", "length"] {
        for start in ["f.call(null)", "f.apply(null, [])", "Reflect.apply(f, null, [])"] {
            let body = format!(
                "var n = 0; function f() {{}} Object.defineProperty(f, '{key}', {{ get: function () {{ n++; return 1; }} }}); \
                 try {{ {start}; log.push('ran'); }} catch (e) {{ log.push(e.name); }} log.push(n); return log;"
            );
            assert_eq!(run(CALL_GUARDS_JS, &body), refused, "{key}: {start}");
        }
    }
}

/// A named limit (#8430): a Proxy of a function sees that the wrapper reads
/// its `name` and `length`. The result of the call stays the native one.
#[test]
fn a_proxy_of_a_function_gives_the_native_result() {
    let body = "var p = new Proxy(function (a) { return a + 1; }, { get: function (t, k) { return t[k]; } }); \
                return [p.call(null, 1), p.apply(null, [2]), Reflect.apply(p, null, [3])];";
    assert_eq!(run(CALL_GUARDS_JS, body), run("", body));
}
