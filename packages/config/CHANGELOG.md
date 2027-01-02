# @pandacss/config

## 2.9.0

### Patch Changes

- 2cdffa1: Stop showing `panda_call_unextractable` warnings for code you didn't write. With `transform: true` and a
  `designSystem`, Panda no longer checks the design system's generated files, such as `cva.js` and `sva.js`. You still
  get warnings for your own code and the design system's components.
- Updated dependencies [5a53028]
- Updated dependencies [edc5643]
  - @pandacss/types@2.9.0
  - @pandacss/compiler-shared@2.9.0

## 2.8.0

### Patch Changes

- @pandacss/compiler-shared@2.8.0
  - @pandacss/types@2.8.0

## 2.7.0

### Minor Changes

- 9c2f69d: Add `jsxFramework: 'solid-v2'` to generate JSX for Solid 2. It imports from `solid-js` and `@solidjs/web`,
  and uses Solid 2's `merge`, `omit` and context providers. Keep `jsxFramework: 'solid'` for Solid 1.

### Patch Changes

- f7ecf2e: Fix `import.meta.dirname` and `import.meta.filename` in the config pointing at Panda's bundled copy.
- Updated dependencies [af5cf02]
- Updated dependencies [9c2f69d]
  - @pandacss/compiler-shared@2.7.0
  - @pandacss/types@2.7.0

## 2.6.0

### Patch Changes

- ac843d6: Fixed CommonJS presets built with `tsc` failing to load, or being silently ignored, in a `"type": "module"`
  project.
- 8825a2c: Fixed `panda.config.ts` failing to load tsconfig path aliases when the tsconfig doesn't include the config
  file.
- 4f9a899: Fixed design system patterns and recipes ignoring your app's conditions, breakpoints, utilities, or tokens.
- @pandacss/compiler-shared@2.6.0
  - @pandacss/types@2.6.0

## 2.5.0

### Patch Changes

- Updated dependencies [f1af4f6]
- Updated dependencies [88793a5]
- Updated dependencies [ce96574]
  - @pandacss/compiler-shared@2.5.0
  - @pandacss/types@2.5.0

## 2.4.0

### Patch Changes

- Updated dependencies [53f924c]
- Updated dependencies [5105a71]
  - @pandacss/compiler-shared@2.4.0
  - @pandacss/types@2.4.0

## 2.3.0

### Patch Changes

- Updated dependencies [aa90e4a]
- Updated dependencies [675fa00]
- Updated dependencies [f01a419]
- Updated dependencies [93269f5]
  - @pandacss/compiler-shared@2.3.0
  - @pandacss/types@2.3.0

## 2.2.0

### Patch Changes

- e9d19e3: Improve config loading:

  - Faster when `panda.config.ts` imports a large package, like a design system. Only the parts you import are loaded.
  - Importing tokens from a UI library whose components use `window` no longer fails.

- @pandacss/compiler-shared@2.2.0
  - @pandacss/types@2.2.0

## 2.1.2

### Patch Changes

- 69ccc9f: `panda.config.ts` loads faster, and an error in your config is reported once instead of running the config
  again.
- db5d9b7: Fixed issue where `panda codegen` failed with `design_system_export_missing` for `./jsx` when using a
  `designSystem` without `jsxFramework`.
- 30465d3: `panda` starts faster. Installed presets load with Node instead of being re-bundled on every run, and a build
  no longer loads the code for `init` and `debug`.

  - `@pandacss/preset-base`, `@pandacss/preset-panda` and `@pandacss/preset-typography` are now ESM-only, like the rest
    of v2.
  - Generated `styled-system/patterns` files are reformatted once.

- @pandacss/compiler-shared@2.1.2
  - @pandacss/types@2.1.2

## 2.1.1

### Patch Changes

- @pandacss/compiler-shared@2.1.1
- @pandacss/types@2.1.1

## 2.1.0

### Patch Changes

- Updated dependencies [cd08564]
- Updated dependencies [1469790]
  - @pandacss/compiler-shared@2.1.0
  - @pandacss/types@2.1.0

## 2.0.1

### Patch Changes

- @pandacss/compiler-shared@2.0.1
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
  - @pandacss/compiler-shared@2.0.0
  - @pandacss/types@2.0.0

## 2.0.0-beta.20

### Patch Changes

- Updated dependencies [9e45720]
- Updated dependencies [883ecd6]
  - @pandacss/types@2.0.0-beta.20
  - @pandacss/compiler-shared@2.0.0-beta.20

## 2.0.0-beta.19

### Patch Changes

- Updated dependencies [384cfff]
- Updated dependencies [5078304]
  - @pandacss/compiler-shared@2.0.0-beta.19
  - @pandacss/types@2.0.0-beta.19

## 2.0.0-beta.18

### Minor Changes

- c09573a: `extend` now decides whether you add to a preset or replace it. Write a theme key without `extend` and it
  replaces what a preset put there instead of merging into it.

  Replacement happens at the entry you name, so `theme.tokens.colors` replaces the color scale and leaves `spacing`
  alone, and `theme.recipes.button` replaces that one recipe. Keys whose entries are plain values, like `breakpoints`,
  replace whole.

  If you relied on a bare key merging, add `extend` to keep the old result.

### Patch Changes

- c5c4e2b: Keep the `node:` prefix on built-in imports in the published output. tsup was stripping it, so Deno refused
  to load Panda's files directly with `Import "child_process" not a dependency`.
