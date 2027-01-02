---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Fix missing CSS when `keyframes()`, `positionTry()`, `viewTransition()` or a template string contains a condition, like
`keyframes({ to: { opacity: open ? 1 : 0 } })`.
