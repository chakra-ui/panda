---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
---

Fix missing base styles when part of a JSX `css` prop is conditional, such as
`css={[{ p: '4' }, active && { p: '2' }]}`.
