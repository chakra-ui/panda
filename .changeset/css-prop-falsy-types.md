---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
'@pandacss/types': patch
---

Fix the JSX `css` prop type rejecting `false`, `null`, `undefined` and nested arrays, so
`css={[base, active && styles]}` type-checks like it does in `css()`.