- Updated dependencies [c9dd0f0]
- Updated dependencies [048c70c]
- Updated dependencies [4db4f75]
- Updated dependencies [8bbb6bb]
- Updated dependencies [c014979]
  - @pandacss/compiler-shared@2.0.0-beta.18
  - @pandacss/types@2.0.0-beta.18

## 2.0.0-beta.17

### Patch Changes

- Updated dependencies [597d2cb]
- Updated dependencies [597d2cb]
- Updated dependencies [5b9a056]
- Updated dependencies [1ca20ab]
- Updated dependencies [323af68]
  - @pandacss/compiler-shared@2.0.0-beta.17
  - @pandacss/types@2.0.0-beta.17

## 2.0.0-beta.16

### Patch Changes

- a5bab14: Report config load failures against the config file instead of a base64 `data:` URL. A missing dependency now
  reads `Cannot find package 'x' imported from …`, and your config is no longer evaluated twice on failure.
- Updated dependencies [dfb17b2]
- Updated dependencies [dea1ef5]
- Updated dependencies [c58d45d]
- Updated dependencies [af261f5]
- Updated dependencies [ef14fc5]
  - @pandacss/compiler-shared@2.0.0-beta.16
  - @pandacss/types@2.0.0-beta.16

## 2.0.0-beta.15

### Minor Changes

- e18eeb3: Add `theme.viewTransitions` so a preset can name shared view-transition bags. Call `viewTransition('slide')`
  and Panda inlines `"vt_slide"`. Unused names stay out of the CSS.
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

### Patch Changes

- Updated dependencies [8b43347]
- Updated dependencies [ec65db3]
- Updated dependencies [02bd0ad]
- Updated dependencies [e18eeb3]
- Updated dependencies [2d5d152]
  - @pandacss/compiler-shared@2.0.0-beta.15
  - @pandacss/types@2.0.0-beta.15

## 2.0.0-beta.14

### Patch Changes

- @pandacss/compiler-shared@2.0.0-beta.14
- @pandacss/types@2.0.0-beta.14

## 2.0.0-beta.13

### Patch Changes

- @pandacss/compiler-shared@2.0.0-beta.13
- @pandacss/types@2.0.0-beta.13

## 2.0.0-beta.12

### Patch Changes

- @pandacss/compiler-shared@2.0.0-beta.12
- @pandacss/types@2.0.0-beta.12

## 2.0.0-beta.11

### Patch Changes

- @pandacss/compiler-shared@2.0.0-beta.11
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

- 05e085d: Fix `panda lib` / `panda buildinfo` writing `panda: "*"` when the design system has no `@pandacss/dev` peer.
  That range couldn't hydrate (`manifest requires Panda *`). Both commands now fall back to the running Panda major (for
  example `^2.0.0`). Pass `--panda` to set the range yourself.
- 05e085d: Stop `panda lib` from writing unpublishable peer ranges into `panda.lib.json`. A `catalog:` or `workspace:*`
  `@pandacss/dev` range now falls back to the running Panda's major instead of being stamped verbatim. Pass
  `--panda <range>` to set one explicitly.
- 05e085d: `panda lib` publishes machine artifacts under `./panda/*`, with manifest `files` paths relative to the lib
  outdir. Recipe/pattern runtime overlays only kick in when the design system owns that category.
- Updated dependencies [05e085d]
- Updated dependencies [f8027f3]
- Updated dependencies [ebe9f5b]
- Updated dependencies [52e84e6]
- Updated dependencies [a79c917]
- Updated dependencies [2714583]
  - @pandacss/compiler-shared@2.0.0-beta.10
  - @pandacss/types@2.0.0-beta.10

## 2.0.0-beta.9

### Minor Changes

- Bring back `cssgen:done` as an observe-only hook for final CSS from CLI, Vite, and PostCSS. Use `optimize` or PostCSS
  if you need to mutate CSS.

### Patch Changes

- Design-system build info loads more reliably when packages are nested, files are stale, or options do not match. You
  get clearer errors for token conflicts and mismatched config.
- Config bundling loads rolldown only when your config needs it, so simple commands start faster.
- Clearer `designSystem` errors for bad manifests, missing exports, unsupported protocols, and duplicate names.
- `panda lib` keeps array-form package.json `exports` and warns when it overwrites a subpath you already set.
- `panda lib` omits inferred `files` that package.json `"files"` would not publish, and warns with a `--files` tip for
  dist-only packages.
- `panda lib` resolves `npm:` peer aliases (like `npm:@pandacss/dev@^3.0.0`) into a real `panda` range in the manifest,
  same as `workspace:` and `catalog:`.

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

## 2.0.0-beta.1

### Patch Changes

- Fix config loading failing with `The argument 'filename' must be a file URL … Received 'data:…'` when the config
  imports a CommonJS preset that uses `require()` (e.g. `pandacss-preset-typography`).

  The bundled config is now evaluated from a temporary file (imported via a `file://` URL) instead of a `data:` URL, so
  rolldown's `createRequire(import.meta.url)` interop resolves against a real path. Falls back to a `data:` URL when the
  temp file can't be written. This also loads faster for larger configs.

- Fix the `preset:resolved` hook missing its `utils` argument. Plugin authors can now use `omit` / `pick` / `traverse`
  inside `preset:resolved` (matching `config:resolved` and v1).

## 1.x and earlier

See the [v1 changelog](https://github.com/chakra-ui/panda/blob/v1/packages/config/CHANGELOG.md).
