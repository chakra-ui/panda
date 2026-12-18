---
'@pandacss/compiler': patch
---

Fix Solid JSX render issues:

- Children and JSX props are no longer created twice or re-created when another prop changes.
- Pattern props, `html*` props and props added later through a spread now update after the first render.
- Slot recipe parts mount about 2x faster and update about 10x faster.
