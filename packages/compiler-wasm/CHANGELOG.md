# @pandacss/compiler-wasm

## 2.9.0

### Patch Changes

- b6d3277: Fix missing base styles when part of a JSX `css` prop is conditional, such as
  `css={[{ p: '4' }, active && { p: '2' }]}`.
- e62af23: Fix missing CSS when `keyframes()`, `positionTry()`, `viewTransition()` or a template string contains a
  condition, like `keyframes({ to: { opacity: open ? 1 : 0 } })`.
- e62af23: Fix `cva()` and `sva()` keys from a conditional spread always being applied when `transform: true`, like
  `cva({ ...(ok && { base }), variants })`.
- 4a98a3e: Fix missing CSS when a conditional spread sets a property that's also set elsewhere in the same object, like
  `css({ fill: 'red', ...(ok && { fill: 'blue' }) })`. With `transform: true`, recipe variants and `keyframes()` calls
  that depend on a condition now stay at runtime.
- 5a53028: Fix the JSX `css` prop type rejecting `false`, `null`, `undefined` and nested arrays, so
  `css={[base, active && styles]}` type-checks like it does in `css()`.
- f51aa50: Source transforms now preserve TypeScript generic type arguments on JSX elements instead of truncating them
  at spaces or `>`.
- ced1fad: Fix `transform: true` applying `inputCss` and other `*Css` props to the outer element. Elements with these
  props now stay untransformed, so the component receives them.
- ee8e35c: Fix styles lost at build time that the runtime keeps.

  - `css({ color: 'red' }, { color: undefined })` keeps `red`. The same goes for `null`.
  - `css.raw(a, b)` inside another style keeps both arguments.

  With `transform: true`:

  - `<Box css={{ color: props.color, bg: 'red' }} />` no longer drops `color`.
  - `css.raw(a, active && b)` no longer ignores the condition.
  - `css({ backgroundColor: active ? 'red' : 'blue', bg: 'green' })` resolves to `green`.

- d783928: Fix `transform: true` keeping overridden classes when conditional styles overlap, such as
  `css={[a && { p: '4' }, b && { p: '2' }]}`.
- 72c170b: Fix `transform: true` keeping styles that a `cva` or `sva` variant replaces. When the base sets
  `padding: { base: '4', md: '8' }` and a variant sets `padding: '2'`, the `md` value no longer applies. Likewise, a
  variant with `padding: { md: '8' }` replaces a base of `padding: '4'`, matching the runtime.
- edc5643: Add `textDecorationInset` to the generated types, and update the bundled CSS types to `csstype` 3.2.4.

  ```ts
  css({ textDecoration: 'underline', textDecorationInset: '2px' })
  ```

  With `strictTokens` or `strictPropertyValues`, `columnRuleStyle` now only accepts valid line styles, like
  `borderTopStyle`.

- Updated dependencies [5a53028]
- Updated dependencies [edc5643]
  - @pandacss/types@2.9.0
  - @pandacss/compiler-shared@2.9.0

## 2.8.0

### Patch Changes

- 23de7bf: The condition order warning no longer fires for conditions on different pseudo-elements, like `_before` and
  `_after`, and its help no longer suggests a selector that matches nothing.
- @pandacss/compiler-shared@2.8.0
  - @pandacss/types@2.8.0

## 2.7.0

### Minor Changes

- 9c2f69d: Add `jsxFramework: 'solid-v2'` to generate JSX for Solid 2. It imports from `solid-js` and `@solidjs/web`,
  and uses Solid 2's `merge`, `omit` and context providers. Keep `jsxFramework: 'solid'` for Solid 1.

### Patch Changes

- b54d2a9: Fixed Solid components made with `styled()` and a recipe staying in memory after they unmount.
- a04b413: Fix `no-dynamic-styling` reporting `pattern.raw()` calls used as a whole style.
- a04b413: Fix `no-dynamic-styling` reporting values whose property `staticCss` covers with `['*']`.
- e9b1280: Source transforms now render a pattern component as its `jsxElement`. `<LinkOverlay href="/x">` becomes an
  `a` instead of a `div`, and your own patterns keep the element you set.
