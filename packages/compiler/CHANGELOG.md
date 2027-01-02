# @pandacss/compiler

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
- e00988e: Fix slow type-checking when you wrap components with `styled`, nest `styled` calls, or annotate a component
  as `StyledComponent` in Preact.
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
- 95b53ef: Fix Solid 2 `styled` and pattern components re-creating their children, and losing typed text, when a spread
  prop changes.
- edc5643: Add `textDecorationInset` to the generated types, and update the bundled CSS types to `csstype` 3.2.4.

  ```ts
  css({ textDecoration: 'underline', textDecorationInset: '2px' })
  ```

  With `strictTokens` or `strictPropertyValues`, `columnRuleStyle` now only accepts valid line styles, like
  `borderTopStyle`.

- 2cdffa1: Stop showing `panda_call_unextractable` warnings for code you didn't write. With `transform: true` and a
  `designSystem`, Panda no longer checks the design system's generated files, such as `cva.js` and `sva.js`. You still
  get warnings for your own code and the design system's components.
- Updated dependencies [5a53028]
- Updated dependencies [edc5643]
- Updated dependencies [2cdffa1]
  - @pandacss/types@2.9.0
  - @pandacss/config@2.9.0
  - @pandacss/compiler-shared@2.9.0

## 2.8.0

### Patch Changes

- 23de7bf: The condition order warning no longer fires for conditions on different pseudo-elements, like `_before` and
  `_after`, and its help no longer suggests a selector that matches nothing.
- 3738876: Add the opt-in `sort-properties` rule: it sorts style properties by group (layout, box, typography, visuals,
  then conditions) and autofixes without changing the generated CSS.
- f3cafc1: Fix `no-dynamic-styling` for `css` and `*Css` props passed through a component:

  - A component's own `css` / `*Css` prop passed to `css()` or a `css` prop is no longer reported.
  - Runtime values in a `css` / `*Css` prop are now reported on any component, not only configured ones.

- 1f77705: Fix Solid JSX render issues:

  - Children and JSX props are no longer created twice or re-created when another prop changes.
  - Pattern props, `html*` props and props added later through a spread now update after the first render.
  - Slot recipe parts mount about 2x faster and update about 10x faster.

- @pandacss/compiler-shared@2.8.0
  - @pandacss/config@2.8.0
  - @pandacss/types@2.8.0

## 2.7.0

### Minor Changes

- 9c2f69d: Add `jsxFramework: 'solid-v2'` to generate JSX for Solid 2. It imports from `solid-js` and `@solidjs/web`,
  and uses Solid 2's `merge`, `omit` and context providers. Keep `jsxFramework: 'solid'` for Solid 1.

### Patch Changes

- 06c1549: Fix apps that use a design system missing their own types (like keyframes) and failing with TS7016 on
  `recipes/runtime`. Run `panda codegen --clean` once to remove the old file.
- 76e9615: Fix style helpers that return an `undefined` value generating no CSS.
- 67c2266: Fix type errors in the generated JSX files with `outExtension: 'ts'` for React, Preact, Vue and Solid.
- ed0d9e8: `get_recipes` now returns each recipe's `description` and `defaultVariants`, and filtering by `name` returns
  only that recipe.
- b54d2a9: Fixed Solid components made with `styled()` and a recipe staying in memory after they unmount.
- a04b413: Fix `no-dynamic-styling` reporting `pattern.raw()` calls used as a whole style.
- a04b413: Fix `no-dynamic-styling` reporting values whose property `staticCss` covers with `['*']`.
- dec86e2: Fix Solid style props added after the first render being ignored, and `withRootProvider` crashing on a tag
  name.
- ea01d96: Fix edits and new files in an `include` path through a `node_modules` symlink not being picked up in watch
  mode.
- e9b1280: Source transforms now render a pattern component as its `jsxElement`. `<LinkOverlay href="/x">` becomes an
  `a` instead of a `div`, and your own patterns keep the element you set.
- f3a1819: Fix the `css` prop not overriding a styled component's base style through a `{...props}` wrapper with
  `transform: true`.
- Updated dependencies [f7ecf2e]
- Updated dependencies [af5cf02]
- Updated dependencies [9c2f69d]
  - @pandacss/config@2.7.0
  - @pandacss/compiler-shared@2.7.0
  - @pandacss/types@2.7.0

## 2.6.0

### Minor Changes

- ead8c89: Added `useClassNames` to `createSlotRecipeContext`. It returns each slot's class name, for parts that render
  their own markup.

  Also fixed Solid `withContext` parts not updating when the root's variant props change.

### Patch Changes

- cb2abf1: Fixed `consistent-property-style` rewriting a pattern's own property when it shares a name with a utility
  shorthand, like `scrollFade({ y: 32 })` to `translateY`.
- d863086: Warn about unknown conditions, like `_hover` without a preset that defines it, in recipes, slot recipes,
  `globalCss`, `textStyles`, `layerStyles`, and `animationStyles`. Their styles were dropped or emitted as a selector
  that never matches, with no warning.
- b6f8cd3: Fix watch rebuild failures caused by unrelated binary files such as `.DS_Store` in source directories.
- 02eff44: Fixed `panda cssgen --splitting` emitting an invalid `styles.css` that browsers partly ignore and Turbopack
  fails to parse. The recipe layer order now lives in `styles/layers.css`.
- f9c0ecf: Fixed missing token and property completions inside `variants` in `styled(Component, { variants })`.
- 104ab25: Fixed false `panda_call_unextractable` warnings on the generated `cva.js` and `sva.js` with
  `transform: true`. The source transform now skips files in your `outdir`.
- Updated dependencies [ac843d6]
- Updated dependencies [8825a2c]
- Updated dependencies [4f9a899]
  - @pandacss/config@2.6.0
  - @pandacss/compiler-shared@2.6.0
  - @pandacss/types@2.6.0

## 2.5.0

### Minor Changes

- 88793a5: Add the `no-dynamic-styling` lint rule, on in `recommended`. It flags style values Panda can't read at build
  time, like `css({ color })` with `color` from state, so you see the missing CSS in your editor.

### Patch Changes

