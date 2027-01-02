# @pandacss/vite

## 2.9.0

### Patch Changes

- Updated dependencies [b6d3277]
- Updated dependencies [e62af23]
- Updated dependencies [e62af23]
- Updated dependencies [4a98a3e]
- Updated dependencies [5a53028]
- Updated dependencies [e00988e]
- Updated dependencies [f51aa50]
- Updated dependencies [ced1fad]
- Updated dependencies [ee8e35c]
- Updated dependencies [d783928]
- Updated dependencies [72c170b]
- Updated dependencies [95b53ef]
- Updated dependencies [edc5643]
- Updated dependencies [2cdffa1]
  - @pandacss/compiler@2.9.0
  - @pandacss/transformer@2.9.0
  - @pandacss/compiler-shared@2.9.0

## 2.8.0

### Patch Changes

- Updated dependencies [23de7bf]
- Updated dependencies [3738876]
- Updated dependencies [f3cafc1]
- Updated dependencies [1f77705]
  - @pandacss/compiler@2.8.0
  - @pandacss/transformer@2.8.0
  - @pandacss/compiler-shared@2.8.0

## 2.7.0

### Patch Changes

- ea01d96: Fix edits and new files in an `include` path through a `node_modules` symlink not being picked up in watch
  mode.
- Updated dependencies [06c1549]
- Updated dependencies [76e9615]
- Updated dependencies [67c2266]
- Updated dependencies [ed0d9e8]
- Updated dependencies [b54d2a9]
- Updated dependencies [a04b413]
- Updated dependencies [a04b413]
- Updated dependencies [af5cf02]
- Updated dependencies [dec86e2]
- Updated dependencies [9c2f69d]
- Updated dependencies [ea01d96]
- Updated dependencies [e9b1280]
- Updated dependencies [9e86936]
- Updated dependencies [f3a1819]
  - @pandacss/compiler@2.7.0
  - @pandacss/compiler-shared@2.7.0
  - @pandacss/transformer@2.7.0

## 2.6.0

### Patch Changes

- b714c5c: Fix edits to existing source files falling back to a full page reload after a new source file is created
  while the dev server runs.
- Updated dependencies [cb2abf1]
- Updated dependencies [d863086]
- Updated dependencies [b6f8cd3]
- Updated dependencies [ead8c89]
- Updated dependencies [02eff44]
- Updated dependencies [f9c0ecf]
- Updated dependencies [104ab25]
  - @pandacss/compiler@2.6.0
  - @pandacss/transformer@2.6.0
  - @pandacss/compiler-shared@2.6.0

## 2.5.0

### Minor Changes

- 86f78a2: Add `codegen: false` to bundler plugins so apps importing a shared styled-system can skip generating a local
  copy while still generating CSS.

### Patch Changes

- Updated dependencies [f1af4f6]
- Updated dependencies [90f9425]
- Updated dependencies [83a2db2]
- Updated dependencies [88793a5]
- Updated dependencies [f1af4f6]
- Updated dependencies [8cc45b4]
- Updated dependencies [8cc4762]
- Updated dependencies [ce96574]
- Updated dependencies [6419305]
  - @pandacss/compiler@2.5.0
  - @pandacss/compiler-shared@2.5.0
  - @pandacss/transformer@2.5.0

## 2.4.0

### Patch Changes

- Updated dependencies [c850097]
- Updated dependencies [b9d7d19]
- Updated dependencies [c6cd931]
- Updated dependencies [53f924c]
- Updated dependencies [79046e9]
- Updated dependencies [98a3d5c]
- Updated dependencies [587fa95]
- Updated dependencies [faa1568]
- Updated dependencies [5105a71]
- Updated dependencies [140b896]
- Updated dependencies [bcc43e1]
- Updated dependencies [5105a71]
  - @pandacss/compiler@2.4.0
  - @pandacss/compiler-shared@2.4.0
  - @pandacss/transformer@2.4.0

