# @pandacss/compiler-shared

## 2.9.0

### Patch Changes

- Updated dependencies [5a53028]
- Updated dependencies [edc5643]
  - @pandacss/types@2.9.0

## 2.8.0

### Patch Changes

- @pandacss/types@2.8.0

## 2.7.0

### Patch Changes

- af5cf02: Fix design systems whose Panda peer range has a space after the operator, such as `>= 2.0.0`, failing the
  version check for every consumer.
- Updated dependencies [9c2f69d]
  - @pandacss/types@2.7.0

## 2.6.0

### Patch Changes

- @pandacss/types@2.6.0

## 2.5.0

### Minor Changes

- 88793a5: Add the `no-dynamic-styling` lint rule, on in `recommended`. It flags style values Panda can't read at build
  time, like `css({ color })` with `color` from state, so you see the missing CSS in your editor.

### Patch Changes

- f1af4f6: Fix slow first builds with the PostCSS plugin in projects with many `include` entries (74s to 8s on 10k
  sources).
- ce96574: Fix `treeshakeDesignSystem` loading the wrong component's styles when several components export the same
  name, like `Root` in Ark UI–based design systems.
- @pandacss/types@2.5.0

## 2.4.0

### Patch Changes

- 53f924c: Add `panda studio`. It opens Panda Studio in your browser, connected to your project, and updates it as you
  save. Usage comes from your full `panda.config`, the same as `panda analyze`.

  ```sh
  panda studio            # opens http://localhost:6420
  panda studio --no-open  # prints the link instead
  ```

  The driver also gets `specJson()`, which returns the design-system document without writing a file.

- 5105a71: `optimize.treeshakeDesignSystem` now keeps the styles of design-system modules that an imported component
  imports, like a `Label` rendered by a `Checkbox`. Design systems need to rerun `panda lib` to regenerate their build
  info.
- @pandacss/types@2.4.0

## 2.3.0

### Minor Changes

- aa90e4a: `panda analyze` now counts what your config uses, not just your source files.

  - Shows where each name is used, like `3 files, globalCss` or `via animations.spin`
  - Adds a `compositions` scope for text, layer, and animation styles
  - Counts styles a design system brings in through build info
  - Fix `removeUnusedKeyframes` dropping keyframes used only through an animation token
  - Fix `removeUnusedKeyframes` dropping keyframes used under `globalCss` selectors like `p` or `h`

### Patch Changes

- 675fa00: Fix slow first builds with the PostCSS plugin in projects that have imports Panda can't resolve.
- 93269f5: Report missing tokens in style strings during linting and `panda cssgen`, including references with
  fallbacks. Check pattern style props with rules such as `prefer-token`.
- Updated dependencies [f01a419]
  - @pandacss/types@2.3.0

## 2.2.0

### Patch Changes

- @pandacss/types@2.2.0

## 2.1.2

### Patch Changes

- @pandacss/types@2.1.2

## 2.1.1

### Patch Changes

- @pandacss/types@2.1.1

## 2.1.0

### Minor Changes

- cd08564: Add `get_usage_report` to the MCP server for auditing tokens, recipes, utilities, patterns, and keyframes.
  Add `analyzeSources` to share source analysis between the CLI and MCP server.

### Patch Changes

- 1469790: The Vite and Bun plugins no longer print the same warning twice, once when a file is parsed and again when
  the stylesheet is built.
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

- 883ecd6: Ship less recipe code with `transform: true`:

  - Static `cva` and `sva` calls, including imported ones, compile into small per-recipe functions. Fully compiled
    recipes drop out of the bundle.
  - Compiled recipes keep their API and work with `styled` and `createSlotRecipeContext`. With hashed class names they
    stay on the runtime.
  - Fix transformed classes not matching the runtime for nested conditions (`md: { _hover: … }`), projects without a
    preset, compound variants, and `splitVariantProps` order.

