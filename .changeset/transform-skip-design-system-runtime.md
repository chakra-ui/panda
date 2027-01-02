---
'@pandacss/compiler': patch
'@pandacss/config': patch
---

Stop showing `panda_call_unextractable` warnings for code you didn't write. With `transform: true` and a `designSystem`,
Panda no longer checks the design system's generated files, such as `cva.js` and `sva.js`. You still get warnings for
your own code and the design system's components.
