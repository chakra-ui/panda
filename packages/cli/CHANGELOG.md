# @pandacss/cli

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
  - @pandacss/types@2.9.0
  - @pandacss/config@2.9.0
  - @pandacss/compiler-shared@2.9.0

## 2.8.0

### Patch Changes

- Updated dependencies [23de7bf]
- Updated dependencies [3738876]
- Updated dependencies [f3cafc1]
- Updated dependencies [1f77705]
  - @pandacss/compiler@2.8.0
  - @pandacss/compiler-shared@2.8.0
  - @pandacss/config@2.8.0
  - @pandacss/types@2.8.0

## 2.7.0

### Minor Changes

- 9c2f69d: Add `jsxFramework: 'solid-v2'` to generate JSX for Solid 2. It imports from `solid-js` and `@solidjs/web`,
  and uses Solid 2's `merge`, `omit` and context providers. Keep `jsxFramework: 'solid'` for Solid 1.

### Patch Changes

- d93c544: Fix `--watch` crashing on Windows right after the first build with `regex_error(error_escape)`.
- Updated dependencies [f7ecf2e]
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
- Updated dependencies [f3a1819]
  - @pandacss/config@2.7.0
  - @pandacss/compiler@2.7.0
  - @pandacss/compiler-shared@2.7.0
  - @pandacss/types@2.7.0

## 2.6.0

### Patch Changes

- b6f8cd3: Fix watch rebuild failures caused by unrelated binary files such as `.DS_Store` in source directories.
- 104fa4e: Opening a `panda studio` link from an earlier run now tells you the link is out of date and lets you copy the
  command to start again, instead of asking for a token the URL already has.
- Updated dependencies [ac843d6]
- Updated dependencies [8825a2c]
- Updated dependencies [4f9a899]
- Updated dependencies [cb2abf1]
- Updated dependencies [d863086]
- Updated dependencies [b6f8cd3]
- Updated dependencies [ead8c89]
- Updated dependencies [02eff44]
- Updated dependencies [f9c0ecf]
- Updated dependencies [104ab25]
  - @pandacss/config@2.6.0
  - @pandacss/compiler@2.6.0
  - @pandacss/compiler-shared@2.6.0
  - @pandacss/types@2.6.0

## 2.5.0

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
  - @pandacss/config@2.5.0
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
  - @pandacss/config@2.4.0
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
  - @pandacss/types@2.3.0
  - @pandacss/config@2.3.0

## 2.2.0

### Patch Changes

- e9d19e3: Improve config loading:

  - Faster when `panda.config.ts` imports a large package, like a design system. Only the parts you import are loaded.
  - Importing tokens from a UI library whose components use `window` no longer fails.

- Updated dependencies [0a95d5d]
- Updated dependencies [e9d19e3]
- Updated dependencies [e71a5ed]
- Updated dependencies [4bc239a]
- Updated dependencies [e899f53]
- Updated dependencies [9d5077d]
- Updated dependencies [d5fb171]
- Updated dependencies [da7c333]
- Updated dependencies [1744ddd]
  - @pandacss/compiler@2.2.0
  - @pandacss/config@2.2.0
  - @pandacss/compiler-shared@2.2.0
  - @pandacss/types@2.2.0

## 2.1.2

### Patch Changes

- 30465d3: `panda` starts faster. Installed presets load with Node instead of being re-bundled on every run, and a build
  no longer loads the code for `init` and `debug`.

  - `@pandacss/preset-base`, `@pandacss/preset-panda` and `@pandacss/preset-typography` are now ESM-only, like the rest
    of v2.
  - Generated `styled-system/patterns` files are reformatted once.

- Updated dependencies [7f36e78]
- Updated dependencies [d941e4a]
- Updated dependencies [69ccc9f]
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
  - @pandacss/config@2.1.2
  - @pandacss/compiler-shared@2.1.2
  - @pandacss/types@2.1.2

## 2.1.1

### Patch Changes

- Updated dependencies [576c72a]
- Updated dependencies [a63cb20]
- Updated dependencies [24718f4]
- Updated dependencies [b220f62]
- Updated dependencies [24718f4]
- Updated dependencies [8b6f7e0]
  - @pandacss/compiler@2.1.1
  - @pandacss/compiler-shared@2.1.1
  - @pandacss/config@2.1.1
  - @pandacss/types@2.1.1

