---
'@pandacss/compiler': patch
---

Fix apps that use a design system missing their own types (like keyframes) and failing with TS7016 on `recipes/runtime`. Run `panda codegen --clean` once to remove the old file.
