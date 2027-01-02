//! #8430: each wrapper of [`MORE_GUARDS_JS`] gives the value of the native
//! Boa built-in, or the same kind of error.
//! Provenance: our own expressions; the native Boa result is the reference.

use super::MORE_GUARDS_JS;
use crate::post::js::limits::callbacks::tests::run;

const TABLE: &[&str] = &[
    "return ['Number', 'String', 'Boolean', 'BigInt'].map(function (t) { var o = {q: 1}; o[Symbol.toStringTag] = t; return JSON.stringify([o], function (k, v) { return v; }); });",
    "Object.defineProperty(Object.prototype, 'get', {configurable: true, value: 1}); Object.defineProperty(Object.prototype, 'set', {configurable: true, value: 1}); var r = [new Int8Array([2, 1]).map(function (v) { return v; })[0], 'a'.replace('a', 'b'), JSON.stringify({a: 1}, function (k, v) { return v; })]; delete Object.prototype.get; delete Object.prototype.set; return r;",
    "var p = Object.getPrototypeOf(Int8Array.prototype); return ['forEach', 'some', 'every', 'find', 'findIndex', 'findLast', 'findLastIndex', 'map', 'filter', 'reduce', 'reduceRight', 'sort', 'toSorted'].map(function (n) { return p[n] && p[n].length; });",
    "return [Int8Array.from.length, String.prototype.replace.length, String.prototype.replaceAll.length, JSON.stringify.length];",
    "var a = new Float64Array([3, 1, 2]); a.forEach(function (v, i, o) { log.push(v, i, o === a, this.z); }, {z: 5}); return log;",
    "var a = new Int16Array([3, 1, 2]); return [a.some(function (v) { return v > 2; }), a.every(function (v) { return v > 1; }), a.find(function (v) { return v < 3; }), a.findIndex(function (v) { return v > 9; })];",
    "var a = new Uint8Array([3, 1, 2]); return [a.findLast(function (v) { return v > 0; }), a.findLastIndex(function (v) { return v === 3; })];",
    "return Array.prototype.slice.call(new Int8Array([1, 2, 100]).map(function (v) { return v * 2; }));",
    "return Array.prototype.slice.call(new Int32Array([1, 2, 3, 4]).filter(function (v) { return v % 2 === 0; }));",
    "var a = new Float32Array([1, 2, 4]); return [a.reduce(function (p, v) { return p + '|' + v; }), a.reduceRight(function (p, v) { return p + '|' + v; }, 0)];",
    "return new Int8Array(0).reduce(function () {});",
    "var a = new Float64Array([3, -1, 2, 10]); var r = a.sort(function (x, y) { return x - y; }); return [r === a, Array.prototype.slice.call(a)];",
    "var a = new Int16Array([3, 1, 2]); var r = a.toSorted(function (x, y) { return y - x; }); return [Array.prototype.slice.call(r), Array.prototype.slice.call(a)];",
    "return Array.prototype.slice.call(new Int32Array([3, 10, 2]).sort());",
    "return Array.prototype.slice.call(Float64Array.from([1, 2], function (v, i) { return v * 10 + i; }));",
    "return Array.prototype.slice.call(Int8Array.from(new Set([4, 5])));",
    "Float64Array.prototype.forEach.call([1], function () {}); return 1;",
    "new Int8Array(1).forEach(5); return 1;",
    "return 'a1b22'.replace(/\\d+/g, function (m, at, s) { log.push(at, s); return '<' + m + '>'; });",
    "return 'a1b22'.replace(/[a-z](\\d)/, function (m, d) { return d + m + this; });",
    "return 'ab'.replace(/x*/g, function () { return '-'; });",
    "return 'k=v'.replace(/(?<key>\\w)=(?<val>\\w)/, function () { var g = arguments[arguments.length - 1]; return g.val + '=' + g.key; });",
    "return ['aaa'.replace('a', function (m, at) { return at + m; }), 'aaa'.replaceAll('a', function (m, at) { return at; }), 'ab'.replaceAll('', function () { return '.'; })];",
    "return ['aXa'.replace('X', '$&$&'), 'aXa'.replaceAll(/a/g, 'b'), 'abc'.replace('z', function () { return 'q'; })];",
    "return 'aa'.replaceAll(/a/, function () { return ''; });",
    "return String.prototype.replace.call(null, 'a', function () {});",
    "return JSON.stringify({a: 1, b: [2, 'x', undefined, null, NaN], c: {d: true}, e: undefined, f: function () {}}, function (k, v) { log.push(k); return v; });",
    "return JSON.stringify({a: 1, b: [2], c: {}, d: []}, function (k, v) { return typeof v === 'number' ? v * 2 : v; }, 2);",
    "return JSON.stringify([new Number(3), new String('s'), new Boolean(false), {toJSON: function (k) { return 'j' + k; }}], function (k, v) { return v; }, '\\t');",
    "return JSON.stringify(1, function () { return undefined; });",
    "var o = {}; o.o = o; return JSON.stringify(o, function (k, v) { return v; });",
    "return JSON.stringify({a: 1, b: 2}, ['a'], 1);",
];

#[test]
fn each_further_wrapper_gives_the_value_of_the_native_built_in() {
    let mut wrong = Vec::new();
    for body in TABLE {
        let (native, wrapped) = (run("", body), run(MORE_GUARDS_JS, body));
        assert!(!native.starts_with("outside") && native != "not a string", "the case itself is bad: {body}: {native}");
        if native != wrapped {
            wrong.push(format!("{body}\n   native  {native}\n   wrapper {wrapped}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), TABLE.len(), wrong.join("\n"));
}