## 2.3.0

### Patch Changes

- Updated dependencies [aa90e4a]
- Updated dependencies [675fa00]
- Updated dependencies [1fb2ee8]
- Updated dependencies [36b18da]
- Updated dependencies [8c179ea]
- Updated dependencies [f01a419]
- Updated dependencies [f01a419]
- Updated dependencies [dd1e618]
- Updated dependencies [bc2b4cb]
- Updated dependencies [0b93f20]
- Updated dependencies [d1ee159]
- Updated dependencies [93269f5]
- Updated dependencies [5616e53]
  - @pandacss/compiler@2.3.0
  - @pandacss/compiler-shared@2.3.0
  - @pandacss/transformer@2.3.0

## 2.2.0

### Patch Changes

- Updated dependencies [0a95d5d]
- Updated dependencies [e71a5ed]
- Updated dependencies [4bc239a]
- Updated dependencies [e899f53]
- Updated dependencies [9d5077d]
- Updated dependencies [d5fb171]
- Updated dependencies [da7c333]
- Updated dependencies [1744ddd]
  - @pandacss/compiler@2.2.0
  - @pandacss/transformer@2.2.0
  - @pandacss/compiler-shared@2.2.0

## 2.1.2

### Patch Changes

- Updated dependencies [7f36e78]
- Updated dependencies [d941e4a]
- Updated dependencies [b8e2b5b]
- Updated dependencies [db5d9b7]
- Updated dependencies [30465d3]
- Updated dependencies [d8c494c]
- Updated dependencies [e3fd924]
- Updated dependencies [b806435]
- Updated dependencies [645d370]
- Updated dependencies [ddc34f9]
- Updated dependencies [4842f3c]
- Updated dependencies [145f6d2]
- Updated dependencies [85fb637]
- Updated dependencies [164508e]
- Updated dependencies [43cfcc1]
- Updated dependencies [42ff936]
- Updated dependencies [b8e2b5b]
- Updated dependencies [802eb61]
- Updated dependencies [3f41f62]
- Updated dependencies [a1c495c]
- Updated dependencies [22ba83d]
- Updated dependencies [f33fb6c]
  - @pandacss/compiler@2.1.2
  - @pandacss/transformer@2.1.2
  - @pandacss/compiler-shared@2.1.2

## 2.1.1

### Patch Changes

- Updated dependencies [576c72a]
- Updated dependencies [a63cb20]
- Updated dependencies [24718f4]
- Updated dependencies [b220f62]
- Updated dependencies [24718f4]
- Updated dependencies [8b6f7e0]
  - @pandacss/compiler@2.1.1
  - @pandacss/transformer@2.1.1
  - @pandacss/compiler-shared@2.1.1

## 2.1.0

### Patch Changes

- 1469790: Warn when styles are nested under a key that isn't a condition or selector, like
  `css({ has: { svg: { color: 'red' } } })`. These styles never applied; the new `nested_property` warning suggests a
  fix, such as `'&:has(svg)'`.
- 1469790: The Vite and Bun plugins no longer print the same warning twice, once when a file is parsed and again when
  the stylesheet is built.
- Updated dependencies [5da09d9]
- Updated dependencies [ee5c50b]
- Updated dependencies [ba062cd]
- Updated dependencies [ea34d1e]
- Updated dependencies [cd08564]
- Updated dependencies [76c5e6a]
- Updated dependencies [bd891e8]
- Updated dependencies [1469790]
- Updated dependencies [1469790]
- Updated dependencies [702ee2a]
- Updated dependencies [4a781a0]
- Updated dependencies [e5a80ea]
- Updated dependencies [916c77c]
- Updated dependencies [a37c416]
- Updated dependencies [b44b8e2]
- Updated dependencies [f4e1418]
- Updated dependencies [b198b21]
- Updated dependencies [0acc0dc]
  - @pandacss/compiler@2.1.0
  - @pandacss/compiler-shared@2.1.0
  - @pandacss/transformer@2.1.0