- Updated dependencies [af5cf02]
- Updated dependencies [9c2f69d]
  - @pandacss/compiler-shared@2.7.0
  - @pandacss/types@2.7.0

## 2.6.0

### Patch Changes

- cb2abf1: Fixed `consistent-property-style` rewriting a pattern's own property when it shares a name with a utility
  shorthand, like `scrollFade({ y: 32 })` to `translateY`.
- b6f8cd3: Fix watch rebuild failures caused by unrelated binary files such as `.DS_Store` in source directories.
- 02eff44: Fixed `panda cssgen --splitting` emitting an invalid `styles.css` that browsers partly ignore and Turbopack
  fails to parse. The recipe layer order now lives in `styles/layers.css`.
- @pandacss/compiler-shared@2.6.0
  - @pandacss/types@2.6.0

## 2.5.0

### Minor Changes

- 88793a5: Add the `no-dynamic-styling` lint rule, on in `recommended`. It flags style values Panda can't read at build
  time, like `css({ color })` with `color` from state, so you see the missing CSS in your editor.

### Patch Changes

- f1af4f6: Fix slow first builds with the PostCSS plugin in projects with many `include` entries (74s to 8s on 10k
  sources).
- 83a2db2: Fix the order of rules whose selectors contain `:has()` or a list of states, so the right one wins.

  - `&:has(> input:checked)` no longer overrides `&:has(> input[aria-invalid=true])` because of the `:checked` inside
    it.
  - `&:is(:hover, :focus-visible)` no longer overrides `_active`; a selector list ranks as its strongest state.
  - The lint plugin warns when two conditions on one property can't keep the order you wrote them in.

- 8cc45b4: Lint rules now point at, and fix, style values in Vue, Svelte, and Astro template attributes like
  `<Box color="{colors.red.500}" />`. Before, those values were reported against the whole tag with no fix.
- 8cc4762: Fix `no-deprecated` and `panda analyze` reporting a deprecated token when the style used a different token
  that compiles to the same CSS variable.
- ce96574: Fix `treeshakeDesignSystem` loading the wrong component's styles when several components export the same
  name, like `Root` in Ark UI–based design systems.
- 6419305: Fix styles being dropped when a condition reads a variable set by a ternary, such as
  `tone === 'quiet' ? 'blue.500' : 'orange.500'` after `const tone = loud ? 'loud' : 'quiet'`. Both branches are now
  extracted, including through `??`/`||` defaults, helper functions, and imports.
- Updated dependencies [f1af4f6]
- Updated dependencies [88793a5]
- Updated dependencies [ce96574]
  - @pandacss/compiler-shared@2.5.0
  - @pandacss/types@2.5.0

## 2.4.0

### Minor Changes

- b9d7d19: Fix type errors when your app extends a design system.

  Tokens, keyframes or conditions your app added were rejected by the design system's types, like its component props.
  Now they're accepted, including through nested design systems.

  ```ts
  import type { SystemStyleObject } from '@acme/ds/types'

  const styles: SystemStyleObject = css.raw({ animationName: 'appFade' }) // ✅ your keyframe
  ```

- 587fa95: Recipe conditions now follow the order you write them, so the one written last wins, including `_hover` and
  `_active`.

  ```ts
  base: {
    _dark: { color: 'white' },
    '&[data-active]': { color: 'red' }, // written last, wins on an active element in dark mode
  }
  ```

### Patch Changes

- c850097: Add `cornerShape` (and its per-corner variants), `baselineSource` and `dynamicRangeLimit` to the generated
  types.

  ```ts
  css({ borderRadius: '50%', cornerShape: 'squircle' })
  ```

- c6cd931: Fix source inspection missing the token on values of utilities that build their values from `theme()`, like
  `mt: '2'` or `mx: { base: '-2' }`.
