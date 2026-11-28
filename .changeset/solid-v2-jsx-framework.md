---
'@pandacss/types': minor
'@pandacss/compiler': minor
'@pandacss/compiler-wasm': minor
'@pandacss/config': minor
'@pandacss/cli': minor
---

Add `jsxFramework: 'solid-v2'` to generate JSX for Solid 2. It imports from `solid-js` and `@solidjs/web`, and uses
Solid 2's `merge`, `omit` and context providers. Keep `jsxFramework: 'solid'` for Solid 1.
