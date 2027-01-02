# @pandacss/preset-base

## 2.9.0

### Patch Changes

- 2aabb63: Fix `gridItem` losing its span when you combine `colSpan` with `colStart`, or `rowSpan` with `rowStart`.
  `null` in a responsive array now skips that breakpoint, `colSpan: '1 / -1'` covers the full width, and TypeScript
  accepts `auto` in all span, start and end props.

  Span class names change, for example from `grid-c_span_2` to `grid-c_span_2_/_span_2`. Update any snapshots or
  selectors that use the old names.

- Updated dependencies [5a53028]
- Updated dependencies [edc5643]
  - @pandacss/types@2.9.0

## 2.8.0

### Patch Changes

- 38b5fda: Fix the SVG `d` property emitting the same `.d_*` class as `display`. `d` now uses the `svg-d` class prefix.
- @pandacss/types@2.8.0

## 2.7.0

### Patch Changes

- Updated dependencies [9c2f69d]
  - @pandacss/types@2.7.0

## 2.6.0

### Patch Changes

- @pandacss/types@2.6.0

## 2.5.0

### Patch Changes

- @pandacss/types@2.5.0

## 2.4.0

### Patch Changes

- @pandacss/types@2.4.0

## 2.3.0

### Patch Changes

- Updated dependencies [f01a419]
  - @pandacss/types@2.3.0

## 2.2.0

### Patch Changes

- @pandacss/types@2.2.0

## 2.1.2

### Patch Changes

- 30465d3: `panda` starts faster. Installed presets load with Node instead of being re-bundled on every run, and a build
  no longer loads the code for `init` and `debug`.

  - `@pandacss/preset-base`, `@pandacss/preset-panda` and `@pandacss/preset-typography` are now ESM-only, like the rest
    of v2.
  - Generated `styled-system/patterns` files are reformatted once.

- @pandacss/types@2.1.2

## 2.1.1

### Patch Changes

- @pandacss/types@2.1.1

## 2.1.0

### Patch Changes

- @pandacss/types@2.1.0

## 2.0.1

### Patch Changes

- @pandacss/types@2.0.1

## 2.0.0

### Major Changes