- 79046e9: Fix source transforms reading a pattern's `.raw()` props as styles when it's passed to `css()`, like
  `css(fade.raw({ inset: 56 }), { overflowX: 'auto' })`. The transform now runs the pattern, so the classes match the
  generated CSS.

  Patterns without a `transform` now emit CSS, and `defaultValues` now apply to `pattern.raw()` inside `css()`.

- 98a3d5c: Fix styles not applying when a value has extra spaces or tabs inside quotes, such as `gridTemplateAreas`. The
  class on the element now matches the generated CSS, and quoted text keeps its spacing.

  ```ts
  css({ gridTemplateAreas: `"col1  col2" "col3 col4"` })
  ```

- faa1568: Resolve a `.js` import specifier to its `.ts` or `.tsx` source (and `.mjs` to `.mts`, `.cjs` to `.cts`) when
  reading values from another file, as TypeScript and bundlers do. Before, a value imported as `'./tokens.js'` or
  through a package.json `imports` map ending in `.js` was silently dropped, so its CSS was never generated.
- 5105a71: Resolve `.jsx` imports to `.tsx` sources and extensionless imports to `.mts` / `.cts` files when reading
  values from another file.
- 140b896: Fix recipe types: `splitVariantProps` keeps union props and checks variant values, config recipe `raw()`
  returns its variant props, and `cva()` / `sva()` results expose `config`.

  ```ts
  const [, rest] = button.splitVariantProps(props) // rest stays a union
  const args = { ...button.raw({ size: 'lg' }), title: 'Hi' } // raw returns { size: 'lg' }
  ```

- bcc43e1: Recipes kept in a local object now compile to plain functions, so their config no longer ships in the bundle.

  ```ts
  const styles = { button: cva({ ... }) }

  styles.button({ size: 'sm' })
  ```

  This applies when the recipe is only called. Type-only uses, like `RecipeVariantProps<typeof styles.button>`, don't
  count.

- 5105a71: `optimize.treeshakeDesignSystem` now keeps the styles of design-system modules that an imported component
  imports, like a `Label` rendered by a `Checkbox`. Design systems need to rerun `panda lib` to regenerate their build
  info.
- Updated dependencies [53f924c]
- Updated dependencies [5105a71]
  - @pandacss/compiler-shared@2.4.0
  - @pandacss/types@2.4.0

## 2.3.0

### Minor Changes

- aa90e4a: `panda analyze` now counts what your config uses, not just your source files.

  - Shows where each name is used, like `3 files, globalCss` or `via animations.spin`
  - Adds a `compositions` scope for text, layer, and animation styles
  - Counts styles a design system brings in through build info
  - Fix `removeUnusedKeyframes` dropping keyframes used only through an animation token
  - Fix `removeUnusedKeyframes` dropping keyframes used under `globalCss` selectors like `p` or `h`

- f01a419: Add `jsxMatchTag` to choose which JSX components Panda reads style props from. Match by name or import path;
  the last matching rule wins.

  ```ts
  export default defineConfig({
    jsxMatchTag: [
      { from: '@tanstack/react-table', ignore: true },
      { tag: /Button$/, props: ['color'] },
    ],
  })
  ```

### Patch Changes

- 675fa00: Fix slow first builds with the PostCSS plugin in projects that have imports Panda can't resolve.
- 36b18da: Fix recipe variants emitting in alphabetical order. They follow your config again, so a later variant
  overrides an earlier one:

  ```ts
  variants: {
    visual: { solid: { padding: '1px' } },
    size: { sm: { padding: '4px' } }, // `size` wins, as declared
  }
  ```

  Slots, compound variants, `variantKeys`, and `variantMap` keep config order too.

- f01a419: Stop extracting data props from components Panda doesn't own. A prop like `columns` on a table component no
  longer emits CSS or a `nested_property` warning when its value isn't a style:

  ```tsx
  <DataTable columns={[{ header: 'Name', accessorKey: 'name' }]} />
  ```

- d1ee159: Fix tokens whose name starts with their own category, like `colors.grey50` under `colors`:

  - Generated types now list `colors.grey50` instead of `grey50`, so the token type-checks under `strictTokens` and the
    raw name no longer does.
  - `staticCss` wildcards on pattern props no longer cut nested token names short, like `red.500` becoming `500`.