- Updated dependencies [9e45720]
  - @pandacss/types@2.0.0-beta.20

## 2.0.0-beta.19

### Patch Changes

- 384cfff: Fix conditional tokens resolving to a raw token name or one condition's value. Token-backed utilities and
  `token()` now use the token's CSS variable, including semantic tokens without `base`.
- 5078304: `optimize.treeshakeDesignSystem` now keeps the parent styles a stacked design system uses, instead of
  dropping them. Rebuild the middle design system with `panda lib` to pick this up.
  - @pandacss/types@2.0.0-beta.19

## 2.0.0-beta.18

### Minor Changes

- c9dd0f0: Replace `specs/tokens.json` and `specs/semantic-tokens.json` with one `specs/design-system.json` covering
  every token, condition and theme. It records what each token resolves through, so tools can answer what a semantic
  token points at and what breaks when a primitive changes. Read it with `parseDesignSystem` and query it with
  `indexDesignSystem` from `@pandacss/compiler-shared`.
- 048c70c: `panda codegen` no longer writes `styled-system/specs/design-system.json`. Pass `--spec` to get it. Nothing
  else in the build reads the file, and on a config with a few hundred semantic tokens it was about half of codegen
  time.

  `--spec` works on `codegen`, `build` and `lib`. Add a path to put it somewhere else: `panda codegen --spec=meta.json`.
  `panda lib --spec` writes it beside `preset.mjs` so you can ship it with a design system.

- 4db4f75: `panda lib --spec` now records the spec in `panda/lib.json` as `spec`, relative to the manifest like `preset`
  and `buildInfo`. Tooling that reads the manifest can tell whether a package shipped one instead of trying the path.

  A `--spec` path that package.json `files` would not publish is left out with a `design_system_spec_not_publishable`
  warning, so the manifest never points at a file that did not ship.

- 8bbb6bb: The design system spec now describes more than tokens:

  - `recipes`, `slotRecipes` and `patterns`, keyed by name, with variants, defaults and resolved property kinds
  - `keyframes`, `colorPalettes`, `textStyles`, `layerStyles` and `animationStyles`
  - `originalValue` on tokens: the value before reference expansion or derivation

  Empty tables are left out. The reader gains `recipes()`, `slotRecipes()`, `patterns()`, `keyframes()`,
  `colorPalettes()` and `composition(kind)`.

- c014979: The design system spec now says where each token came from. `--spec` gives every token a `source` index into
  a new `sources.entries` list of the presets and configs that contributed.

  This answers "is this token ours or the parent design system's" without reproducing Panda's merge order — useful when
  a product package builds on a shared one.

  ```jsonc
  "tokens": { "colors.accent": { "category": "colors", "source": 1 } },
  "sources": {
    "entries": [{ "kind": "preset", "name": "@acme/foundations" }, { "kind": "config", "file": "panda.config.ts" }]
  }
  ```

### Patch Changes

- @pandacss/types@2.0.0-beta.18

## 2.0.0-beta.17

### Patch Changes

- 597d2cb: `panda analyze` now prints a ranked table for utilities, patterns, and keyframes, with the configured names
  no scanned file uses, instead of a single count. Running it without `--scope` prints every section, so the `all` value
  is gone. Shorthands count as their longhand. `--unused` prints only the configured names nobody uses, one per line,
  for pasting into a deprecation PR or diffing between runs.
- 597d2cb: Fix `panda analyze` listing CSS keys from a local `cva` or `sva` body as recipes, and add a flat `usages`
  list to the JSON report so scripts can answer "who uses this token" without joining tables.
- 323af68: Reuse parsed source paths when registering bundler watch files, avoiding a second full project scan during
  startup. Keep tracked paths in sync when explicitly parsed files are deleted.
- Updated dependencies [5b9a056]
- Updated dependencies [1ca20ab]
  - @pandacss/types@2.0.0-beta.17

## 2.0.0-beta.16