- bb3d117: Panda 2.0 replaces the compiler with a Rust engine built on [Oxc](https://oxc.rs). You write the same
  `css()`, recipes, patterns, tokens, and JSX props.

  #### Improvements

  - [New Rust engine](https://panda-css.com/blog/panda-css-v2#inside-the-new-engine): one parse per file, cross-file
    value resolution, and native CSS output. No more `ts-morph` or PostCSS in the build.
  - [Much faster builds](https://panda-css.com/blog/panda-css-v2#how-much-faster-is-panda-20): extraction is 15–37×
    faster, watch mode ~360×, and `staticCss` ~85×.
  - [Lighter generated types](https://panda-css.com/blog/panda-css-v2#generated-types-are-lighter): ~99% fewer
    TypeScript type instantiations, so your editor and CI do less work.
  - [Faster runtime](https://panda-css.com/blog/panda-css-v2#runtime-is-4-faster): `css()` and recipes memoize repeated
    styles, up to ~4× faster.
  - [One engine for Node and the browser](https://panda-css.com/blog/panda-css-v2#one-engine-for-node-and-browser):
    `@pandacss/compiler-wasm` runs the same engine in the browser and produces the same CSS.
  - [Bundler plugins](https://panda-css.com/docs/styling/source-transforms#enabling-it): `@pandacss/vite`,
    `@pandacss/webpack`, `@pandacss/rollup`, and `@pandacss/bun` run Panda inside your build.
  - [Source transforms](https://panda-css.com/docs/styling/source-transforms): with `transform: true`, the bundler
    rewrites static `css()`, recipe, pattern, and `styled()` calls to class strings, so the styling runtime drops out of
    your bundle.
  - [Smaller CSS with `optimize`](https://panda-css.com/docs/styling/optimization): opt in to removing unused tokens and
    keyframes, emitting only the compound variants you use, and tree-shaking design systems.

  #### New features

  - [Publishable design systems](https://panda-css.com/blog/panda-css-v2#publishable-design-systems): author with
    `panda lib`, consume with `designSystem`, with no re-extraction in the app.
  - [View transitions](https://panda-css.com/blog/panda-css-v2#view-transitions): `viewTransition()` styles the View
    Transitions API and gives you a stable class.
  - [Value fallbacks, local keyframes, and anchor fallbacks](https://panda-css.com/blog/panda-css-v2#ordered-value-fallbacks):
    `firstThatWorks()`, `keyframes()`, and `positionTry()`, tree-shaken to what you use.
  - [New utilities](https://panda-css.com/blog/panda-css-v2#new-base-preset-utilities): masks, scrollbars, and pointer
    and validity conditions.
  - [Variables via `@property`](https://panda-css.com/blog/panda-css-v2#variables-via-property): no more 34-variable
    reset on every element.
  - [A rebuilt CLI](https://panda-css.com/blog/panda-css-v2#a-better-cli): `panda` runs codegen and CSS together, and
    `panda doctor`, `panda analyze`, `panda debug`, and `--profile` help you inspect a project.
  - [ESLint and oxlint plugin](https://panda-css.com/blog/panda-css-v2#eslint-plugin): lints against the same extraction
    your build uses.
  - [Typography preset](https://panda-css.com/blog/panda-css-v2#a-typography-preset): `@pandacss/preset-typography` adds
    a `prose` recipe for Markdown and CMS content.

  Panda 2.0 is ESM-only and needs Node 22 or newer. To move an existing project, follow the
  [upgrade guide](https://panda-css.com/docs/get-started/upgrading-to-v2). For the full story,
  [read the announcement post](https://panda-css.com/blog/panda-css-v2).

### Patch Changes

- Updated dependencies [bb3d117]
  - @pandacss/types@2.0.0

## 2.0.0-beta.20

### Patch Changes

- Updated dependencies [9e45720]
  - @pandacss/types@2.0.0-beta.20

## 2.0.0-beta.19

### Patch Changes

- @pandacss/types@2.0.0-beta.19

## 2.0.0-beta.18

### Patch Changes

- @pandacss/types@2.0.0-beta.18

## 2.0.0-beta.17

### Patch Changes

- Updated dependencies [5b9a056]
- Updated dependencies [1ca20ab]
  - @pandacss/types@2.0.0-beta.17

## 2.0.0-beta.16

### Patch Changes

- Updated dependencies [dea1ef5]
- Updated dependencies [c58d45d]
- Updated dependencies [ef14fc5]
  - @pandacss/types@2.0.0-beta.16

## 2.0.0-beta.15

### Minor Changes

- ec65db3: Add `maskBottomFrom`, `maskXFrom`, and `maskRadialFrom` so you can fade an edge or spotlight an image without
  writing `mask-image` gradients by hand. Raw `maskImage` still works as an escape hatch.

  ```ts
  css({ overflow: 'auto', maskBottomFrom: '80%' })
  css({ maskBottomFrom: '50%', maskRadialFrom: '35%', maskRadialAt: 'center' })
  ```

- ec65db3: Add conditions for pointer type (`_pointerFine`, `_pointerCoarse`, `_pointerNone`, and the `_anyPointer*`
  variants), post-interaction validity (`_userValid`, `_userInvalid`), and `_inert`.

  ```ts
  css({
    color: { _pointerFine: 'blue.500' },
    borderColor: { _userInvalid: 'red.500' },
    opacity: { _inert: '0.5' },
  })
  ```

  `textWrap` now takes every CSS keyword, including `pretty` and `stable`. Generated types also include the two-word
  alignment keywords `safe center`, `safe end`, `safe start`, `first baseline`, and `last baseline`.

  ```ts
  css({ textWrap: 'pretty', justifyContent: 'safe center', alignItems: 'last baseline' })
  ```

- cc004da: Fix `rotateX`, `rotateY`, and `rotateZ`, which applied the wrong rotation or none at all. They fed the
  `rotate` property, which holds one rotation, so a single axis came out as a flat 2D spin and two axes computed to
  `none`. `rotate: 'auto'` now composes them on `transform`; plain values like `rotate: '45deg'` still use `rotate`.

  ```ts
  css({ rotate: 'auto', rotateX: '45deg', rotateY: '30deg' }) // both apply
  ```

  **Breaking:** `translateZ` no longer accepts fractions. `translate`'s third slot rejects a percentage, so
  `translateZ: '1/2'` invalidated the whole declaration and dropped x and y with it. Use a spacing token or a length.

  Two consequences of composing on `transform`: a raw `transform` value overrides `rotate: 'auto'`, so write both
  functions yourself if you need them together, and with a non-uniform `scale` the rotation applies after scaling rather
  than before.

- ec65db3: Add `scrollbarThumb` and `scrollbarTrack` so you can color each side of `scrollbar-color`. `scrollbarGutter`
  accepts `stable both-edges`.

  ```ts
  css({
    overflow: 'auto',
    scrollbarWidth: 'thin',
    scrollbarThumb: 'gray.400',
    scrollbarTrack: 'gray.100',
    scrollbarGutter: 'stable',
  })
  ```

  **Breaking:** `scrollbarWidth` takes `auto`, `thin`, or `none` instead of `sizes` tokens, since `scrollbar-width`
  never accepted a length. Swap a size token for `thin` or `none`. `scrollbarColor` is now a raw two-value string
  (`red transparent`). A single color token never produced valid CSS there, since `scrollbar-color` takes exactly two,
  so move it to `scrollbarThumb`.

- ec65db3: Register the variables behind `translate`, `rotate`, `scale`, gradients, filters, scrollbars, and table
  spacing with `@property`, replacing the `*, ::before, ::after, ::backdrop` reset that gave them defaults. The reset
  shipped 34 declarations on every element of every page; the registrations only emit when your stylesheet references
  them, and `inherits: false` stops a parent's filter or fade reaching its children.

  Needs `@property` support (Chrome 85+, Safari 16.4+, Firefox 128+). Set `optimize.propertyFallback` to keep these
  utilities working on older engines.

### Patch Changes

- 2d5d152: Add `globalVars` to utility definitions, so a variable's `@property` registration lives next to the utility
  that writes it. Registrations merge into the config-level `globalVars` and are pruned when unused.

  ```ts
  utilities: {
    blur: {
      className: 'blur',
      globalVars: { '--blur': { syntax: '*', inherits: false } },
      transform: (value) => ({ '--blur': `blur(${value})` }),
    },
  }
  ```

  Putting a plain value on a name a utility registered warns during CSS emit, but only when your stylesheet actually
  reads that variable, since the value drops the registration and starts the variable inheriting. Pass a full
  `@property` object to retune one instead. Two utilities registering the same name with different definitions is a
  config error.

- ec65db3: Emit `-webkit-*` before the unprefixed property on `backdropFilter`, `mask*`, `appearance`, `clipPath`,
  `backgroundClip`, and the other prefixed twins. Lightning CSS drops the standard declaration when the prefix comes
  second.
- Updated dependencies [ec65db3]
- Updated dependencies [02bd0ad]
- Updated dependencies [e18eeb3]
- Updated dependencies [2d5d152]
  - @pandacss/types@2.0.0-beta.15

## 2.0.0-beta.14

### Patch Changes

- @pandacss/types@2.0.0-beta.14

## 2.0.0-beta.13

### Patch Changes

- @pandacss/types@2.0.0-beta.13

## 2.0.0-beta.12

### Patch Changes

- @pandacss/types@2.0.0-beta.12

## 2.0.0-beta.11

### Patch Changes

- @pandacss/types@2.0.0-beta.11

## 2.0.0-beta.10

### Patch Changes

- d697a8e: Emit `-webkit-backdrop-filter` before `backdrop-filter` so Lightning CSS keeps the unprefixed declaration.
- Updated dependencies [52e84e6]
- Updated dependencies [a79c917]
- Updated dependencies [2714583]
  - @pandacss/types@2.0.0-beta.10

## 1.x and earlier

See the [v1 changelog](https://github.com/chakra-ui/panda/blob/v1/packages/preset-base/CHANGELOG.md).
