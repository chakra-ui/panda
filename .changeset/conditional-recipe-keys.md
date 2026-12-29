---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Fix `cva()` and `sva()` keys from a conditional spread always being applied when `transform: true`, like
`cva({ ...(ok && { base }), variants })`.
