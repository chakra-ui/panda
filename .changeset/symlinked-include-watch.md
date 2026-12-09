---
'@pandacss/compiler': patch
'@pandacss/vite': patch
'@pandacss/webpack': patch
'@pandacss/postcss': patch
---

Fix edits and new files in an `include` path through a `node_modules` symlink not being picked up in watch mode.
