---
'@pandacss/compiler': patch
'@pandacss/compiler-wasm': patch
'@pandacss/types': patch
---

Add `textDecorationInset` to the generated types, and update the bundled CSS types to `csstype` 3.2.4.

```ts
css({ textDecoration: 'underline', textDecorationInset: '2px' })
```

With `strictTokens` or `strictPropertyValues`, `columnRuleStyle` now only accepts valid line styles, like
`borderTopStyle`.
