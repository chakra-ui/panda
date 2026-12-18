---
'@pandacss/compiler': patch
---

Fix `no-dynamic-styling` for `css` and `*Css` props passed through a component:

- A component's own `css` / `*Css` prop passed to `css()` or a `css` prop is no longer reported.
- Runtime values in a `css` / `*Css` prop are now reported on any component, not only configured ones.
