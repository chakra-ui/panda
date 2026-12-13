---
'@pandacss/preset-base': patch
---

Fix the SVG `d` property emitting the same `.d_*` class as `display`. `d` now uses the `svg-d` class prefix.
