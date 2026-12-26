---
'@pandacss/compiler': patch
---

Fix slow type-checking when you wrap components with `styled`, nest `styled` calls, or annotate a component as
`StyledComponent` in Preact.
