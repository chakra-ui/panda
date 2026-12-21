# Panda v2.8.0

## Added

- Add the opt-in `sort-properties` rule to `@pandacss/eslint-plugin`. It sorts style properties by group (layout, box, typography, visuals, then conditions) and autofixes without changing the generated CSS.

## Fixed

- Fix Solid JSX creating children and JSX props twice, and re-creating them when another prop changes.
- Fix Solid pattern props, `html*` props and props added later through a spread not updating after the first render. Slot recipe parts also mount about 2x faster and update about 10x faster.
- Fix the SVG `d` property emitting the same `.d_*` class as `display`. `d` now uses the `svg-d` class prefix.
- Fix the condition order warning firing for conditions on different pseudo-elements, like `_before` and `_after`, and suggesting a selector that matches nothing.
- Fix `no-dynamic-styling` reporting a component's own `css` or `*Css` prop when it is passed to `css()` or a `css` prop.
- Fix `no-dynamic-styling` missing runtime values in a `css` or `*Css` prop on components that aren't configured.

Full changelog: https://github.com/chakra-ui/panda/blob/v2/CHANGELOG.md