## 2.1.0

### Patch Changes

- 24ed80f: `--include` now accepts brace globs, and repeating the flag scans every glob. Commas are part of the glob,
  not separators.

  ```sh
  # brace globs work
  panda cssgen --include "src/**/*.{ts,tsx}"

  # repeat the flag for more than one glob
  panda cssgen --include "src/**/*.tsx" --include "app/**/*.tsx"
  ```

  If you used a comma-separated list, repeat the flag instead (same for `panda lib --files`):

  ```diff
  - panda cssgen --include "src/**/*.tsx,app/**/*.tsx"
  + panda cssgen --include "src/**/*.tsx" --include "app/**/*.tsx"
  ```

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
  - @pandacss/config@2.1.0
  - @pandacss/types@2.1.0

## 2.0.1

### Patch Changes

- Updated dependencies [0ad1e26]
- Updated dependencies [f9459ce]
  - @pandacss/compiler@2.0.1
  - @pandacss/compiler-shared@2.0.1
  - @pandacss/config@2.0.1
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
  - @pandacss/compiler@2.0.0
  - @pandacss/compiler-shared@2.0.0
  - @pandacss/config@2.0.0
  - @pandacss/types@2.0.0

## 2.0.0-beta.20

### Major Changes

- 9e45720: Remove Qwik JSX support:

  - `jsxFramework: 'qwik'` no longer generates `styled`, `Box`, or pattern components.
  - To migrate, remove `jsxFramework` and style Qwik components with `css()`, `cva()`, and pattern functions on the
    `class` attribute.

### Patch Changes

- Updated dependencies [882730a]
- Updated dependencies [9e45720]
- Updated dependencies [883ecd6]
- Updated dependencies [882730a]
  - @pandacss/compiler@2.0.0-beta.20
  - @pandacss/types@2.0.0-beta.20
  - @pandacss/compiler-shared@2.0.0-beta.20
  - @pandacss/config@2.0.0-beta.20

## 2.0.0-beta.19

### Minor Changes

- 35e2ffc: Add `panda debug --zip` to write the debug dump as a single `.zip` archive, so it's easier to attach to a bug
  report.

### Patch Changes

- Updated dependencies [384cfff]
- Updated dependencies [c7f0dae]
- Updated dependencies [f256055]
- Updated dependencies [1f702e2]
- Updated dependencies [5078304]
  - @pandacss/compiler@2.0.0-beta.19
  - @pandacss/compiler-shared@2.0.0-beta.19
  - @pandacss/config@2.0.0-beta.19
  - @pandacss/types@2.0.0-beta.19

## 2.0.0-beta.18

### Minor Changes

- aad2017: Add `--outdir` to `panda cssgen`, so `--splitting` can write its files somewhere you publish instead of only
  the configured `outdir`. Passing `--outfile` alongside `--splitting` now says it's ignored rather than dropping it
  silently.
- 048c70c: `panda codegen` no longer writes `styled-system/specs/design-system.json`. Pass `--spec` to get it. Nothing
  else in the build reads the file, and on a config with a few hundred semantic tokens it was about half of codegen
  time.

  `--spec` works on `codegen`, `build` and `lib`. Add a path to put it somewhere else: `panda codegen --spec=meta.json`.
  `panda lib --spec` writes it beside `preset.mjs` so you can ship it with a design system.

- 4db4f75: `panda lib --spec` now records the spec in `panda/lib.json` as `spec`, relative to the manifest like `preset`
  and `buildInfo`. Tooling that reads the manifest can tell whether a package shipped one instead of trying the path.

  A `--spec` path that package.json `files` would not publish is left out with a `design_system_spec_not_publishable`
  warning, so the manifest never points at a file that did not ship.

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

- 4466ac3: Pin the presets `panda init` installs to the CLI's own version. An unpinned install resolved the `latest`
  tag, so a v2 prerelease project got v1 presets.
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
- Updated dependencies [c09573a]
- Updated dependencies [c9dd0f0]
  - @pandacss/compiler@2.0.0-beta.18
  - @pandacss/compiler-shared@2.0.0-beta.18
  - @pandacss/config@2.0.0-beta.18
  - @pandacss/types@2.0.0-beta.18

## 2.0.0-beta.17

