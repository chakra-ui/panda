---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Source transforms now render a pattern component as its `jsxElement`. `<LinkOverlay href="/x">` becomes an `a` instead of a `div`, and your own patterns keep the element you set.
