---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Fix missing CSS when a conditional spread sets a property that's also set elsewhere in the same object, like
`css({ fill: 'red', ...(ok && { fill: 'blue' }) })`. With `transform: true`, recipe variants and `keyframes()` calls
that depend on a condition now stay at runtime.