### Minor Changes

- 597d2cb: `panda analyze` now prints a ranked table for utilities, patterns, and keyframes, with the configured names
  no scanned file uses, instead of a single count. Running it without `--scope` prints every section, so the `all` value
  is gone. Shorthands count as their longhand. `--unused` prints only the configured names nobody uses, one per line,
  for pasting into a deprecation PR or diffing between runs.
- 597d2cb: Remove the `--report` and `--ui` flags from `panda analyze`, along with the bundled HTML report and its live
  server. The command keeps the usage summary, the token and recipe tables, `--scope`, `--limit`, `--json`, and
  `--outfile`, so scripts and CI keep the same JSON report.

### Patch Changes

- 597d2cb: Fix `panda analyze` listing CSS keys from a local `cva` or `sva` body as recipes, and add a flat `usages`
  list to the JSON report so scripts can answer "who uses this token" without joining tables.
- Updated dependencies [597d2cb]
- Updated dependencies [597d2cb]
- Updated dependencies [5b9a056]
- Updated dependencies [1ca20ab]
- Updated dependencies [8d29caa]
- Updated dependencies [323af68]
- Updated dependencies [55cab2b]
- Updated dependencies [bb47c38]
- Updated dependencies [774529f]
- Updated dependencies [e82613b]
  - @pandacss/compiler-shared@2.0.0-beta.17
  - @pandacss/compiler@2.0.0-beta.17
  - @pandacss/types@2.0.0-beta.17
  - @pandacss/config@2.0.0-beta.17

## 2.0.0-beta.16

### Major Changes

- ef14fc5: Remove the `syntax` config option and the `template-literal` authoring mode. Drop `syntax` from your config
  and the `--syntax` flag from `panda init`, and write styles with the object syntax: `css({ color: 'red' })` instead of
  `` css`color: red` ``.

### Patch Changes

- 80e62a1: Update `panda --help` for citty 0.2. Flags now show value hints (`--cwd=<dir>`), `--color` / `--no-color` are
  both listed, and unknown-command errors drop the `[error]` prefix.
- ce90eda: Keep `panda --help` readable. The `--cwd` flag no longer prints your resolved working directory as its
  default, which was padding every other option off the right edge of the terminal.
- b9e7cd9: Fail on non-numeric values for `--max-warnings`, `--watch-debounce`, `--limit`, and `--ui-port`. A typo like
  `--max-warnings=abc` used to be ignored, which silently turned the warning gate off in CI.
- Updated dependencies [a5bab14]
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
  - @pandacss/config@2.0.0-beta.16
  - @pandacss/compiler@2.0.0-beta.16
  - @pandacss/compiler-shared@2.0.0-beta.16
  - @pandacss/types@2.0.0-beta.16

## 2.0.0-beta.15

### Patch Changes

- Updated dependencies [8b43347]
- Updated dependencies [02bd0ad]
- Updated dependencies [ec65db3]
- Updated dependencies [ec65db3]
- Updated dependencies [02bd0ad]
- Updated dependencies [ec65db3]
- Updated dependencies [7c8a215]
- Updated dependencies [8885864]
- Updated dependencies [e18eeb3]
- Updated dependencies [2d5d152]
  - @pandacss/compiler@2.0.0-beta.15
  - @pandacss/compiler-shared@2.0.0-beta.15
  - @pandacss/types@2.0.0-beta.15
  - @pandacss/config@2.0.0-beta.15

## 2.0.0-beta.14

### Patch Changes

- Updated dependencies [10014b4]
- Updated dependencies [a4f3944]
- Updated dependencies [9bcdcb0]
- Updated dependencies [ef7ffc7]
- Updated dependencies [6bcc885]
  - @pandacss/compiler@2.0.0-beta.14
  - @pandacss/compiler-shared@2.0.0-beta.14
  - @pandacss/config@2.0.0-beta.14
  - @pandacss/types@2.0.0-beta.14

## 2.0.0-beta.13

### Patch Changes

- Updated dependencies [b621edb]
  - @pandacss/compiler@2.0.0-beta.13
  - @pandacss/compiler-shared@2.0.0-beta.13
  - @pandacss/config@2.0.0-beta.13
  - @pandacss/types@2.0.0-beta.13

## 2.0.0-beta.12