- f1af4f6: Fix slow first builds with the PostCSS plugin in projects with many `include` entries (74s to 8s on 10k
  sources).
- 90f9425: Clarify the `design_system_option_mismatch` warning: components from a design system render unstyled when
  your app sets a different `prefix`, `hash`, or `separator`. Leave them unset to inherit the design system's.
- 83a2db2: Fix the order of rules whose selectors contain `:has()` or a list of states, so the right one wins.

  - `&:has(> input:checked)` no longer overrides `&:has(> input[aria-invalid=true])` because of the `:checked` inside
    it.
  - `&:is(:hover, :focus-visible)` no longer overrides `_active`; a selector list ranks as its strongest state.
  - The lint plugin warns when two conditions on one property can't keep the order you wrote them in.

- f1af4f6: Fix design-system tree-shaking keeping old imports when `parseFiles()` picks up an edited file.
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
  - @pandacss/config@2.5.0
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
- 1fb2ee8: Fix watch mode ignoring edits to a newly swapped-in preset.
- 36b18da: Fix recipe variants emitting in alphabetical order. They follow your config again, so a later variant
  overrides an earlier one:

  ```ts
  variants: {
    visual: { solid: { padding: '1px' } },
    size: { sm: { padding: '4px' } }, // `size` wins, as declared
  }
  ```

  Slots, compound variants, `variantKeys`, and `variantMap` keep config order too.

- 8c179ea: Fix `TS2590: Expression produces a union type that is too complex to represent` when `forwardProps` names a
  style prop on a component with many props, like `styled('input', {}, { forwardProps: ['color'] })`.
- f01a419: Stop extracting data props from components Panda doesn't own. A prop like `columns` on a table component no
  longer emits CSS or a `nested_property` warning when its value isn't a style:

  ```tsx
  <DataTable columns={[{ header: 'Name', accessorKey: 'name' }]} />
  ```

- dd1e618: `normalizeHTMLProps` from `styled-system/helpers` returns `Record<string, any>` again, as it did up to 2.1.1.
  Since 2.1.2 it returned `Record<string, unknown>`, so reading a prop off the result failed to type-check.
- bc2b4cb: If you build a component library on Panda's `jsx` helpers, your `.d.ts` builds work again. Since 2.1.2,
  exporting a `withProvider` or `withContext` component could fail with TS2742 or TS4023, or copy the whole props type
  into your declarations. Types like `SlotRecipeProviderComponent` and `WithProviderOptions` are exported from
  `styled-system/jsx` again, as they were in 2.1.1.
