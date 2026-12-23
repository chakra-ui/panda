# @pandacss/eslint-plugin

ESLint rules for Panda CSS that read your actual config. They know your tokens, recipes, patterns, and utilities — so
they catch a typo'd token, a deprecated recipe, or a hardcoded color that should be a token. 🐼

The plugin loads each Panda config once and lints against it.

> Beta. ESLint v9 flat config only. Most rules are report-only; a few add fixes/suggestions (noted below).

## Install

```sh
pnpm add -D @pandacss/eslint-plugin
```

You need ESLint 9 or later.

## Setup

Add the recommended config to `eslint.config.mjs`. Loading your Panda config is async, and ESLint
[supports a flat config that resolves to a Promise](https://eslint.org/docs/latest/use/configure/configuration-files),
so `await` it (top-level `await` works in flat config):

```js
import panda from '@pandacss/eslint-plugin'

export default [await panda.configs.recommended({ configPath: './panda.config.ts' })]
```

That's it. The rules now run against your project's tokens, recipes, and utilities.

Top-level `await` works in `eslint.config.mjs` (or `.js` with `"type": "module"`) and in `eslint.config.ts` (jiti ≥2 /
Node ≥22.13 / Deno / Bun). In a CommonJS `eslint.config.cjs`, export a Promise instead — ESLint resolves it:

```js
module.exports = (async () => {
  const panda = (await import('@pandacss/eslint-plugin')).default
  return [await panda.configs.recommended({ configPath: './panda.config.ts' })]
})()
```

The recommended config scopes itself to JS/TS/JSX files and **does not set a parser** — use your project's existing
parser. Most TS setups already have one via [`typescript-eslint`](https://typescript-eslint.io/), and framework projects
via their ESLint preset (`eslint-plugin-vue`, `astro-eslint-parser`, etc.). Panda's rules read source text directly, so
any parser that produces a `Program` works.

To lint framework files (`.vue`, `.svelte`, `.astro`), opt them in via `files` once their parser is configured:

```js
await panda.configs.recommended({ configPath: './panda.config.ts', files: ['**/*.{ts,tsx,vue}'] })
```

### Enabling opt-in rules / changing severities

`recommended` binds every rule under the `@pandacss` plugin, so add opt-in rules (or tweak severities) in your own
`rules` block after it:

```js
export default [
  await panda.configs.recommended({ configPath: './panda.config.ts' }),
  { rules: { '@pandacss/consistent-property-style': ['error', { style: 'shorthand' }] } },
]
```

### Monorepos

Call `recommended` once per Panda config and scope each to its package via `files`:

```js
export default [
  {
    ...(await panda.configs.recommended({ configPath: './packages/web/panda.config.ts' })),
    files: ['packages/web/**'],
  },
  {
    ...(await panda.configs.recommended({ configPath: './packages/app/panda.config.ts' })),
    files: ['packages/app/**'],
  },
]
```

> The Panda config is loaded once and cached; a long-running editor session won't pick up `panda.config` edits until
> ESLint restarts.

### oxlint

Install [Oxlint](https://oxc.rs) and register the plugin once in `.oxlintrc.json` or `oxlint.config.ts`. Oxlint's
[JavaScript plugin support](https://oxc.rs/docs/guide/usage/linter/js-plugins) is in alpha. List the rules you want to
enable.

```json
{
  "jsPlugins": ["@pandacss/eslint-plugin/oxlint"],
  "rules": {
    "@pandacss/no-invalid-nesting": "error",
    "@pandacss/no-debug": "warn",
    "@pandacss/prefer-token": ["warn", { "categories": ["colors"] }]
  }
}
```

In a single project, Panda looks for `panda.config.*` in the working directory and its parents.

#### Lint a workspace

Run Oxlint from the workspace root. Panda uses `packages` from `pnpm-workspace.yaml` if set. Otherwise, it reads
`package.json` workspaces, either an array or `workspaces.packages`.

```yaml
# pnpm-workspace.yaml
packages:
  - apps/*
  - packages/*
  - '!packages/legacy'
```

For each Panda project, put its config next to `package.json`. Panda recognizes `panda.config.ts`, `.js`, `.mts`,
`.mjs`, `.cts`, and `.cjs`. If no package has its own config, Panda uses the single-project lookup above. Globs such as
`packages/*` skip symlinked package directories.

- `apps/web/src/app.tsx` uses `apps/web/panda.config.ts`.
- `packages/ui/src/button.tsx` uses `packages/ui/panda.config.ts`.
- The closest configured package wins, even if a root config also matches the file. Files outside the package's
  `include` can still trigger `file-not-included`.
- A root config covers the remaining files. Without one, Panda rules skip those files. You need at least one config.

Panda loads every discovered config at startup, even for a single file. A broken config can stop the run. If the app
consumes a design system via a built manifest, run `panda lib` in the UI package first. Start the Oxlint language server
from the same root and restart it after changing a config, manifest, or workspace layout.

#### Use one config for all files

Set `PANDA_CONFIG_PATH` to skip discovery. Relative paths and `include` globs use the working directory. To keep a root
config in charge of every package, run the following from the workspace root.

```sh
PANDA_CONFIG_PATH=./panda.config.ts oxlint .
```

For custom layouts, you can still use `createPandaPlugin({ cwd, configPath })` in a local adapter.

## Rules

These rules are on in `recommended`:

- `no-invalid-token-paths` (error) — a token reference that doesn't exist, e.g. `token('colors.ghost')` or
  `'1px solid {colors.ghost}'`. A missing path is reported even with a valid fallback such as
  `token(sizes.ghost, 10px)`.
- `no-invalid-nesting` (error) — a nested selector missing `&` (`':hover'` instead of `'&:hover'`), which Panda silently
  ignores. Suggests prefixing `&`.
- `file-not-included` (error) — a file uses Panda but sits outside your config `include`, so its styles never get
  generated.
- `no-dynamic-styling` (warn) — a style value Panda can't read at build time, so it generates no CSS for it, e.g.
  `css({ color })` with `color` from state. Constants Panda resolves are fine. Recipe variants, spreads, and components
  Panda doesn't own aren't reported.
- `no-unsafe-token-fn-usage` (warn) — a style value that is only a token reference, `'token(colors.red.500)'` or
  `'{colors.red.500}'`, where the plain name `'red.500'` emits the same CSS. Also flags `token()` and `token.var()`
  calls in style values: `token()` writes the raw value, so theme changes don't reach it. References are autofixed;
  calls get a suggestion.
- `no-deprecated` (warn) — use of a deprecated token, utility, recipe, or pattern. If you set
  `deprecated: 'use X instead'` in config, that message shows up in the lint error.
- `prefer-token` (warn) — a raw value where a token exists, with the token to use. In `recommended` it's scoped to
  colors (the old `no-hardcoded-color`); widen it with `categories` (see below).
- `no-debug` (warn) — a leftover `debug: true`.
- `extraction-diagnostics` (warn) — parse or extraction problems Panda hit in the file.

The rest are off by default. Turn them on per project:

- `no-important` — `!important` in styles.
- `no-margin-properties` — margin props; nudges you toward `gap` and layout patterns.
- `no-physical-properties` — physical props that have logical equivalents (`left` → `insetInlineStart`).
- `no-shorthand-longhand-mix` — a shorthand and one of its longhands in the same block (`margin` + `marginLeft`); the
  longhand wins regardless of source order. Takes `ignore` (groups to allow).
- `consistent-property-style` — enforce one property style: Panda shorthand aliases (`ml`) or longhand canonical names
  (`marginLeft`). Autofixable. Takes `style: 'shorthand' | 'longhand'` (default `longhand`) and `ignore`.
- `prefer-text-style` — a style object setting two or more typography properties that should be one `textStyle` token.
- `no-primitive-token` — a primitive/core token where a semantic token exists for that category. Takes `categories` and
  `allow`.
- `sort-properties` — sort style properties by group: layout first, then box model, typography, visuals, and conditions
  last. Autofixable, and never changes the generated CSS. Pattern props and recipe variants stay first; spreads and
  props that aren't styles stay where they are. Takes `groupOrder` to reorder the utility groups (`Display`, `Position`,
  `Margin`, `Color`, …); custom utilities join a group with `group: 'Color'` in config. Keys never move across a blank
  line; set `allowLineSeparatedGroups: false` to sort the whole block.

Enable an opt-in rule like any other:

```js
import panda from '@pandacss/eslint-plugin'

export default [
  await panda.configs.recommended({ configPath: './panda.config.ts' }),
  { rules: { '@pandacss/no-important': 'error' } },
]
```

## Options

`no-deprecated` takes a `kinds` option to narrow what it checks:

```js
{ rules: { '@pandacss/no-deprecated': ['warn', { kinds: ['tokens', 'recipes'] }] } }
```

Valid kinds: `tokens`, `utilities`, `recipes`, `patterns`. All are checked by default.

`prefer-token` takes `categories` (which token categories to enforce; defaults to all) and `allow` (raw values to
permit):

```js
{ rules: { '@pandacss/prefer-token': ['warn', { categories: ['colors', 'spacing'], allow: ['transparent'] }] } }
```

It lists the tokens that carry the value and offers each as an editor quick-fix, so you pick — semantic and primitive
both shown (semantic first), themed tokens marked `(themed)`. It matches equivalent forms (`#FFF` == `#ffffff`, `16px`
== `1rem`):

```
Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.
  💡 Use the token "fg.error"
  💡 Use the token "red.500"
```

Quick-fixes apply to each offending leaf — flat literals (`color: '#f00'`), values nested in conditions
(`color: { base: '#f00' }`), and responsive-array elements (`color: ['#f00', ...]`). Coverage spans `css()`, style
props, and recipe styles in `cva()` / `sva()` / `styled('div', { ... })` (`base`, `variants`, `compoundVariants`).

`no-primitive-token` takes `categories` (which token categories to enforce; defaults to categories with semantic tokens)
and `allow` (primitive token paths to permit):

```js
{ rules: { '@pandacss/no-primitive-token': ['error', { categories: ['colors'], allow: ['red.500'] }] } }
```

This complements `prefer-token`: `prefer-token` maps hardcoded CSS values to tokens; `no-primitive-token` maps primitive
tokens to semantic tokens. Categories without semantic tokens are skipped, so spacing primitives are allowed unless you
define semantic spacing tokens.

### Migrating from `no-hardcoded-color`

`no-hardcoded-color` is now `prefer-token` scoped to colors. Replace it with:

```js
{ rules: { '@pandacss/prefer-token': ['warn', { categories: ['colors'] }] } }
```

`recommended` already does this, so if you use `configs.recommended` there's nothing to change.

## Settings

The plugin finds your config in this order:

1. `settings.panda.configPath`
2. `settings['@pandacss/configPath']` (migration alias)
3. the nearest Panda config to the file being linted

```js
export default [panda.configs.recommended(), { settings: { panda: { configPath: './panda.config.ts' } } }]
```

## How it works

The plugin builds one Panda compiler per config and reuses it across files. Rules don't re-parse — they ask the compiler
what each file means to Panda (which calls are `css`, which tag is a recipe, which value resolved to a token) and report
on the ESLint nodes. Config loading happens once, up front, so the rule visitors stay synchronous and fast.