- 5616e53: Fix `cva()` and `sva()` calls staying in the bundle when a variant or slot has an empty style, like
  `false: {}`.
- Updated dependencies [aa90e4a]
- Updated dependencies [675fa00]
- Updated dependencies [f01a419]
- Updated dependencies [93269f5]
  - @pandacss/compiler-shared@2.3.0
  - @pandacss/types@2.3.0

## 2.2.0

### Patch Changes

- d5fb171: Remove `pure_helper_unevaluated` warnings, which could fail builds even when the selected styles were fully
  extracted. Fix duplicate `deprecated_token_used` warnings for the same token call.
- @pandacss/compiler-shared@2.2.0
  - @pandacss/types@2.2.0

## 2.1.2

### Patch Changes

- 7f36e78: Fixed styles going missing in Astro, Svelte and Vue files when the markup uses syntax Panda didn't read
  correctly, such as a regex or comment inside an expression. `css()` calls in Astro client `<script>` blocks now get
  their CSS too.
- d941e4a: Fixed a boolean utility's `false` value, like `md: { srOnly: false }`, missing from the stylesheet.
- b8e2b5b: Fixed recipe rules being emitted twice when both your app and a `designSystem` package use the same recipe.
- 30465d3: `panda` starts faster. Installed presets load with Node instead of being re-bundled on every run, and a build
  no longer loads the code for `init` and `debug`.

  - `@pandacss/preset-base`, `@pandacss/preset-panda` and `@pandacss/preset-typography` are now ESM-only, like the rest
    of v2.
  - Generated `styled-system/patterns` files are reformatted once.

- d8c494c: Fix `token.var()` references for token keys containing dots, such as `spacing.1.5`, so they match the emitted
  CSS variables, including when hashing is enabled.

  Restore v1 behavior for negative spacing: `token.var()` returns the original positive variable, while `token()` keeps
  returning the negated value.

  Emoji in token keys are no longer escaped in CSS variable names, matching v1.

- b806435: Generated pattern and style helpers no longer recreate their regular expressions on every call.
- 645d370: Fixed generated code failing to type-check with `outExtension: 'ts'`. `styled-system` now passes a strict
  type check for React, Preact, Solid, and Vue, and the JSX declarations use far fewer `any` types.
- 4842f3c: Add style extraction for `.mdx` files in `include`. Panda now extracts JSX style props and `css()` calls from
  MDX while skipping code examples in Markdown.
- 145f6d2: Fixed an issue where a color with an opacity modifier and `!important` or `!`, like
  `brand.500/60 !important`, warned about an invalid opacity modifier.
- 164508e: Style helpers can now destructure their parameters, declare local `const` / `let` values, spread objects, and
  call other helpers, and Panda still extracts their styles. A helper Panda can't evaluate now warns with
  `pure_helper_unevaluated` instead of silently skipping its styles.

  Default values of parameters and destructured props, like `function Button({ size = 'md' })`, generate CSS again.

- 42ff936: Fixed config recipes throwing `TypeError: v.charCodeAt is not a function` when `hash: true` is set.
- b8e2b5b: Recipe CSS is now grouped like atomic CSS, with shared media queries and merged rules, for smaller output
  that matches v1's ordering.
- 802eb61: Fixed slot recipes overriding recipe variants in minified production builds, like Vite 8's default build.
- 3f41f62: In recipes and `globalCss`, the later key now wins when two keys set the same CSS property, as in v1.

  - Shorthands and utilities follow key order: `{ bgColor: 'red', backgroundColor: 'blue' }` gives `blue`.
  - `textStyle`, `layerStyle` and `animationStyle` expand in place, so a property must come after them to override them:

    ```ts
    { color: 'blue', textStyle: 'body' } // the text style's color
    { textStyle: 'body', color: 'blue' } // blue
    ```

  - Design systems need to rerun `panda lib` to regenerate their build info.

