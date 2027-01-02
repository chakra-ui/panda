---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Fix styles lost at build time that the runtime keeps.

- `css({ color: 'red' }, { color: undefined })` keeps `red`. The same goes for `null`.
- `css.raw(a, b)` inside another style keeps both arguments.

With `transform: true`:

- `<Box css={{ color: props.color, bg: 'red' }} />` no longer drops `color`.
- `css.raw(a, active && b)` no longer ignores the condition.
- `css({ backgroundColor: active ? 'red' : 'blue', bg: 'green' })` resolves to `green`.