- 0b93f20: Fix file paths on Windows starting with `\\?\`, so they match the paths Node and your bundler use.
- d1ee159: Fix tokens whose name starts with their own category, like `colors.grey50` under `colors`:

  - Generated types now list `colors.grey50` instead of `grey50`, so the token type-checks under `strictTokens` and the
    raw name no longer does.
  - `staticCss` wildcards on pattern props no longer cut nested token names short, like `red.500` becoming `500`.

- 93269f5: Report missing tokens in style strings during linting and `panda cssgen`, including references with
  fallbacks. Check pattern style props with rules such as `prefer-token`.
- 5616e53: Fix `cva()` and `sva()` calls staying in the bundle when a variant or slot has an empty style, like
  `false: {}`.
- Updated dependencies [aa90e4a]
- Updated dependencies [675fa00]
- Updated dependencies [f01a419]
- Updated dependencies [93269f5]
  - @pandacss/compiler-shared@2.3.0
  - @pandacss/types@2.3.0
  - @pandacss/config@2.3.0

## 2.2.0

### Minor Changes

- da7c333: Add `PropsProvider` and `usePropsContext` to `createSlotRecipeContext`. A group component can now set variant
  props once for every compound component inside it. `PropsProvider` is typed to take a `value` in every framework.

  ```tsx
  const { PropsProvider } = createSlotRecipeContext(card)

  function CardGroup(props) {
    const [variantProps, restProps] = card.splitVariantProps(props)
    return (
      <PropsProvider value={variantProps}>
        <div {...restProps} />
      </PropsProvider>
    )
  }
  ```

  ```tsx
  <CardGroup size="lg">
    <Card.Root>...</Card.Root>
    <Card.Root>...</Card.Root>
  </CardGroup>
  ```

### Patch Changes

- 0a95d5d: Convert v1 array conditions (`hover: ['@media (hover: hover)', '&:hover']`) to the `@slot` object form with a
  warning, instead of failing to load the config.
- e71a5ed: Fix tokens in custom categories (like `theme.tokens.iconSizes`) being dropped. They now emit CSS variables
  and work with `{iconSizes.sm}`, `token()` and custom utilities, as in v1.
- 4bc239a: Fix a prop passed as `undefined` overriding its value from `defaultProps` or `PropsProvider`.
- e899f53: Fix `Unexpected JSX expression` warnings for JSX inside `.js`, `.mjs` and `.cjs` files. Styles in those files
  are now extracted.
- 9d5077d: Fix `prefer-token` reporting negative spacing tokens (`marginTop: '-2'`) and color opacity modifiers
  (`red.500/40`) as hardcoded values. `resolveUtilityValue()` now returns the `tokens` a value references.
- d5fb171: Remove `pure_helper_unevaluated` warnings, which could fail builds even when the selected styles were fully
  extracted. Fix duplicate `deprecated_token_used` warnings for the same token call.
- 1744ddd: Fix `staticCss` ignoring a custom utility's `transform`. Values generated through `staticCss.css` or
  `staticCss.patterns` now emit the transformed styles instead of `example: b`.
- Updated dependencies [e9d19e3]
  - @pandacss/config@2.2.0
  - @pandacss/compiler-shared@2.2.0
  - @pandacss/types@2.2.0

## 2.1.2

### Patch Changes

- 7f36e78: Fixed styles going missing in Astro, Svelte and Vue files when the markup uses syntax Panda didn't read
  correctly, such as a regex or comment inside an expression. `css()` calls in Astro client `<script>` blocks now get
  their CSS too.
- d941e4a: Fixed a boolean utility's `false` value, like `md: { srOnly: false }`, missing from the stylesheet.
- b8e2b5b: Fixed recipe rules being emitted twice when both your app and a `designSystem` package use the same recipe.
- db5d9b7: Fixed issue where `panda codegen` failed with `design_system_export_missing` for `./jsx` when using a
  `designSystem` without `jsxFramework`.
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

- e3fd924: File discovery no longer walks into directories that no `include` pattern can match, and enters each real
  directory once however many symlinks lead to it. In pnpm workspaces, `../*/src/*.ts` and `../**/src/*.ts` includes no
  longer hang following linked packages, and each file is scanned once instead of once per link path.
- b806435: Generated pattern and style helpers no longer recreate their regular expressions on every call.
- 645d370: Fixed generated code failing to type-check with `outExtension: 'ts'`. `styled-system` now passes a strict
  type check for React, Preact, Solid, and Vue, and the JSX declarations use far fewer `any` types.
- ddc34f9: `panda lib` now exports `./types`, so packages built on a design system can annotate their recipes and emit
  `.d.ts` files.
- 4842f3c: Add style extraction for `.mdx` files in `include`. Panda now extracts JSX style props and `css()` calls from
  MDX while skipping code examples in Markdown.
- 145f6d2: Fixed an issue where a color with an opacity modifier and `!important` or `!`, like
  `brand.500/60 !important`, warned about an invalid opacity modifier.
- 85fb637: Fixed trace files written with the `PANDA_TRACE` environment variable being cut short. The trace now finishes
  when the process exits, including in the Vite and PostCSS plugins.
- 164508e: Style helpers can now destructure their parameters, declare local `const` / `let` values, spread objects, and
  call other helpers, and Panda still extracts their styles. A helper Panda can't evaluate now warns with
  `pure_helper_unevaluated` instead of silently skipping its styles.

  Default values of parameters and destructured props, like `function Button({ size = 'md' })`, generate CSS again.

- 43cfcc1: Fixed issue where `css.raw()`, `cva().raw()`, `sva().raw()`, and `splitCssProps()` returned null-prototype
  objects, which broke `toStrictEqual`, `hasOwnProperty`, and string coercion.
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

- f33fb6c: Fixed issue where a nested `DEFAULT` in `textStyles`, `layerStyles`, or `animationStyles` wasn't reachable
  through its parent key, so `textStyle: 'body'` emitted no CSS and the type listed `"body.DEFAULT"` instead of
  `"body"`.
- Updated dependencies [69ccc9f]
- Updated dependencies [db5d9b7]
- Updated dependencies [30465d3]
  - @pandacss/config@2.1.2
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
  - @pandacss/config@2.1.1
  - @pandacss/types@2.1.1

## 2.1.0

### Minor Changes

- cd08564: Add `get_usage_report` to the MCP server for auditing tokens, recipes, utilities, patterns, and keyframes.
  Add `analyzeSources` to share source analysis between the CLI and MCP server.

### Patch Changes

- 5da09d9: Fix missing styles when a ternary tests a runtime value initialized with `??`, `||`, or `&&`. Keep both
  reachable style branches instead of treating the fallback as a constant.
- ee5c50b: Fix `prefer-token` false positives for token-valued ternaries and utilities such as `flex`. Report unknown
  condition warnings through `extraction-diagnostics` in ESLint and Oxlint.
- ba062cd: Fix generated types rejecting `undefined` under `exactOptionalPropertyTypes`: recipe variant props and style
  props like `css({ color: isActive ? 'red' : undefined })` now type-check, and Preact styled components work as JSX
  elements with that option on.
- ea34d1e: Fix recipe components like `<Card.Root>` getting no CSS when rendered in the same file that defines `Card`,
  such as one built with `createSlotRecipeContext`.
- 76c5e6a: Fix token references in values, as in 1.x:

  - `css({ '--offset': '{spacing.-2}' })` now emits `calc(var(--spacing-2) * -1)` instead of an empty rule.
  - References like `{colors.red}` resolve even when the config has no utilities (no preset).

- bd891e8: Fix nested conditions applying in the wrong order. Hovering a button now recolors its icon again:

  ```ts
  css({ _hover: { _icon: { color: 'red' } } })
  // before: .x :where(svg):hover  (only when the icon itself is hovered)
  // after:  .x:hover :where(svg)
  ```

- 1469790: Warn when styles are nested under a key that isn't a condition or selector, like
  `css({ has: { svg: { color: 'red' } } })`. These styles never applied; the new `nested_property` warning suggests a
  fix, such as `'&:has(svg)'`.
- 702ee2a: Fix `polyfill: true` producing broken CSS for class names with escaped characters such as `:`, `,`, `"`, or
  `#`:

  ```ts
  css({ animation: 'fadeIn 1s, slideUp 1s' })
  // before: .animation_fadeIn_1s\:not(#\#),_slideUp_1s:not(#\#)
  // after:  .animation_fadeIn_1s\,_slideUp_1s:not(#\#)
  ```

- 4a781a0: Fix `polyfill: true` letting unlayered `!important` CSS override Panda's `!important` utilities. Every
  layered `!important` rule now outranks unlayered ones, as native cascade layers do.
- e5a80ea: Fix recipe properties being overridden by a `textStyle`, `layerStyle`, or `animationStyle` in the same
  recipe. The property you set directly now always wins:

  ```ts
  // textStyles.body sets fontWeight: 'normal'
  base: { textStyle: 'body', fontWeight: 'medium' } // now medium, was normal
  ```

- 916c77c: Fix two recipe type regressions: slot recipe calls like `card().root` are typed as `string` again, and
  `variantMap` arrays no longer include `undefined`.
- a37c416: Fix Solid components built with `createRecipeContext` / `createSlotRecipeContext` losing their prop types,
  and remove type errors from the generated `jsx` types for Solid, Preact and Vue. `ComponentPropsOf` is now
  `ComponentProps` in every framework.
- b44b8e2: Fix `styled()` emitting component defaults such as `srcDoc` as CSS, which could break Storybook and other CSS
  builds.

  Restore extraction for `styled.tag()` options, conditional recipe defaults, and custom CSS keys in JSX spreads.

- f4e1418: Fix `styled()` and recipe context components not being assignable to `ComponentType<Props>` when `Props` is
  an interface, as in 1.x. `data-*` attributes still work in JSX and `defaultProps`.

  ```tsx
  interface IconProps {
    size?: number
  }
  const RedIcon: ComponentType<IconProps> = styled(Icon, { base: { color: 'red.500' } })
  ```

- b198b21: Fix `createSlotRecipeContext` dropping `sva()` slot classes in React, Preact, and Vue. Parts of an
  `sva({ className: 'card' })` recipe get `card__root`, `card__title`, … again, as in Solid and 1.x.
- 0acc0dc: Fix styles in a Vue template being ignored when they came after a nested `<template>`, such as a `v-if` group
  or a slot.
- Updated dependencies [cd08564]
- Updated dependencies [1469790]
  - @pandacss/compiler-shared@2.1.0
  - @pandacss/config@2.1.0
  - @pandacss/types@2.1.0

## 2.0.1

### Patch Changes

- 0ad1e26: Fix ternary values in pattern props, like `<Box bg={on ? 'green.500' : 'red.500'} />` or
  `hstack({ gap: on ? '1' : '3' })`. Each branch now gets its own CSS instead of a broken `bg_conditional` rule and a
  breakpoint-only second branch.
- f9459ce: Fix `pandacss({ transform: true })` to compile static style calls in `.svelte`, `.vue`, and `.astro` files
  during Vite builds.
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

- 882730a: Follow `export * from` barrel files:

  - Tokens, style values, and recipes imported through a barrel are extracted and folded like direct imports.
  - Large `export { … } from` barrels process much faster.

  ```ts
  // components/index.ts
  export * from './button'
  export * from './tokens'

  // app.tsx
  import { button, brand } from './components'

  button({ size: 'lg' }) // folds to its class string
  css({ color: brand }) // extracts the `brand` color
  ```

- 883ecd6: Ship less recipe code with `transform: true`:

  - Static `cva` and `sva` calls, including imported ones, compile into small per-recipe functions. Fully compiled
    recipes drop out of the bundle.
  - Compiled recipes keep their API and work with `styled` and `createSlotRecipeContext`. With hashed class names they
    stay on the runtime.
  - Fix transformed classes not matching the runtime for nested conditions (`md: { _hover: … }`), projects without a
    preset, compound variants, and `splitVariantProps` order.

- 882730a: Shrink generated styled-system output:

  - Bundlers can drop the condition list and `normalizeHTMLProps` when nothing uses them, about 2.7 KB with the full
    preset.

- Updated dependencies [9e45720]
- Updated dependencies [883ecd6]
  - @pandacss/types@2.0.0-beta.20
  - @pandacss/compiler-shared@2.0.0-beta.20
  - @pandacss/config@2.0.0-beta.20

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
- 5078304: `optimize.treeshakeDesignSystem` now keeps the parent styles a stacked design system uses, instead of
  dropping them. Rebuild the middle design system with `panda lib` to pick this up.
- Updated dependencies [384cfff]
- Updated dependencies [5078304]
  - @pandacss/compiler-shared@2.0.0-beta.19
  - @pandacss/config@2.0.0-beta.19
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
- Updated dependencies [c5c4e2b]
- Updated dependencies [048c70c]
- Updated dependencies [4db4f75]
- Updated dependencies [8bbb6bb]
- Updated dependencies [c014979]
- Updated dependencies [c09573a]
  - @pandacss/compiler-shared@2.0.0-beta.18
  - @pandacss/config@2.0.0-beta.18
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

- 774529f: Generate design-system specs again as JSON. `panda codegen` writes `styled-system/specs/tokens.json` (raw
  tokens grouped by category, `{ data: [{ type, values: [{ name, value }] }] }`) and
  `styled-system/specs/semantic-tokens.json` (semantic tokens with their per-condition values). Import them to build
  your own token viewer, feed docs, or hand your design system to an LLM.

### Patch Changes

- 8d29caa: Reuse cross-file analysis across `parseFiles()` batches so shared imported values are read and folded once
  per batch.
- 323af68: Reuse parsed source paths when registering bundler watch files, avoiding a second full project scan during
  startup. Keep tracked paths in sync when explicitly parsed files are deleted.
- 55cab2b: Reduce allocations during CSS call and JSX extraction by reusing owned style keys and values.
- bb47c38: Speed up JSX extraction for JavaScript and TypeScript files by skipping template scans reserved for Vue,
  Svelte, and Astro files.
- e82613b: Source transforms now fold a `styled()` chain to the element it was built with when `jsxFactory` is renamed.
  A `panda('button', { base })` component used as `<Button>` becomes a `<button>`, not a `<div>`.
- Updated dependencies [597d2cb]
- Updated dependencies [597d2cb]
- Updated dependencies [5b9a056]
- Updated dependencies [1ca20ab]
- Updated dependencies [323af68]
  - @pandacss/compiler-shared@2.0.0-beta.17
  - @pandacss/types@2.0.0-beta.17
  - @pandacss/config@2.0.0-beta.17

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

- 064e58f: Source transforms now handle slot recipes.

  - `tabs({ size: 'sm' })` on a config slot recipe becomes an object of class strings, one per slot.
  - Inline `sva()` compiles even when variants style each slot differently.
  - Defaults, compound variants and finite conditionals fold; dynamic and responsive values stay on the runtime.
  - Fix transformed recipe classes ignoring `prefix` and `hash`.
  - Fix boolean compound variants in inline `cva()` / `sva()` never matching.
  - Add `transform_source` spans to `--profile` output.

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
- d94d26c: Keep `!` inside string values. `css({ content: '"hello!"' })` emitted `content: "hello" !important`; only a
  trailing `!` or `!important` marks a declaration important now.
- c3702af: Treat condition props like `_hover`, CSS variables, and `&`/`@` selectors as style props on JSX components,
  so they become classes instead of DOM attributes.
- a46ecb4: Stop reporting a literal color inside a token reference as a missing token. `{#000/64}` and `{rgb(0 0 0)/64}`
  already resolve to a `color-mix()`; only real token paths are validated now.
- ca9bb58: `parseFiles` now returns a report for every requested path. A file that cannot be read keeps its last parsed
  styles and reports a `source_not_found` or `source_read_failed` warning instead of being silently skipped.
- 446210a: Mark transformed `cva()`, `sva()`, and `styled()` recipe factories as pure so bundlers can remove unused
  definitions and their runtime helpers.
- 9bdafba: Fix a config load error when a `utility.values` callback returns nothing. Listing `@pandacss/preset-base` on
  its own failed with `Utility values callback ... returned invalid values`, because `translateZ` reads the spacing
  scale and preset-base ships no tokens. The utility now simply has no preset values, and arbitrary values still work.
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
- ef68d33: Fix theme CSS so nesting and dark mode work. Theme variables now declare on the `[data-panda-theme]` element
  and inherit, instead of being re-set on every descendant.

  - A `gothic` panel inside a `matcha` page now renders gothic, whichever theme comes first in the CSS.
  - `<html class="dark" data-panda-theme="gothic">` now reaches every element, and `dark` toggled inside a theme works.
  - On-demand theme files from `styled-system/themes` scope their dark rules to the theme.
  - A nested `base` value inside a condition, such as `_dark: { base, md }`, is no longer dropped.
  - Warn when a theme name contains anything but letters, digits, `-` or `_`, since it becomes a `data-panda-theme`
    value, a `_theme*` condition and the `ThemeName` type.

- bcbcb22: Update the internal transform cache to `lru` 0.18.4, which fixes upstream Rust soundness issues.
- Updated dependencies [a5bab14]
- Updated dependencies [dfb17b2]
- Updated dependencies [dea1ef5]
- Updated dependencies [c58d45d]
- Updated dependencies [af261f5]
- Updated dependencies [ef14fc5]
  - @pandacss/config@2.0.0-beta.16
  - @pandacss/compiler-shared@2.0.0-beta.16
  - @pandacss/types@2.0.0-beta.16

## 2.0.0-beta.15

### Minor Changes

- 02bd0ad: Add `optimize.propertyFallback`, which also seeds each emitted `@property` registration as a plain
  declaration so engines that ignore `@property` (Safari below 16.4, Firefox below 128) still get the defaults.

  ```ts
  export default defineConfig({
    optimize: { propertyFallback: true },
  })
  ```

  Off by default. Seeds come from the registrations that survived pruning, so you only pay for the variables you use.

- e18eeb3: Add `theme.viewTransitions` so a preset can name shared view-transition bags. Call `viewTransition('slide')`
  and Panda inlines `"vt_slide"`. Unused names stay out of the CSS.

### Patch Changes

- 8b43347: Semantic colors that set only conditional values (`_light`/`_dark`, no `base`) now join their `colorPalette`.
  Before, `bg: 'colorPalette.solid'` fell through to the raw string when `blue.solid` had no `base` value, so adding a
  `base` was the only workaround.
- 02bd0ad: Drop `globalVars` `@property` registrations the stylesheet never reads or writes, so a preset can register a
  whole utility family without charging projects that don't use it. Plain string `globalVars` still always emit.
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

- 7c8a215: Extract style props from `styled` `defaultProps` on inline factories, including Solid function accessors.
  Recipe `defaultProps` also resolve through `recipes.button` and local aliases. Analyze and inspect report those usages
  too.
- 8885864: Fix config recipes throwing at import time with `syntax: 'template-literal'`. The recipe runtime imported
  `breakpointKeys` from the conditions file, which the template-literal build didn't export, so any `defineRecipe`
  failed to load.
- Updated dependencies [8b43347]
- Updated dependencies [ec65db3]
- Updated dependencies [02bd0ad]
- Updated dependencies [e18eeb3]
- Updated dependencies [2d5d152]
  - @pandacss/compiler-shared@2.0.0-beta.15
  - @pandacss/types@2.0.0-beta.15
  - @pandacss/config@2.0.0-beta.15

## 2.0.0-beta.14

### Patch Changes

- 10014b4: Fix a `designSystem` consumer emitting the wrong CSS property for a library utility with a JS `transform`. A
  `boxSize` prop emitted `box-size` instead of `width`/`height`, because styles replayed from the library's build info
  skipped the transform.
- a4f3944: Warn when a `designSystem` consumer replays a library atom whose utility isn't registered in its own config,
  usually because the library's preset wasn't merged. The style used to emit silently as the kebab-cased utility name
  (`boxSize` became `box-size`). Now `panda cssgen`/`codegen` reports it, naming the design system and the utility, so
  you can add the missing preset.
- 9bcdcb0: Fix `outExtension: "mjs"` emitting `.d.mts` files that TypeScript's bundler resolver cannot find.

  Clean codegen now writes `.d.ts` next to `.mjs`, so `import { css } from 'styled-system/css'` typechecks. Set
  `forceImportExtension: true` if you still want `.d.mts`.

- ef7ffc7: Fix the `{colors.x/alpha}` opacity modifier being ignored outside the `colors` category. In `shadows`,
  `borders` and `gradients` it passed through as raw `colors.x/alpha` text, which browsers drop. It now expands to
  `color-mix(...)` everywhere.

  Fix the composite object form of a `semanticTokens` value emitting nothing. It was parsed as a conditions map named
  after its own keys. Applies to composite `shadow`, `border` and `asset` values.

  ```ts
  semanticTokens: {
    shadows: {
      card: { value: { offsetX: '0', offsetY: '2px', blur: '4px', spread: '0', color: '{colors.ink}' } },
    },
  }
  ```

  Fix composite `gradients` emitting bare numbers where CSS needs a unit. A stop `position` now serializes as a
  percentage (`100%`, was `100px`) and a numeric `placement` as an angle (`45deg`, was `45`, which browsers rejected
  outright). Gradients using either form will render differently.

- 6bcc885: Speed up `staticCss` builds that use breakpoint or container conditions. Condition queries are resolved once
  per theme instead of rebuilt for every rule, so a config on `preset-panda`'s container scale drops from ~14s to ~0.3s
  (roughly 50x faster, a 98% cut) with identical CSS output. The saving grows with the scale: a 64-size container scale
  goes from 52.6s to 38ms.
  - @pandacss/compiler-shared@2.0.0-beta.14
  - @pandacss/config@2.0.0-beta.14
  - @pandacss/types@2.0.0-beta.14

## 2.0.0-beta.13

### Patch Changes

- b621edb: Fix `animationName` rejecting every keyframe name under `strictTokens`. Generated types now inline the
  keyframe names (`KeyframesValue = "spin" | "fadeIn" | …`) instead of pointing at a `keyframes` token category that
  never existed, so `css({ animationName: 'spin' })` type-checks without the `[spin]` escape hatch.
  - @pandacss/compiler-shared@2.0.0-beta.13
  - @pandacss/config@2.0.0-beta.13
  - @pandacss/types@2.0.0-beta.13

## 2.0.0-beta.12

### Minor Changes

- 8ccb118: Fix `objectPosition`, `backgroundPosition` and the other position properties rejecting valid values like
  `center` under `strictTokens`. `system.d.ts` declared `PositionValue`, `ContainerValue` and `ZIndexValue` twice, so
  TypeScript bound the wrong one and reported `Duplicate identifier` under `skipLibCheck: false`.

  Panda's built-in CSS value types are renamed with a `Css` prefix, so the `{Property}Value` aliases generated from your
  utilities can no longer shadow them:

  ```ts
  // before
  import type { PositionValue, LengthValue, Globals } from './styled-system/types'

  // after
  import type { CssPosition, CssLength, CssGlobals } from './styled-system/types'
  ```

### Patch Changes

- 172c52f: Accept styles nested more than one array deep in `css()` and `css.raw()`. The runtime already flattened them;
  the type stopped at a single level, so a wrapper chain three or more levels deep failed to typecheck.
- 98aaa76: Fix arbitrary values containing a quote or backslash producing unparseable output when merged with a dynamic
  `className`. `<Box className={cls} color={'[var(--x, "red")]'} />` emitted a broken string literal instead of escaping
  the class name.
- ceb8d8d: Emit a class shared by every branch once instead of repeating it in each one.

  ```ts
  // before
  export const cls = (wide ? 'd_flex p_8' : 'd_flex p_4') + ' ' + (tall ? 'd_flex m_2' : 'd_flex m_1')
  // after
  export const cls = 'd_flex' + ' ' + (wide ? 'p_8' : 'p_4') + ' ' + (tall ? 'm_2' : 'm_1')
  ```

- 28ee00a: Precompute the static styles of a `styled.*` element that also spreads unknown props. The factory and the
  spread stay so runtime style props still work; everything Panda can see at build time collapses into one `className`.
- 604b103: Fix conditional spreads dropping static styles they don't override.
  `css({ padding: '2', margin: '3', ...(b ? { padding: '1' } : { margin: '4' }) })` lost `margin: '3'` and
  `padding: '2'` from their respective branches instead of keeping them.
- 25137db: Speed up `css()` when styles arrive through a wrapper chain. Each level rebuilds its array of styles every
  render, so the memo used to re-serialize the whole tree on every call. It now keys those calls on the identity of the
  style objects inside, which don't change.

  ```tsx
  const L1 = ({ css: cssProp }) => <L0 css={[l1, cssProp]} />
  ```

  Renders roughly 4x faster for a three-level chain, 3x for six levels. Plain `css({ … })` calls are unaffected.

- c2fcd98: Fix `@pandacss/compiler/tooling` failing to load the native binding, which broke the ESLint/oxlint plugin
  with `Native project does not support pattern.transform callbacks` on any config using preset patterns. The binding is
  now resolved from the package root instead of relative to the emitted module, and a binding that genuinely fails to
  load now says so.
- fad2f12: Fix `.raw()` handing back a class string instead of a style object, which broke anything composing those
  styles.

  ```ts
  const button = cva({ base: { color: 'red' } })

  const styles = button.raw() // was "color_red", now { color: 'red' }

  css(styles, { color: 'blue' }) // merges, instead of dropping the base
  ```

  Covers `css.raw()`, `recipe.raw()`, `pattern.raw()` and inline `cva`/`sva`. When an imported recipe's variants aren't
  known at build time, Panda now warns instead of returning a string.

- 736358d: Fix `.raw()` on an imported recipe being left alone in files that import nothing else from Panda.

  ```ts
  import { button } from './recipes' // the only import

  const styles = button.raw() // was a class string, now { color: 'red' }
  ```

- 28ee00a: Fold same-file `styled()` chains to their underlying element when the class string is constant, so `<Button>`
  no longer pays for a `forwardRef` component level at runtime. Chains with variants, an options argument, or a
  non-local base keep the existing runtime behaviour.
  - @pandacss/compiler-shared@2.0.0-beta.12
  - @pandacss/config@2.0.0-beta.12
  - @pandacss/types@2.0.0-beta.12

## 2.0.0-beta.11

### Patch Changes

- c7f949a: Fix `pos` and other shorthands for value-less native properties (like `position`) missing from the generated
  types. Use them as style props, in `css()`, and on pattern components.
  - @pandacss/compiler-shared@2.0.0-beta.11
  - @pandacss/config@2.0.0-beta.11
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

- 05e085d: Fix `panda lib` / `panda buildinfo` writing `panda: "*"` when the design system has no `@pandacss/dev` peer.
  That range couldn't hydrate (`manifest requires Panda *`). Both commands now fall back to the running Panda major (for
  example `^2.0.0`). Pass `--panda` to set the range yourself.
- 05e085d: Stop `panda lib` from writing unpublishable peer ranges into `panda.lib.json`. A `catalog:` or `workspace:*`
  `@pandacss/dev` range now falls back to the running Panda's major instead of being stamped verbatim. Pass
  `--panda <range>` to set one explicitly.
- 05e085d: `panda lib` publishes machine artifacts under `./panda/*`, with manifest `files` paths relative to the lib
  outdir. Recipe/pattern runtime overlays only kick in when the design system owns that category.
- 5c060e7: Apply custom utility `transform` functions everywhere styles are authored.

  Custom-utility transforms (and their shorthands) now run inside `cva`/`sva`, `styled` recipes, `globalCss`, and
  composition styles (`textStyles`/`layerStyles`/`animationStyles`) — including conditional values — matching `css()`
  and config recipes. This fixes preset-base's `shadowColor`/`textShadowColor` and any user utility that maps a value to
  a custom property.

- Updated dependencies [05e085d]
- Updated dependencies [05e085d]
- Updated dependencies [f8027f3]
- Updated dependencies [ebe9f5b]
- Updated dependencies [05e085d]
- Updated dependencies [52e84e6]
- Updated dependencies [05e085d]
- Updated dependencies [a79c917]
- Updated dependencies [2714583]
  - @pandacss/compiler-shared@2.0.0-beta.10
  - @pandacss/config@2.0.0-beta.10
  - @pandacss/types@2.0.0-beta.10

## 2.0.0-beta.9

### Minor Changes

- Add `--profile` to any command. It writes `trace.json` and `timings.json` to `.panda/` (or into
  `panda debug --outdir`). Open the trace in `chrome://tracing` or `ui.perfetto.dev`. Replaces v1's `--cpu-prof`.
- Bring back `cssgen:done` as an observe-only hook for final CSS from CLI, Vite, and PostCSS. Use `optimize` or PostCSS
  if you need to mutate CSS.

### Patch Changes

- Add `no-primitive-token` (and inspection metadata) so you can require semantic tokens when a matching category exists.
- Design-system build info loads more reliably when packages are nested, files are stale, or options do not match. You
  get clearer errors for token conflicts and mismatched config.
- Generated `css()` caches repeated inline styles instead of re-serializing every call (~3x faster on dense SSR pages).
- Stop adding `className` to pattern property types. Pattern `*Properties` interfaces only list configured props; JSX
  components keep React's `className`, and pattern functions no longer emit a `class-name_*` utility class.

- Fix runtime class names for multiline string values. Runtime `css()` collapses multiline whitespace the same way
  cssgen does, so selectors match.

- `panda lib` keeps array-form package.json `exports` and warns when it overwrites a subpath you already set.
- `panda lib` omits inferred `files` that package.json `"files"` would not publish, and warns with a `--files` tip for
  dist-only packages.
- Speed up `css()`, style props, and recipe resolution in generated runtimes. Repeated calls with the same flat style
  objects hit the cache about 30–40% faster in SSR benchmarks.

- Memoize multi-arg `css()` calls and shared recipe/pattern resolution in generated runtimes so repeated calls skip
  redundant merge work.

- Speed up generated pattern helpers by memoizing class names for repeated style props.
- Remove the unused `designSystem.resolveChain` API. Chain resolution already happens in the config loader.
- Under `strictTokens`, empty token categories still accept native CSS keywords. `cursor: 'pointer'` works without the
  `[pointer]` escape hatch; same for utilities like `opacity` and `zIndex` with no tokens defined.

- Fix cross-file style extraction on Windows. Resolved paths use forward slashes so aliased and relative `css()` imports
  match; POSIX is unchanged.

## 2.0.0-beta.8

### Patch Changes

- Fix PostCSS HMR style updates.

  Component edits now keep previous atoms available during refresh, and design-system source fallback files refresh
  through the driver instead of waiting for a restart.

## 2.0.0-beta.7

### Patch Changes

- Fix generated token types when a category has no tokens. A config with missing or empty categories no longer collapses
  `TokenValue` to bare `string`, so native CSS value autocomplete (e.g. `currentColor`) stays intact.
- Fix hot module reloading with the PostCSS integration (`@pandacss/dev/postcss`). Editing a component now updates its
  styles live, instead of leaving them stale until you restart the dev server.
  - @pandacss/compiler-shared@2.0.0-beta.7
  - @pandacss/config@2.0.0-beta.7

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

- Only extract JSX style props when `jsxFramework` is configured.

  This prevents CSS from being generated for JSX components in projects that have not enabled JSX extraction.
  Function-call extraction is unchanged.

- Add a WASI compiler fallback for WebContainer-based environments like StackBlitz.

## 2.0.0-beta.5

### Patch Changes

- Fix v2 CSS-output regressions in `globalCss` and nested style objects:

  - Bare element selectors (e.g. `'.article': { h2: { ... } }`) now nest as descendants instead of being dropped.
  - Comma-separated selector groups now distribute the parent to every member (`h2, h3, h4` →
    `.article h2, .article h3, .article h4`).
  - A composition (`textStyle`/`layerStyle`/`animationStyle`) combined with explicit properties now merges into one
    block, so a sibling override (e.g. `fontFamily`) wins by source order.
  - Multiline values (e.g. `gridTemplateAreas` template literals) collapse their whitespace, keeping the class name and
    emitted declaration single-line.
  - @pandacss/compiler-shared@2.0.0-beta.5
  - @pandacss/config@2.0.0-beta.5

## 2.0.0-beta.4

### Minor Changes

- Add a `--include` flag to the scanning commands (`panda`, `build`, `dev`, `check`, `cssgen`, `debug`, `info`,
  `buildinfo`) to override the config's `include` globs for a single run. The flag is repeatable and accepts
  comma-separated values, and replaces (does not merge with) the configured globs — useful for scanning a subset of
  files in CI or one-off builds.

### Patch Changes

- `styled-system/types/index` now re-exports `./jsx` for all JSX frameworks, not just React. Solid, Vue, Preact, and
  Qwik generated `types/jsx` but never re-exported it, which could cause "inferred type cannot be named" TypeScript
  errors.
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

- Fix slot recipe inference to include slots that appear only in `compoundVariants`. Previously, when `slots` was
  omitted from an `sva` call, a slot used solely inside a compound variant's `css` was dropped and its styles never
  emitted.
- Complete the SVG asset color-name shortening table (full parity with v1's 55 named colors) and fix a hex
  substring-match bug where values like `#fff000` were incorrectly shortened to `white000`.

## 2.0.0-beta.3

### Patch Changes

- Improve generated style prop types for native CSS values and Panda utilities.

  Utility shorthands like `bg`, `bgColor`, and `color` now accept the matching native CSS values when `strictTokens` is
  off. Keyframe steps also use the same style object types as global CSS.

- Trim surrounding whitespace before generating class names, so cssgen and runtime `css()` produce the same class for
  values like `'0 auto '`.
- Fix several nested arbitrary selector edge cases.

  - Keep `&` intact inside quoted attribute selector values, like `[data-category="sound & vision"]`.
  - Keep parent selectors like `&:last-child` attached to the parent when followed by a nested descendant such as
    `& .divider`.
  - Scope comma selector members without `&` as descendants.
  - Wrap combinator parents in `:is()` when a nested selector contains multiple `&` tokens.

- Fix generated types for recipes with no variants.

  Variant-less recipes no longer add a broad string index signature, so `defaultProps` and `createSlotRecipeContext`
  providers accept valid non-variant props again.

- Improve parse handling during extraction.

  - `.astro` frontmatter with a top-level `return` now extracts correctly.
  - Files Panda can't fully parse now warn instead of aborting the build. The warning explains that some styles may be
    missing. Use `--max-warnings 0` if you want parse warnings to fail CI.
  - @pandacss/compiler-shared@2.0.0-beta.3
  - @pandacss/config@2.0.0-beta.3

## 2.0.0-beta.2

### Minor Changes

- Skip rewriting generated files when the content is unchanged, so watch mode no longer bumps mtimes and triggers extra
  reloads/rebuilds for no-op codegen and CSS writes.

  The compiler write APIs now use object params consistently:

  - `writeArtifacts({ outdir, cwd, forceImportExtension, artifacts })`
  - `writeCss({ outfile, cwd, emitLayerDeclaration })`
  - `writeSplitCss({ outdir, cwd })`

### Patch Changes

- Fix cssgen dropping the leading dash on vendor-prefixed property names, so the class (and the CSS property) never
  matched the runtime.

  A vendor-prefixed property is authored PascalCase — `WebkitBackgroundClip`, `WebkitTextFillColor`, `MozAppearance`.
  The runtime `css()` hyphenates these with `property.replace(/[A-Z]/g, "-$&").toLowerCase()`, which prepends a dash to
  _every_ uppercase including the first → `-webkit-background-clip`, and names the class `-webkit-background-clip_text`.
  The native engine's `hyphenate_property` suppressed the dash on the first letter (`index > 0`), producing
  `webkit-background-clip` — so cssgen wrote `.webkit-background-clip_text { webkit-background-clip: text }`, a class
  the runtime never emits _and_ an invalid (de-prefixed) CSS property. The gradient-text pattern
  (`WebkitBackgroundClip: 'text'` + `WebkitTextFillColor: 'transparent'`) silently did nothing.

  `hyphenate_property` now prepends the dash to every uppercase letter (matching the runtime and legacy Panda's
  `wordRegex`/`/[A-Z]/g`), so `WebkitBackgroundClip` → `-webkit-background-clip` and `MozAppearance` →
  `-moz-appearance`. camelCase props are unchanged (`backgroundColor` → `background-color`), and the `msTransform` →
  `-ms-transform` special case is preserved.

- Fix object-map utility values generating CSS selectors that do not match runtime class names.

  Authored literal values now keep their literal class segment, e.g. `minHeight: '100vh'` emits `.min-h_100vh` instead
  of reverse-mapping to `.min-h_screen`.

- Fix the runtime `css()` naming `!important` classes differently from cssgen, so the rule never matched.

  `css({ padding: '0 !important' })` put `p_0_!important` on the element — the runtime hashed the whole string
  (`withoutSpace('0 !important')`) — but cssgen wrote `.p_0\!` (it strips `!important` and marks the class with a
  trailing `!`). The two never matched, so the `!important` declaration silently never applied. Same for
  `zIndex: '1002 !important'`, `whiteSpace: 'nowrap !important'`, `color: 'red.500 !important'`, etc.

  The generated runtime now mirrors legacy Panda (and the native emitter): it detects `!important`, strips it before
  hashing the value, and appends a trailing `!` to the final class — `p_0!`, `z_1002!`, `c_red.500!` — exactly the class
  cssgen emits (`.p_0\!`). Adds `isImportant` / `withoutImportant` runtime helpers (matching `@pandacss/shared`'s
  `/\s*!(important)?/i`) and wires them into `createCssRuntime`'s `serializeCss`, so both `css({})` and `css\`\`` are
  fixed in one place.

## 2.0.0-beta.0

### Minor Changes

- Emit native token CSS in the Rust stylesheet compiler and align the default `cssVarRoot` with JS output
  (`:where(:root, :host)`).

### Patch Changes

- Improve compiled JSX extraction so `css` props are recognized from framework runtime helper output, including React,
  Preact, Vue, Solid, and Qwik builds.
- Merge adjacent selectors that share an identical declaration block into one comma-joined rule (parity with the legacy
  engine's merge-rules pass).

  The v2 native emitter now coalesces consecutive rules with the same declaration block — e.g.
  `css({ _hover: { color: 'red' } })` + `css({ '[data-x] &': { color: 'red' } })` emits one
  `.hover\:color_red:hover, [data-x] .…:color_red { color: red }` instead of two separate rules. The merge is
  adjacency-only (cascade-safe, mirroring lightningcss's `CssRuleList::minify`) and runs at the IR level — no CSS
  parser, no new dependency, identical in the native and wasm builds. It covers the atomic and globalCss layers. CSS is
  functionally equivalent, just smaller.

- Sort container queries by their resolved `inline-size`, like media queries.

  The cascade sorter only recognized `width`-based queries, so theme container conditions (which emit
  `@container (inline-size >= …)`) fell back to raw-string ordering — e.g. `inline-size >= 16rem` sorted before
  `inline-size >= 8rem`, inverting the mobile-first cascade. The query parser now resolves direction + length across
  every size axis (`width`, `inline-size`, `height`, `block-size`), in both modern (`>=`/`<`) and legacy
  (`min-*`/`max-*`) forms, so container breakpoints sort by magnitude.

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