- a1c495c: Fixed a TypeScript error when passing `css` or style props in the `styled` factory's `defaultProps`. The
  styles were already applied at runtime, only the types rejected them.
- 22ba83d: You can pass a readonly `slots` array to `sva()` again. A `slots` array declared `as const` no longer fails
  with TS4104, so you can reuse it in your own types:

  ```ts
  const slots = ['root', 'label'] as const
  type Slot = (typeof slots)[number]

  const field = sva({ slots, base: { root: { color: 'red' }, label: { color: 'blue' } } })
  ```

- @pandacss/compiler-shared@2.1.2
  - @pandacss/types@2.1.2

## 2.1.1

### Patch Changes

- 576c72a: `colorPalette.include` and `exclude` now pick palettes by name, and each palette keeps all of its tokens.
  Themes with many nested groups can drop nested palettes from the `strictTokens` union without losing any virtual
  token:

  ```ts
  export default defineConfig({
    theme: {
      // `gray` stays a palette with colorPalette.1 and colorPalette.solid.bg; `gray.solid` is dropped
      colorPalette: { exclude: ['*.*'] },
    },
  })
  ```

- a63cb20: With the Vite, PostCSS, webpack, or Bun plugins, your stylesheet only needs the top-level layer order. Slot
  recipes no longer override recipe variants:

  ```css
  @layer reset, base, tokens, recipes, utilities;
  ```

  If you added `@layer recipes.base, …` lines as a workaround, you can remove them.

- 24718f4: Fix dev and watch mode ignoring edits and new files matched by an `include` glob outside the project root,
  such as a sibling package in a monorepo:

  ```ts
  include: ['./src/**/*.tsx', '../../packages/ui/src/**/*.tsx']
  ```

- b220f62: `strictTokens` now accepts common CSS keywords that have no token to replace them, like `maxWidth: 'none'`,
  `filter: 'none'`, `fill: 'none'` and `float: 'left'`. `transitionProperty` also accepts any property name or list,
  like `'opacity, transform'`.
- 24718f4: Fix watch mode ignoring changes when a file is reported through a symlink, such as a symlinked project folder
  or a pnpm workspace package.
- 8b6f7e0: `forwardProps` now types a forwarded prop from the wrapped component when it shares a name with a style prop,
  so a component's own `position` or `translate` prop no longer conflicts with the CSS one:

  ```tsx
  const Handle = withContext(ImageCropper.Handle, 'handle', { forwardProps: ['position'] })

  <Handle position="ne" /> // typed as the component's `position`, not CSS `position`
  ```

  - @pandacss/compiler-shared@2.1.1
  - @pandacss/types@2.1.1

## 2.1.0

### Patch Changes

- 5da09d9: Fix missing styles when a ternary tests a runtime value initialized with `??`, `||`, or `&&`. Keep both
  reachable style branches instead of treating the fallback as a constant.
- ee5c50b: Fix `prefer-token` false positives for token-valued ternaries and utilities such as `flex`. Report unknown
  condition warnings through `extraction-diagnostics` in ESLint and Oxlint.
- e5a80ea: Fix recipe properties being overridden by a `textStyle`, `layerStyle`, or `animationStyle` in the same
  recipe. The property you set directly now always wins:

  ```ts
  // textStyles.body sets fontWeight: 'normal'
  base: { textStyle: 'body', fontWeight: 'medium' } // now medium, was normal
  ```

- b44b8e2: Fix `styled()` emitting component defaults such as `srcDoc` as CSS, which could break Storybook and other CSS
  builds.

  Restore extraction for `styled.tag()` options, conditional recipe defaults, and custom CSS keys in JSX spreads.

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

### Major Changes

- 9e45720: Remove Qwik JSX support:

  - `jsxFramework: 'qwik'` no longer generates `styled`, `Box`, or pattern components.
  - To migrate, remove `jsxFramework` and style Qwik components with `css()`, `cva()`, and pattern functions on the
    `class` attribute.

### Patch Changes

