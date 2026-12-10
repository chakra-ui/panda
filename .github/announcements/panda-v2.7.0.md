# Panda v2.7.0

## Added

- Add `jsxFramework: 'solid-v2'` to generate JSX for Solid 2. It imports from `solid-js` and `@solidjs/web`, and uses Solid 2's `merge`, `omit` and context providers. Keep `jsxFramework: 'solid'` for Solid 1.
- The MCP `get_recipes` tool now returns each recipe's `description` and `defaultVariants`, and filtering by `name` returns only that recipe.
- The `panda-css-theming` agent skill now covers several Panda builds on one page, such as Module Federation hosts and remotes: one prefix per build, and the design system kept out of `shared`.

## Changed

- Source transforms now render a pattern component as its `jsxElement`. `<LinkOverlay href="/x">` becomes an `a` instead of a `div`, and your own patterns keep the element you set.

## Fixed

- Fix `--watch` crashing on Windows right after the first build with `regex_error(error_escape)`.
- Fix edits and new files in an `include` path through a `node_modules` symlink not being picked up in watch mode.
- Fix Solid style props added after the first render being ignored, and `withRootProvider` crashing on a tag name.
- Fix Solid slot recipe components losing their provider when `transform: true` is on in `@pandacss/vite`.
- Fix Solid components made with `styled()` and a recipe staying in memory after they unmount.
- Fix the `css` prop not overriding a styled component's base style through a `{...props}` wrapper with `transform: true`.
- Fix type errors in the generated JSX files with `outExtension: 'ts'` for React, Preact, Vue and Solid.
- Fix apps that use a design system missing their own types (like keyframes) and failing with TS7016 on `recipes/runtime`. Run `panda codegen --clean` once to remove the old file.
- Fix design systems whose Panda peer range has a space after the operator, such as `>= 2.0.0`, failing the version check for every consumer.
- Fix style helpers that return an `undefined` value generating no CSS.
- Fix `import.meta.dirname` and `import.meta.filename` in the config pointing at Panda's bundled copy.
- Fix `no-dynamic-styling` reporting `pattern.raw()` calls used as a whole style.
- Fix `no-dynamic-styling` reporting values whose property `staticCss` covers with `['*']`.

Full changelog: https://github.com/chakra-ui/panda/blob/v2/CHANGELOG.md