### Patch Changes

- Updated dependencies [172c52f]
- Updated dependencies [98aaa76]
- Updated dependencies [ceb8d8d]
- Updated dependencies [28ee00a]
- Updated dependencies [604b103]
- Updated dependencies [25137db]
- Updated dependencies [c2fcd98]
- Updated dependencies [8ccb118]
- Updated dependencies [fad2f12]
- Updated dependencies [736358d]
- Updated dependencies [28ee00a]
  - @pandacss/compiler@2.0.0-beta.12
  - @pandacss/compiler-shared@2.0.0-beta.12
  - @pandacss/config@2.0.0-beta.12
  - @pandacss/types@2.0.0-beta.12

## 2.0.0-beta.11

### Patch Changes

- Updated dependencies [c7f949a]
  - @pandacss/compiler@2.0.0-beta.11
  - @pandacss/compiler-shared@2.0.0-beta.11
  - @pandacss/config@2.0.0-beta.11
  - @pandacss/types@2.0.0-beta.11

## 2.0.0-beta.10

### Minor Changes

- adc2142: Fold `panda info` into `panda doctor`. Doctor now prints the project summary and remains the pass/fail health
  check; `panda info` is removed.
- 2fa2373: `panda init -i` runs the setup wizard again, including prompts for `outExtension` and `jsxStyleProps`, with
  colored terminal output and next-step hints.
- 52e84e6: Add native cascade-layer polyfill via `polyfill` / `--polyfill` (no PostCSS plugin required).
- 45bcfc1: `panda init --no-install` is now `--skip-presets`. Same idea: scaffold a bare config without adding the
  default preset packages. Programmatic callers use `skipPresets` instead of `install: false`.

  ```bash
  panda init --skip-presets
  ```

### Patch Changes

- 05e085d: Fix `panda lib` / `panda buildinfo` writing `panda: "*"` when the design system has no `@pandacss/dev` peer.
  That range couldn't hydrate (`manifest requires Panda *`). Both commands now fall back to the running Panda major (for
  example `^2.0.0`). Pass `--panda` to set the range yourself.
- f8027f3: Fix CSS cascade order, token pruning, and conditional JSX spreads where a later static prop overrides a
  spread. Design-system tree-shaking now runs before every CSS read/write path, not only `cssgen` / `writeCss`.

  `getSplitCss()` is a breaking shape change for direct callers:

  ```ts
  // before
  const files = compiler.getSplitCss()

  // after
  const { files, diagnostics } = compiler.getSplitCss()
  ```

- 05e085d: `panda lib` publishes machine artifacts under `./panda/*`, with manifest `files` paths relative to the lib
  outdir. Recipe/pattern runtime overlays only kick in when the design system owns that category.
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
  - @pandacss/config@2.0.0-beta.10
  - @pandacss/types@2.0.0-beta.10

## 2.0.0-beta.9

### Minor Changes

- Add `--profile` to any command. It writes `trace.json` and `timings.json` to `.panda/` (or into
  `panda debug --outdir`). Open the trace in `chrome://tracing` or `ui.perfetto.dev`. Replaces v1's `--cpu-prof`.

### Patch Changes

- Design-system build info loads more reliably when packages are nested, files are stale, or options do not match. You
  get clearer errors for token conflicts and mismatched config.
- Faster CLI startup: flag parsing no longer loads zod on every `panda` run.
- Support `minify` as a top-level config key. `cssgen` reads it from config; `--minify` still overrides it.
- `panda lib` omits inferred `files` that package.json `"files"` would not publish, and warns with a `--files` tip for
  dist-only packages.
- Fix `panda --watch` crashing on macOS when FSEvents drops events. The watcher now re-scans instead of exiting.

## 2.0.0-beta.6

### Minor Changes

- Add `panda lib` to package a Panda design system.

  It scans your library source, writes `panda.lib.json`, `panda.buildinfo.json`, and `panda.preset.mjs`, then syncs the
  package exports. It can also run in watch mode.

  Consumers also get token conflict warnings when the app and design system define the same token path; the app value
  wins. If a library's build info is stale, Panda re-extracts its manifest `files` instead of failing the build.

### Patch Changes

- Add `panda analyze` reports. You can write JSON, open a static HTML report, or run the live report UI.

## 2.0.0-beta.4