- Updated dependencies [9e45720]
- Updated dependencies [883ecd6]
  - @pandacss/types@2.0.0-beta.20
  - @pandacss/compiler-shared@2.0.0-beta.20

## 2.0.0-beta.19

### Patch Changes

- 384cfff: Fix conditional tokens resolving to a raw token name or one condition's value. Token-backed utilities and
  `token()` now use the token's CSS variable, including semantic tokens without `base`.
- c7f0dae: Fold values imported through a tsconfig `paths` alias, so aliased tokens and styles are included in the
  output. Bulk parsing also avoids retrying unresolved imports for every file, preventing cross-file extraction from
  slowing down as projects grow.
- f256055: Speed up watch updates when many files import the same missing module. Panda now checks that import once when
  the module is added, then refreshes every affected file.
- 1f702e2: - Transform more conditional and partially dynamic `css()` calls while preserving styles, overrides, and
  evaluation order.
  - Refresh source styles, config styles, and recipes when replacing a utility transform, so generated CSS stays
    current.
  - Apply boolean utility transforms in config styles, including `globalCss`.
  - Remove imported recipe CSS when clearing a project and keep existing styles when replacement build info is invalid.
  - Clear stale file-read errors after a successful retry with unchanged source.
  - Keep `.raw()` object output valid in arrow bodies and statements, and select numeric recipe variants using
    JavaScript values.
- 1cf1b01: Fix the published package missing its generated Node and browser WASM files. Browser builds now also apply
  codegen overlays and normalize source watcher globs like the native compiler.
- 5078304: `optimize.treeshakeDesignSystem` now keeps the parent styles a stacked design system uses, instead of
  dropping them. Rebuild the middle design system with `panda lib` to pick this up.
- Updated dependencies [384cfff]
- Updated dependencies [5078304]
  - @pandacss/compiler-shared@2.0.0-beta.19
  - @pandacss/types@2.0.0-beta.19

## 2.0.0-beta.18

### Minor Changes

- c9dd0f0: Replace `specs/tokens.json` and `specs/semantic-tokens.json` with one `specs/design-system.json` covering
  every token, condition and theme. It records what each token resolves through, so tools can answer what a semantic
  token points at and what breaks when a primitive changes. Read it with `parseDesignSystem` and query it with
  `indexDesignSystem` from `@pandacss/compiler-shared`.
- 006e5c0: Let a component's `css` prop accept some properties but not others:

  ```ts
  import type { SystemStyleObjectWith } from '../styled-system/types'

  interface ButtonProps {
    css?: SystemStyleObjectWith<'margin' | 'marginTop' | 'width'>
  }
  ```

  Conditions and nested selectors still work inside it. `SystemStyleObjectWithout<K>` is the inverse.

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

### Patch Changes

- 7e328bd: Fix `forceImportExtension` emitting declaration files that TypeScript rejects. Generated `.d.ts` re-exports
  now point at the runtime module (`export * from './css.js'`) instead of the declaration file, which no longer fails
  `tsc` with TS2846.

  Also fix `jsx/index.d.ts` reporting a duplicate `UnstyledProps` export (TS2308) — the recipe context artifacts now
  share the declaration in `types/jsx` instead of each redeclaring it.

- c9dd0f0: Fix negative spacing tokens for names containing a dot. `spacing.0.5` now generates `spacing.-0.5` instead of
  `spacing.0.-5`, so `mt: '-0.5'` resolves. Spacing tokens whose value is zero in any unit (`0`, `0px`, `0%`) no longer
  get a meaningless negative twin.
- c5c4e2b: Keep the `node:` prefix on built-in imports in the published output. tsup was stripping it, so Deno refused
  to load Panda's files directly with `Import "child_process" not a dependency`.
- c9dd0f0: Rename the compiler binding's `token_dictionary()` to `tokenDictionary()`, the only snake_case name on either
  binding.
- Updated dependencies [c9dd0f0]
- Updated dependencies [048c70c]
- Updated dependencies [4db4f75]
- Updated dependencies [8bbb6bb]
- Updated dependencies [c014979]
  - @pandacss/compiler-shared@2.0.0-beta.18
  - @pandacss/types@2.0.0-beta.18