## 2.0.1

### Patch Changes

- f9459ce: Fix `pandacss({ transform: true })` to compile static style calls in `.svelte`, `.vue`, and `.astro` files
  during Vite builds.
- Updated dependencies [0ad1e26]
- Updated dependencies [f9459ce]
- Updated dependencies [abea127]
  - @pandacss/compiler@2.0.1
  - @pandacss/transformer@2.0.1
  - @pandacss/compiler-shared@2.0.1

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
  - @pandacss/compiler@2.0.0
  - @pandacss/compiler-shared@2.0.0
  - @pandacss/transformer@2.0.0

## 2.0.0-beta.20

### Patch Changes

- Updated dependencies [882730a]
- Updated dependencies [9e45720]
- Updated dependencies [883ecd6]
- Updated dependencies [882730a]
  - @pandacss/compiler@2.0.0-beta.20
  - @pandacss/compiler-shared@2.0.0-beta.20
  - @pandacss/transformer@2.0.0-beta.20

## 2.0.0-beta.19

### Patch Changes

- Updated dependencies [384cfff]
- Updated dependencies [c7f0dae]
- Updated dependencies [f256055]
- Updated dependencies [1f702e2]
- Updated dependencies [5078304]
  - @pandacss/compiler@2.0.0-beta.19
  - @pandacss/compiler-shared@2.0.0-beta.19
  - @pandacss/transformer@2.0.0-beta.19

## 2.0.0-beta.18

### Patch Changes

- c5c4e2b: Keep the `node:` prefix on built-in imports in the published output. tsup was stripping it, so Deno refused
  to load Panda's files directly with `Import "child_process" not a dependency`.
- Updated dependencies [c9dd0f0]
- Updated dependencies [7e328bd]
- Updated dependencies [c9dd0f0]
- Updated dependencies [c5c4e2b]
- Updated dependencies [006e5c0]
- Updated dependencies [048c70c]
- Updated dependencies [4db4f75]
- Updated dependencies [8bbb6bb]
- Updated dependencies [c014979]
- Updated dependencies [c9dd0f0]
  - @pandacss/compiler@2.0.0-beta.18
  - @pandacss/compiler-shared@2.0.0-beta.18
  - @pandacss/transformer@2.0.0-beta.18

## 2.0.0-beta.17

### Patch Changes

- 57cd9f8: Regenerate styled-system output when an imported design-system artifact changes in watch mode.
- 323af68: Reuse parsed source paths when registering bundler watch files, avoiding a second full project scan during
  startup. Keep tracked paths in sync when explicitly parsed files are deleted.
- Updated dependencies [597d2cb]
- Updated dependencies [597d2cb]
- Updated dependencies [5b9a056]
- Updated dependencies [8d29caa]
- Updated dependencies [323af68]
- Updated dependencies [55cab2b]
- Updated dependencies [bb47c38]
- Updated dependencies [774529f]
- Updated dependencies [e82613b]
  - @pandacss/compiler-shared@2.0.0-beta.17
  - @pandacss/compiler@2.0.0-beta.17
  - @pandacss/transformer@2.0.0-beta.17

## 2.0.0-beta.16

### Patch Changes

- 189d3bf: Keep generated CSS in sync when matching source files are created or deleted in Vite. Panda now watches
  configured source directories and handles Vite's create, update, and delete events.
- Updated dependencies [f583fb9]
- Updated dependencies [6b04d94]
- Updated dependencies [dfb17b2]
- Updated dependencies [84720fc]
- Updated dependencies [d94d26c]
- Updated dependencies [c3702af]
- Updated dependencies [dea1ef5]
- Updated dependencies [a46ecb4]
- Updated dependencies [ca9bb58]
- Updated dependencies [c58d45d]
- Updated dependencies [446210a]
- Updated dependencies [9bdafba]
- Updated dependencies [f583fb9]
- Updated dependencies [b2294ca]
- Updated dependencies [af261f5]
- Updated dependencies [9da80e1]
- Updated dependencies [ef14fc5]
- Updated dependencies [064e58f]
- Updated dependencies [ef68d33]
- Updated dependencies [bcbcb22]
  - @pandacss/compiler@2.0.0-beta.16
  - @pandacss/compiler-shared@2.0.0-beta.16
  - @pandacss/transformer@2.0.0-beta.16

