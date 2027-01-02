---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Fix `transform: true` applying `inputCss` and other `*Css` props to the outer element. Elements with these props now
stay untransformed, so the component receives them.