## 2.0.0-beta.17

### Minor Changes

- 5b9a056: Add `firstThatWorks()` for ordered CSS value fallbacks, so one property can carry a modern value and a
  supported one:

  ```ts
  import { css, firstThatWorks } from 'styled-system/css'

  css({ color: firstThatWorks('oklch(55% 0.18 250)', '#0057b8') })
  ```

  ```css
  .c_firstThatWorks\(oklch\(55\%_0\.18_250\)\,_\#0057b8\) {
    color: #0057b8;
    color: oklch(55% 0.18 250);
  }
  ```

  Write the value you want first, as in StyleX. Members are typed by the property they sit in, so they autocomplete and
  `strictTokens` still applies. Config recipes import `firstThatWorks` from `@pandacss/dev`, or write the
  `firstThatWorks(a, b)` value form directly.

### Patch Changes

- 8d29caa: Reuse cross-file analysis across `parseFiles()` batches so shared imported values are read and folded once
  per batch.
- 323af68: Reuse parsed source paths when registering bundler watch files, avoiding a second full project scan during
  startup. Keep tracked paths in sync when explicitly parsed files are deleted.
- 55cab2b: Reduce allocations during CSS call and JSX extraction by reusing owned style keys and values.
- bb47c38: Speed up JSX extraction for JavaScript and TypeScript files by skipping template scans reserved for Vue,
  Svelte, and Astro files.
- Updated dependencies [597d2cb]
- Updated dependencies [597d2cb]
- Updated dependencies [5b9a056]
- Updated dependencies [1ca20ab]
- Updated dependencies [323af68]
  - @pandacss/compiler-shared@2.0.0-beta.17
  - @pandacss/types@2.0.0-beta.17

## 2.0.0-beta.16

### Major Changes

- ef14fc5: Remove the `syntax` config option and the `template-literal` authoring mode. Drop `syntax` from your config
  and the `--syntax` flag from `panda init`, and write styles with the object syntax: `css({ color: 'red' })` instead of
  `` css`color: red` ``.

### Minor Changes

- dea1ef5: Add a `keyframes()` factory to `styled-system/css` for inline, component-local animations.

  `keyframes({ from: {...}, to: {...} })` returns a `kf_…` animation name and emits its `@keyframes` block, tree-shaken
  to what a build actually references through `animationName` or the `animation` shorthand. Object form only — a bare
  `animationName: 'spin'` already resolves a `theme.keyframes` entry, so there is no named form. Shared, design-system
  animations still belong in `theme.keyframes`.

- c58d45d: Add a `positionTry()` factory to `styled-system/css` and a `theme.positionTry` key for named CSS
  anchor-positioning fallbacks, and remove `globalPositionTry`.

  `positionTry('bottom')` or `positionTry({ top: 'anchor(bottom)' })` returns the dashed-ident for
  `positionTryFallbacks` and emits the `@position-try` block, tree-shaken to what a build uses. Move `globalPositionTry`
  entries to `theme.positionTry` and reference them through the factory. A block that must emit unconditionally with a
  hand-authored name belongs in a plain `.css` file.

### Patch Changes

- f583fb9: Merge the `css` prop over the style props beside it, so one declaration wins instead of two classes whose
  winner depended on stylesheet order. Shorthands normalize first, so `padding` and `p` collide the way they do at
  runtime.

  ```tsx
  // before: className="color_blue color_red", renders red
  // after:  className="color_blue", renders blue
  <Box color="red" css={{ color: 'blue' }} />
  ```

  Generated CSS can shrink: a rule whose only source was the losing side of a collision is no longer emitted.

- 6b04d94: Ignore watcher add and change events for unknown paths outside the configured source globs. Explicitly
  registered and design-system sources remain refreshable.
- dfb17b2: Fix `Driver.parseFiles()` retaining atoms from source files removed since the previous scan. Full-project
  rescans now reconcile scan- and watcher-owned files, including recovery from dropped watcher events.