### Minor Changes

- Add a `--include` flag to the scanning commands (`panda`, `build`, `dev`, `check`, `cssgen`, `debug`, `info`,
  `buildinfo`) to override the config's `include` globs for a single run. The flag is repeatable and accepts
  comma-separated values, and replaces (does not merge with) the configured globs — useful for scanning a subset of
  files in CI or one-off builds.

## 2.0.0-beta.2

### Patch Changes

- Skip rewriting generated files when the content is unchanged, so watch mode no longer bumps mtimes and triggers extra
  reloads/rebuilds for no-op codegen and CSS writes.

  The compiler write APIs now use object params consistently:

  - `writeArtifacts({ outdir, cwd, forceImportExtension, artifacts })`
  - `writeCss({ outfile, cwd, emitLayerDeclaration })`
  - `writeSplitCss({ outdir, cwd })`

## 2.0.0-beta.1

### Minor Changes

- Add the default `panda` command (no subcommand) that runs the full build — codegen then cssgen — in a single driver
  pass, restoring the v1 ergonomic where the common case is one word.

  - Shares the build across both passes (one config load, merged diagnostics, one summary line).
  - Supports `--outdir`, `--outfile`, `--splitting`, `--clean`, `--check`, `--watch`, and the common flags. `--outdir`
    relocates both the generated system and the CSS file under one root.
  - Named subcommands (`codegen`, `cssgen`, `init`, …) must come first (`panda codegen …`); a leading flag runs the
    default build (`panda --watch`).

- Add the `panda debug` command — dumps the resolved config and per-file extraction for bug reports.

  - writes `info.json` (platform, node, config path), `config.json`, `<file>.extract.json` per source, and the project
    `styles.css` under `<outdir>/debug`.
  - flags: `--outdir`, `--dry` (print to stdout), `--only-config`.
  - v2 emits atomic CSS at the project level, so the dump carries one project stylesheet rather than a per-file slice.

### Patch Changes

- Scaffold and install the default presets in `panda init` so new projects are styled out of the box.

  v2 resolves presets explicitly — a config without `presets` produces a bare system (no `bg`/`color` utilities, no
  `fontSizes`/spacing scales, no `_hover`/`_active` conditions). The generated `panda.config.ts` now includes
  `presets: ['@pandacss/preset-base', '@pandacss/preset-panda']`, and `panda init` installs both as devDependencies of
  the project so the string specifiers resolve from the project root — including under pnpm's isolated `node_modules`.

  - the package manager is detected from the `packageManager` field (corepack), then the lockfile, defaulting to npm.
  - `--no-install` opts out: scaffolds a bare config (`presets: []`) and installs nothing.
  - with no usable `package.json`, the config is scaffolded bare and a hint explains what to add — codegen still
    succeeds.
  - re-running `init` on an existing config doesn't touch dependencies; `--force` re-scaffolds and installs.

- Improve the CLI surface with standard devtool commands and version output.

  - Add `panda build`, `panda dev`, `panda check`, `panda info`, and `panda doctor`.
  - Keep advanced `codegen`, `cssgen`, and `buildinfo` commands working.
  - Replace `inspect` with `info` and `validate` with `doctor`.
  - Replace `--silent`, `--quiet`, and `--verbose` with `--log-level`.
  - Use kebab-case shared flags like `--max-warnings`, `--watch-debounce`, `--trace-output`, and `--trace-file`.
  - Validate CLI flags with typed schemas and report invalid values clearly.
  - Fix `panda --version` and `panda -v` to print the CLI package version.

## 2.0.0-beta.0

### Major Changes

- Panda CSS v2 — the compiler hot path is rewritten in Rust (Oxc-based engine) and shipped via the native
  `@pandacss/compiler` binding, with a `@pandacss/compiler-wasm` build for the browser. This is the first `2.0.0-beta`
  pre-release.

  Highlights:

  - Rust/Oxc extraction and CSS emission replacing the `ts-morph` + `ts-evaluator` pipeline.
  - CLI published as `@pandacss/cli` (the `panda` / `pandacss` binaries are unchanged).
  - v1 (`1.x`) remains on the `latest` dist-tag; v2 betas publish under the `beta` dist-tag.

  Since `@pandacss/**` is a fixed version group, this major bump applies to every published Panda package.
