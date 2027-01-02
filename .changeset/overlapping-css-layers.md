---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Fix `transform: true` keeping overridden classes when conditional styles overlap, such as
`css={[a && { p: '4' }, b && { p: '2' }]}`.
