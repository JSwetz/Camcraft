## #8430 - More callback paths count their steps

**Decided.** `js_callbacks_call.rs` replaces `Function.prototype.call` and
`apply`, `Reflect.apply`, and `JSON.parse` with a
reviver. Each one calls a bound function from script code, which Boa counts.

**What changes for a post.** Each wrapper is one more script call for each
level (recursion limit 64). An argument list of more than 100,000 items is
refused. So is a function with a getter for its `name` or `length`: `bind`
reads both, and the native built-ins do not. A Proxy of a function sees these
reads.

**Second step.** `js_callbacks_more.rs` replaces the callbacks of typed
arrays, `replace` and `replaceAll` with a
function, and `JSON.stringify` with a replacer function. A typed array with its
own constructor, and a RegExp with its own `exec`, are refused by name.

**`Map` and `Set` `forEach` stay native** (audit 8297459894). Boa locks a
`Map` or a `Set` while an iterator of it lives, and releases the lock when the
collector takes the iterator. The collector can run while the `Map` or `Set`
is borrowed, and Boa then panics. A wrapper that walks one in script code needs
an iterator. Dropped: a copy of the entries first, which does not see a change
during the walk as the native method does. Their callbacks are not counted.

**A walk of a `Map` or a `Set` can still crash** (#10524, a fault of `main`):
`for...of`, the spread form, `entries()`, destructuring, `Array.from` (also with
a function, which `js_callbacks.rs` walks with `for...of`), `groupBy` and a
typed `from`. These steps change when the collector runs, not how often it
fails. Do not read this file as "a walk of a `Set` is safe".

**Named limits** (decision of sarge-coordinator: #8430 ends with these two
steps). There only the loop limit of each call applies to what is not counted.

- `Map` and `Set` `forEach` stay native, and so do `Object.groupBy` and
  `Map.groupBy`, which walk an iterator: not counted.
- `Reflect.construct` starts a function from native code: not counted.
- `match`, `matchAll`, `search` and `split` of a string start `Symbol.match`,
  `Symbol.matchAll`, `Symbol.search`, `Symbol.split` or a RegExp's own `exec`
  from native code: not counted. So is `Symbol.replace` called by hand.
- What native code starts by itself: `toString`, `valueOf`, getters, `toJSON`
  without a replacer function, Proxy traps and iterators: not counted.
- The nesting limit of 64 calls also counts the frames of a wrapper. A deep
  recursion through callbacks, or a deeply nested JSON text with a reviver or a
  replacer function, is refused where the native built-in goes on.
- Large work that `main` does is refused. At the top level: a typed `sort` of
  50,000, a walk of 900,000 elements, a `replace` with a function over 100,000
  matches, a `JSON.stringify` with a replacer over 100,000 objects. In a hook,
  where the loops of a wrapper count in one frame (limit 1,000,000): a typed
  `sort` of 100,000, a function `replace` of 400,000 matches.
- **Open: #10529.** An endless `toJSON` aborts the program in `JSON.stringify`
  with no replacer function, on `main` too. The wrapper passes that call to the
  native built-in.
- Caught throws through a wrapper use up the call stack of Boa: after about 60
  (`JSON.stringify` replacer) to 270 (`call`) of them in one evaluation (the top
  level, or one hook call) the script is refused with `exceeded maximum call
  stack length`. The native built-ins do not do this. Each hook call starts new.
- A typed `sort` asks the comparator in a different order than Boa. The result
  is the same.
- `new Promise(f)` and the `has` of a set-like argument of `Set.prototype.union`
  run uncounted. No time limit ends an endless native callback at the top
  level.
- A callable Proxy sees that a wrapper reads its `name` and `length`, and can
  count these reads (comment 8295077177). The result of a normal function is
  the same.

**Dropped.** A fixed number of arguments for `apply`: `Math.max.apply(null,
list)` is a usual form in posts.

**Cost to change later.** Small: one file, and the two go away if Boa counts
nested runs.
