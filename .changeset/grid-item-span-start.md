---
'@pandacss/preset-base': patch
---

Fix `gridItem` losing its span when you combine `colSpan` with `colStart`, or `rowSpan` with `rowStart`. `null` in a
responsive array now skips that breakpoint, `colSpan: '1 / -1'` covers the full width, and TypeScript accepts `auto` in
all span, start and end props.

Span class names change, for example from `grid-c_span_2` to `grid-c_span_2_/_span_2`. Update any snapshots or selectors
that use the old names.
