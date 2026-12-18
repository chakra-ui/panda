---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

The condition order warning no longer fires for conditions on different pseudo-elements, like `_before` and `_after`,
and its help no longer suggests a selector that matches nothing.