### Patch Changes

- dfb17b2: Fix `Driver.parseFiles()` retaining atoms from source files removed since the previous scan. Full-project
  rescans now reconcile scan- and watcher-owned files, including recovery from dropped watcher events.
- af261f5: Fix watch CSS staying stale when a file you import a value from changes. Importers are re-extracted,
  including through re-exports, and only when the imported file's content actually changed.
- Updated dependencies [dea1ef5]
- Updated dependencies [c58d45d]
- Updated dependencies [ef14fc5]
  - @pandacss/types@2.0.0-beta.16

## 2.0.0-beta.15

### Patch Changes

- 8b43347: Semantic colors that set only conditional values (`_light`/`_dark`, no `base`) now join their `colorPalette`.
  Before, `bg: 'colorPalette.solid'` fell through to the raw string when `blue.solid` had no `base` value, so adding a
  `base` was the only workaround.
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

### Minor Changes

- 05e085d: With a single-level `designSystem`, `panda codegen` reuses the library's styled-system instead of copying it.
  Your app only generates the delta (extra tokens, recipes, patterns). Missing library exports fail with
  `design_system_export_missing` instead of a silent bundler error.

  ```ts
  export default defineConfig({
    designSystem: '@acme/ds',
  })
  ```

- f8027f3: Fix CSS cascade order, token pruning, and conditional JSX spreads where a later static prop overrides a
  spread. Design-system tree-shaking now runs before every CSS read/write path, not only `cssgen` / `writeCss`.

  `getSplitCss()` is a breaking shape change for direct callers:

  ```ts
  // before
  const files = compiler.getSplitCss()

  // after
  const { files, diagnostics } = compiler.getSplitCss()
  ```

- ebe9f5b: Add `getKeyframeCss()` to emit theme `@keyframes` without token vars or other layers.
- 52e84e6: Add native cascade-layer polyfill via `polyfill` / `--polyfill` (no PostCSS plugin required).
- a79c917: Opt into `optimize.treeshakeDesignSystem` to hydrate only the design-system modules your app imports, instead
  of the whole build-info artifact.
- 2714583: Add `viewTransition()` for the View Transitions API. Pass slot styles, get a stable `vt_*` bag class, and
  Panda emits the matching `::view-transition-*` rules. Import from `styled-system/css`. You still set unique
  `view-transition-name` values at runtime — Panda only owns the shared CSS. Design-system build info carries the bags
  so apps hydrate them without re-extracting.

  ```ts
  import { viewTransition } from 'styled-system/css'

  const slide = viewTransition({
    group: { animationDuration: '0.4s' },
    old: { opacity: 0 },
    new: { opacity: 1 },
  })
  ```

  ```tsx
  // React / Next
  import { ViewTransition } from 'react'
  ;<ViewTransition name="hero" share={slide}>
    <img src="…" alt="…" />
  </ViewTransition>
  ```

  ```html
  <!-- Astro -->
  <img class="{slide}" transition:name="hero" src="…" alt="…" />
  ```

  ```tsx
  // Solid / Nuxt — framework starts the transition; you attach name + bag class
  <img class={slide} style={{ viewTransitionName: 'hero' }} src="…" alt="…" />
  ```

### Patch Changes

- Updated dependencies [52e84e6]
- Updated dependencies [a79c917]
- Updated dependencies [2714583]
  - @pandacss/types@2.0.0-beta.10

## 2.0.0-beta.9

### Patch Changes

- Add `no-primitive-token` (and inspection metadata) so you can require semantic tokens when a matching category exists.
- Design-system build info loads more reliably when packages are nested, files are stale, or options do not match. You
  get clearer errors for token conflicts and mismatched config.
- Remove the unused `designSystem.resolveChain` API. Chain resolution already happens in the config loader.

## 2.0.0-beta.8

### Patch Changes