## 2.0.0-beta.15

### Patch Changes

- Updated dependencies [8b43347]
- Updated dependencies [02bd0ad]
- Updated dependencies [ec65db3]
- Updated dependencies [02bd0ad]
- Updated dependencies [ec65db3]
- Updated dependencies [7c8a215]
- Updated dependencies [8885864]
- Updated dependencies [e18eeb3]
  - @pandacss/compiler@2.0.0-beta.15
  - @pandacss/compiler-shared@2.0.0-beta.15
  - @pandacss/transformer@2.0.0-beta.15

## 2.0.0-beta.14

### Patch Changes

- Updated dependencies [10014b4]
- Updated dependencies [a4f3944]
- Updated dependencies [9bcdcb0]
- Updated dependencies [ef7ffc7]
- Updated dependencies [6bcc885]
  - @pandacss/compiler@2.0.0-beta.14
  - @pandacss/transformer@2.0.0-beta.14
  - @pandacss/compiler-shared@2.0.0-beta.14

## 2.0.0-beta.13

### Patch Changes

- Updated dependencies [b621edb]
  - @pandacss/compiler@2.0.0-beta.13
  - @pandacss/transformer@2.0.0-beta.13
  - @pandacss/compiler-shared@2.0.0-beta.13

## 2.0.0-beta.12

### Patch Changes

- Updated dependencies [172c52f]
- Updated dependencies [43940f7]
- Updated dependencies [98aaa76]
- Updated dependencies [ceb8d8d]
- Updated dependencies [1e3654b]
- Updated dependencies [e80f6d0]
- Updated dependencies [50d2c99]
- Updated dependencies [cdf6293]
- Updated dependencies [28ee00a]
- Updated dependencies [604b103]
- Updated dependencies [25137db]
- Updated dependencies [c2fcd98]
- Updated dependencies [8ccb118]
- Updated dependencies [fad2f12]
- Updated dependencies [736358d]
- Updated dependencies [28ee00a]
  - @pandacss/compiler@2.0.0-beta.12
  - @pandacss/transformer@2.0.0-beta.12
  - @pandacss/compiler-shared@2.0.0-beta.12

## 2.0.0-beta.11

### Patch Changes

- Updated dependencies [c7f949a]
  - @pandacss/compiler@2.0.0-beta.11
  - @pandacss/transformer@2.0.0-beta.11
  - @pandacss/compiler-shared@2.0.0-beta.11

## 2.0.0-beta.10

### Minor Changes

- c7efa26: Source transforms stay behind `transform: true`. Vite rebuilds its transformer after a compiler reload, so
  HMR doesn't keep a stale rewriter. Rollup reports compiler diagnostics and fails the build on errors instead of
  emitting CSS quietly.

### Patch Changes

- 52e84e6: Add native cascade-layer polyfill via `polyfill` / `--polyfill` (no PostCSS plugin required).
- Updated dependencies [05e085d]
- Updated dependencies [05e085d]
- Updated dependencies [d2bea8a]
- Updated dependencies [f8027f3]
- Updated dependencies [ebe9f5b]
- Updated dependencies [05e085d]
- Updated dependencies [52e84e6]
- Updated dependencies [05e085d]
- Updated dependencies [5c060e7]
- Updated dependencies [a79c917]
- Updated dependencies [2714583]
  - @pandacss/compiler-shared@2.0.0-beta.10
  - @pandacss/compiler@2.0.0-beta.10
  - @pandacss/transformer@2.0.0-beta.10
