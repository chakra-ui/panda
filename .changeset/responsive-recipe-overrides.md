---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Fix `transform: true` keeping styles that a `cva` or `sva` variant replaces. When the base sets
`padding: { base: '4', md: '8' }` and a variant sets `padding: '2'`, the `md` value no longer applies. Likewise, a variant
with `padding: { md: '8' }` replaces a base of `padding: '4'`, matching the runtime.