- Fix PostCSS HMR style updates.

  Component edits now keep previous atoms available during refresh, and design-system source fallback files refresh
  through the driver instead of waiting for a restart.

## 2.0.0-beta.6

### Minor Changes

- Add `panda lib` to package a Panda design system.

  It scans your library source, writes `panda.lib.json`, `panda.buildinfo.json`, and `panda.preset.mjs`, then syncs the
  package exports. It can also run in watch mode.

  Consumers also get token conflict warnings when the app and design system define the same token path; the app value
  wins. If a library's build info is stale, Panda re-extracts its manifest `files` instead of failing the build.

- Adopt a published design system with `designSystem: '@acme/ds'`.

  Panda reads the library's `panda.lib.json`, merges its preset below your config, and reuses its pre-extracted styles.
  If the design system needs a different Panda major version, Panda reports a clear error.

### Patch Changes

- Add `panda analyze` reports. You can write JSON, open a static HTML report, or run the live report UI.
- Add `compiler.designSystem` helpers for `panda.lib.json` manifests.

  The new helpers create, validate, load, and order design-system manifests so consumers can adopt a library through the
  `designSystem` config field.

## 2.0.0-beta.4

### Patch Changes

- Expose lint-friendly inspection data from `inspectFileSource`, including extracted calls, JSX entries, token
  references, component entries, and style entries with safe local key/value spans. Style entries cover every
  style-writing form — `css()` (including the `css(a, b)` multi-argument merge), style props, responsive arrays,
  per-prop conditions, JSX `css` props (object **and** `css={[...]}` array forms), and recipe styles in `cva` / `sva` /
  `styled('div', { ... })` (`base`, `variants`, `compoundVariants`) — and carry per-leaf value spans so tooling can
  offer precise fixes everywhere. Each style entry also carries an `owner` (the enclosing call/JSX element) so tooling
  can group sibling properties from the same style block.

  `compiler.spec()` now reports deprecation richer: `tokens.deprecated` and `utilities.deprecated` are maps of name →
  deprecation (`true`, or the author's `deprecated: 'use X instead'` message), recipe definitions carry a `deprecated`
  flag, and recipes/slotRecipes are exposed as top-level `spec.recipes` / `spec.slotRecipes` (previously nested under
  `spec.recipes.recipes`).

  Add `compiler.suggestToken(prop, value)` — given a hardcoded value, returns the token to use (semantic tokens
  preferred over the primitives they reference, with hex and px/rem normalization), or `null`. Token references in
  inspection results also carry `isVar` (whether the call was `token.var(...)`).

## 2.0.0-beta.2

### Minor Changes

- Skip rewriting generated files when the content is unchanged, so watch mode no longer bumps mtimes and triggers extra
  reloads/rebuilds for no-op codegen and CSS writes.

  The compiler write APIs now use object params consistently:

  - `writeArtifacts({ outdir, cwd, forceImportExtension, artifacts })`
  - `writeCss({ outfile, cwd, emitLayerDeclaration })`
  - `writeSplitCss({ outdir, cwd })`

## 2.0.0-beta.0

### Patch Changes

- Fix custom utility `transform` callbacks being decomposed instead of merged in the v2 engine.

  A custom utility whose `transform` returns a multi-declaration object now emits a single class keyed on the utility's
  `className` (matching the legacy engine) instead of shattering into separate per-property atoms. This restores:

  - **Grouping** — `spaceX: { className: 'space-x', transform: (v) => ({ marginLeft: v, marginRight: v }) }` used as
    `css({ spaceX: '4' })` emits `.space-x_4 { margin-left: …; margin-right: … }`.
  - **Token resolution** — the `values` category is resolved before the callback runs (`boxColor: 'red'` →
    `var(--colors-red)`).
  - **`!important`** — preserved through the transform result.
  - **Conditions returned by the transform** — `_hover`/child selectors lower to real selectors.

  Recipes that exercise utility transforms get the same token-resolution and nested-condition fix.