- 84720fc: Re-extract files with unresolved cross-file imports when the missing module is created during watch mode.
- c3702af: Treat condition props like `_hover`, CSS variables, and `&`/`@` selectors as style props on JSX components,
  so they become classes instead of DOM attributes.
- ca9bb58: `parseFiles` now returns a report for every requested path. A file that cannot be read keeps its last parsed
  styles and reports a `source_not_found` or `source_read_failed` warning instead of being silently skipped.
- f583fb9: Keep the component when transforming JSX elements listed in a recipe's `jsx` option. That list tracks
  elements so their variants reach the stylesheet — the component is yours, and replacing `<Button size="sm" />` with a
  `div` dropped whatever it rendered. The element and its variant props now stay put; only style props fold into
  `className`.
- b2294ca: Resolve conditional variants in recipe calls and JSX at build time. `button({ size: cond ? 'sm' : 'lg' })`
  now emits a class ternary instead of applying both sizes, and several conditional variants resolve into a decision
  tree that gets defaults and compound variants right. Usages that still can't resolve to one class list are left for
  the runtime.
- af261f5: Fix watch CSS staying stale when a file you import a value from changes. Importers are re-extracted,
  including through re-exports, and only when the imported file's content actually changed.
- 9da80e1: Refresh cached cross-file exports when the resolved module itself changes, is deleted, or is recreated.
  Long-lived compiler sessions no longer reuse stale direct exports when re-extracting an importer.
- bcbcb22: Update the internal transform cache to `lru` 0.18.4, which fixes upstream Rust soundness issues.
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

### Patch Changes

- 8b43347: Semantic colors that set only conditional values (`_light`/`_dark`, no `base`) now join their `colorPalette`.
  Before, `bg: 'colorPalette.solid'` fell through to the raw string when `blue.solid` had no `base` value, so adding a
  `base` was the only workaround.
- 7c8a215: Extract style props from `styled` `defaultProps` on inline factories, including Solid function accessors.
  Recipe `defaultProps` also resolve through `recipes.button` and local aliases. Analyze and inspect report those usages
  too.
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

- d2bea8a: `css()` and JSX style props can resolve simple pure helpers — local or imported arrow functions, function
  declarations, and IIFEs. `token()` comparisons inside those helpers resolve too.

  ```ts
  const pad = (n: number) => ({ padding: `${n}px` })
  css(pad(4)) // extracted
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

- Updated dependencies [05e085d]
- Updated dependencies [f8027f3]
- Updated dependencies [ebe9f5b]
- Updated dependencies [52e84e6]
- Updated dependencies [a79c917]
- Updated dependencies [2714583]
  - @pandacss/compiler-shared@2.0.0-beta.10
  - @pandacss/types@2.0.0-beta.10

## 2.0.0-beta.9

### Patch Changes

- Add `no-primitive-token` (and inspection metadata) so you can require semantic tokens when a matching category exists.
- Design-system build info loads more reliably when packages are nested, files are stale, or options do not match. You
  get clearer errors for token conflicts and mismatched config.
- Remove the unused `designSystem.resolveChain` API. Chain resolution already happens in the config loader.

## 2.0.0-beta.6

### Patch Changes

- Add `compiler.designSystem` helpers for `panda.lib.json` manifests.

  The new helpers create, validate, load, and order design-system manifests so consumers can adopt a library through the
  `designSystem` config field.

- Only extract JSX style props when `jsxFramework` is configured.

  This prevents CSS from being generated for JSX components in projects that have not enabled JSX extraction.
  Function-call extraction is unchanged.

## 2.0.0-beta.4

### Patch Changes

- Fix `globalCss` and token-reference parity with extracted styles.

  - Expand composition props and nested utility transforms in `globalCss`.
  - Resolve token references in raw at-rule conditions.
  - Preserve `token(path, fallback)` fallbacks in emitted CSS variables.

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

### Minor Changes

- Emit native token CSS in the Rust stylesheet compiler and align the default `cssVarRoot` with JS output
  (`:where(:root, :host)`).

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
