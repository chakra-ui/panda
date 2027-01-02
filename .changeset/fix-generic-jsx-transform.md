---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Source transforms now preserve TypeScript generic type arguments on JSX elements instead of truncating them at spaces or
`>`.
