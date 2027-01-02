---
title: Virtual Styled-System (Design-System Consume)
status: draft
scope:
  - packages/config
  - packages/cli
  - packages/compiler-shared
  - crates/pandacss_codegen
related:
  - OSS-2355
  - discussion/3522 #7
---

# Virtual Styled-System (Design-System Consume)

## Summary

A published design system should ship a **canonical `styled-system/` runtime** (types + `css` / recipes / patterns / jsx
helpers) on npm. Consuming apps should **not** regenerate and re-alias a full copy of that tree. Today, `designSystem`
registers one DS package; parent design systems are discovered through each manifest's `designSystem` field. The host
resolves each manifest → **preset + buildInfo + styled-system import roots**, merges presets without a duplicate
`presets: ['@acme/ds/preset']` entry, and sets **`importMap` to both the DS package paths and the app's local
`outdir`**. App `panda codegen` emits only the **overlay** artifacts required when the app extends the merged config in
ways that need new JS/TS modules (patterns with transforms, app JSX names, callbacks, merged types).

This note is the consume-side companion to [build-info.md](./build-info.md) (portable extraction) and
[config-loading-design.md](./config-loading-design.md) (config snapshot). Discussion context:
[Panda #3522](https://github.com/chakra-ui/panda/discussions/3522) item #7 (virtual / shared styled-system).

## Canonical scope

This note owns the canonical design-system `styled-system` package surface, dual importMap behavior, and overlay codegen
plan. The `designSystem` field, `panda/lib.json`, manifest parent chains, and diagnostics are owned by
[design-system-manifest.md](./design-system-manifest.md). Build-info hydration and tree-shaking are owned by
[build-info.md](./build-info.md).

## Problem

Today each Panda project runs `panda codegen` and materializes a full local `styled-system/`. That works in monorepos
where every package owns its codegen. It breaks for npm-published design systems:

- DS ships `dist/styled-system`; app codegen produces a **second** tree.
- Consumers wire **bundler aliases** (`@/styled-system` → `@acme/ds/dist/...`) — fragile at scale.
- App preset extensions that need **generated modules** (custom patterns, JSX factories, merged types) have no clear
  split between “reuse DS runtime” and “emit app delta.”

## Goals

1. **DS owns the base styled-system** — published via `package.json` exports, built in DS CI.
2. **Reuse the manifest entrypoint** — consume manifest import roots without requiring a parallel
   `presets: ['@acme/ds/preset']` entry.
3. **Dual `importMap`** — extraction matches imports from **both** `@acme/ds/...` (node_modules) **and**
   `./styled-system/...` (app overlay).
4. **Overlay codegen** — app runs codegen only for config extensions that require new JS/TS files; not a duplicate of
   the DS tree.
5. **Build-info hydrate** — DS component CSS travels via `panda/buildinfo.json`; app does not re-extract DS source.

Non-goals (for now): npm/pnpm **overrides** of a global `styled-system` package name; bundler-specific alias generation
(Panda-owned `importMap` is the primary contract).

## Design-system entrypoint

The consumer entrypoint is `designSystem: '@acme/ui'`. The manifest schema, preset merge order, parent-chain walk, and
fallback behavior live in [design-system-manifest.md](./design-system-manifest.md). This note starts after that: once
the host has resolved the manifest chain, it needs a dual import map and app-only overlay codegen.

## `importMap` input shapes (v1 parity)

Author-facing `config.importMap` accepts **three input forms** (same contract as v1 `@pandacss/types` /
`packages/core/src/import-map.ts`). The host **normalizes** all forms to a single internal `ImportMapOutput` — category
keys with **`string[]`** values — before `createConfigSnapshot` and the Rust extractor.

```ts
type ImportMapInput = {
  css?: string | string[]
  recipes?: string | string[]
  patterns?: string | string[]
  jsx?: string | string[]
  tokens?: string | string[]
}

type ImportMapOption = string | ImportMapInput

// Author config:
importMap?: ImportMapOption | ImportMapOption[]
```

### String — one styled-system root

Expands to every category by appending the conventional subpath:

```ts
importMap: '@acme/ui'
// normalizes to:
{
  css: ['@acme/ui/css'],
  recipe: ['@acme/ui/recipes'],
  pattern: ['@acme/ui/patterns'],
  jsx: ['@acme/ui/jsx'],
  tokens: ['@acme/ui/tokens'],
}
```

### Array of strings — multiple roots (DS + local)

Each entry expands like the string form; results are **concatenated per category**:

```ts
importMap: ['@acme/ui', './styled-system']
// normalizes to:
{
  css: ['@acme/ui/css', './styled-system/css'],
  recipe: ['@acme/ui/recipes', './styled-system/recipes'],
  pattern: ['@acme/ui/patterns', './styled-system/patterns'],
  jsx: ['@acme/ui/jsx', './styled-system/jsx'],
  tokens: ['@acme/ui/tokens', './styled-system/tokens'],
}
```

This is the **recommended author shape** for DS consume when not relying solely on auto-wiring: one string for the DS
package root, one for the app `outdir` basename.

### Object — per-category control

Each field is `string | string[]`. Omitted categories default to `{outdir}/{category}` (legacy v1 behavior):

```ts
importMap: {
  css: ['@acme/ui/css', './styled-system/css'],
  patterns: './styled-system/patterns', // app overlay only — DS patterns matched via @acme/ui root elsewhere
}
```

Use the object form when categories should **not** share the same roots (e.g. DS for `css`/`recipes`, local-only for
`patterns`/`jsx` after overlay codegen).

### Internal contract (Rust / snapshot)

After normalization, `SerializedConfig.importMap` is always the expanded object with **`recipe`** (singular key, v2 Rust
alias for `recipes`). The extractor matches import sources by **substring** against each category array (see
[extraction-pipeline.md](./extraction-pipeline.md)).

Normalization lives in **`@pandacss/compiler-shared`** (`normalizeImportMap`, `prepareCompilerConfig`), applied in
`config` snapshots and native/wasm bindings before Rust. Rust only accepts the expanded `ImportMapOutput` shape.

## `designSystem` + `importMap` merge

After manifest resolution, the host derives import paths for extraction:

1. For each resolved manifest, read `importMap` export roots (or derive from package name like string form above).
2. Normalize user `importMap` (if any) via the same string | array | object rules.
3. **Merge** auto DS paths with user paths — default: **prepend DS roots, append user roots** per category (same as
   array-of-strings semantics).

**Minimal app config (auto-wired):**

```ts
export default {
  designSystem: '@acme/ui',
  patterns: { hero: { … } },
  // importMap omitted → host synthesizes:
  //   ['@acme/ui', '<outdir>']  (string array merge)
}
```

**Explicit dual-root (equivalent):**

```ts
export default {
  designSystem: '@acme/ui',
  importMap: ['@acme/ui', 'styled-system'],
  patterns: { hero: { … } },
}
```

**Fine-grained (object):**

```ts
export default {
  designSystem: '@acme/ui',
  importMap: {
    css: '@acme/ui/css',
    recipes: '@acme/ui/recipes',
    patterns: ['@acme/ui/patterns', 'styled-system/patterns'],
    jsx: ['@acme/ui/jsx', 'styled-system/jsx'],
  },
}
```

**Why both DS and local must appear (in any form):**

| Source import                               | Matched when                                                                       |
| ------------------------------------------- | ---------------------------------------------------------------------------------- |
| `import { css } from '@panda/css'`          | Bundler/tsconfig resolves to a path substring in `importMap.css` (DS and/or local) |
| `import { button } from '@acme/ui/recipes'` | DS root in `importMap.recipe`                                                      |
| `import { hero } from '@panda/patterns'`    | Local `styled-system/patterns` in `importMap.pattern` (overlay codegen)            |
| DS package source using `@acme/ui/css`      | DS root in `importMap.css`                                                         |

User `importMap` **merges with** auto-generated DS entries; it does not replace them unless an explicit opt-out is added
later (`importMapDesignSystems: false` or similar — TBD).

Stacked DS (`@acme/ui` extends `@acme/base`): merged importMap includes **each registered DS root** that appears in
manifest resolution (leaf first), then user roots, then local outdir. Transitive preset merge already folded base into
the effective config; importMap only needs paths that appear in **source imports**.

## Dual-root resolution (summary)

Regardless of author syntax, the **effective** normalized map for a typical DS app looks like:

```ts
{
  css: ['@acme/ui/css', 'styled-system/css'],
  recipe: ['@acme/ui/recipes', 'styled-system/recipes'],
  pattern: ['@acme/ui/patterns', 'styled-system/patterns'],
  jsx: ['@acme/ui/jsx', 'styled-system/jsx'],
  tokens: ['@acme/ui/tokens', 'styled-system/tokens'],
}
```

String/array/object are equivalent ways to author that; `designSystem` auto-wiring produces the same via
`['@acme/ui', outdir]`.

## Codegen split: DS base vs app overlay

### DS publishes (CI, once)

Full styled-system for **DS config at publish time**:

```txt
@acme/ui/
  styled-system/
    css/          ← css(), cva(), cx(), …
    recipes/
    patterns/
    jsx/
    types/        ← SystemStyleObject for DS contract
    tokens/
  dist/panda/
    lib.json
    buildinfo.json
    preset.mjs
```

### App generates (overlay, when needed)

`panda codegen` runs against the **merged config** (DS preset + app extensions) but writes **only artifacts the DS
package does not ship**:

| Extension kind                         | Needs local JS/TS?                     | Overlay output                              |
| -------------------------------------- | -------------------------------------- | ------------------------------------------- |
| Tokens / semantic tokens               | Types only (optional)                  | `types/` merge or augment                   |
| Utilities (standard)                   | Types only                             | `types/`                                    |
| Conditions                             | Types only                             | `types/`                                    |
| Config recipes (new names)             | `recipes/*.mjs` + types                | `recipes/`, `types/`                        |
| Pattern + `transform`                  | `patterns/*.mjs`, `codegenSource`, jsx | `patterns/`, `jsx/`, `types/`               |
| `utility.transform` / `utility.values` | callbacks + types                      | callbacks in snapshot; no duplicate `css()` |
| App-only JSX pattern                   | `jsx/*.mjs`                            | `jsx/`, `types/`                            |

**Default overlay layout:**

```txt
app/styled-system/
  css/index.mjs           ← re-export @acme/ui/css (optional barrel; importMap may skip if dual-path)
  patterns/hero.mjs       ← app-only
  jsx/hero.mjs
  types/index.d.ts        ← merged DS + app (codegen from full effective config)
  index.mjs               ← optional public barrel for the app package
```

Codegen **must not** re-emit DS recipe/pattern files that already exist at `@acme/ui/...` unless the effective config
**changes** a DS-owned definition (warn / conflict — policy TBD).

### When overlay codegen runs

- App adds/changes patterns, conditions, recipes, or callbacks that need files.
- `diffConfig` / codegen deps signal `patterns.*`, `conditions.*`, etc. changed.
- DS version bump: refresh lockfile; re-run overlay codegen if merged types change — DS base imports update via
  node_modules, not regeneration.

Config-only extensions (tokens, simple utilities) may need **types-only** regen with **no** new runtime modules — DS
`css()` in node_modules remains sufficient for CSS emit.

## End-to-end flow (app consuming `@acme/ui`)

```txt
@app
  panda.config.ts          designSystem: '@acme/ui', patterns: { hero }
        │
        ├─► manifest @acme/ui → preset + buildInfo + importMap paths
        │
        ├─► merged config ──► compiler (extract app source, emit app CSS)
        │
        ├─► importMap normalize → ['@acme/ui', 'styled-system'] (or equivalent object)
        │
        ├─► hydrate(buildInfo) ──► DS component CSS without re-extracting DS
        │
        └─► codegen (overlay) ──► styled-system/patterns/hero.* , types/
```

**App source:**

```tsx
import { css } from '@panda/css' // → @acme/ui/css (importMap)
import { Button } from '@acme/ui/jsx/button'
import { hero } from '@panda/patterns' // → ./styled-system/patterns/hero
```

## Stacked DS

Middle DS (`@acme/ui`) manifest already points at `@acme/base`. App lists `designSystem: '@acme/ui'` only; host resolves
parent links and merges both presets. importMap uses **ui** styled-system paths by default; add **base** paths when the
app imports `@acme/base/...` directly. Hydrate ui buildInfo first; hydrate base when imports require base-only modules
not covered by ui's artifact (see
[build-info.md — Stacked design systems](./build-info.md#stacked-design-systems-ds-on-ds)).

## Package exports (DS)

```jsonc
{
  "name": "@acme/ui",
  "exports": {
    "./panda/*": "./dist/panda/*",
    "./css": "./styled-system/css/index.mjs",
    "./css/*": "./styled-system/css/*",
    "./helpers": "./styled-system/helpers.mjs",
    "./recipes/*": "./styled-system/recipes/*",
    "./patterns/*": "./styled-system/patterns/*",
    "./jsx/*": "./styled-system/jsx/*",
    "./types": "./styled-system/types/index.d.ts",
  },
}
```

## Built vs deferred

- ✅ **Runtime left out of the source transform** — see
  [Generated files are never transformed](./transformer/README.md#generated-files-are-never-transformed).
- ✅ **Build info** — produce, hydrate, tree-shake, token identity ([build-info.md](./build-info.md)).
- ✅ **importMap** as substring arrays — extractor supports multiple paths per category today (normalized
  `ImportMapOutput` only).
- ✅ **Singular `designSystem` consume** — resolve `panda/lib.json`, merge manifest presets, prepend DS import-map
  roots, hydrate build info, and fall back to manifest `files` when build info is stale (singular field; see
  [design-system-manifest.md](./design-system-manifest.md)).
- ✅ **Preset merge** — `config` resolves authored presets and manifest presets.
- ✅ **importMap normalization** — `normalizeImportMap` / `prepareCompilerConfig` in
  [`packages/compiler-shared/src/import-map.ts`](../packages/compiler-shared/src/import-map.ts); applied in `config`
  snapshots and native/wasm compiler bindings before Rust.
- ✅ **importMap auto-wiring** — `withDesignSystemImportMap` prepends each DS manifest root, appends the local `outdir`
  basename, then the user's own `importMap`.
- ✅ **Manifest wire format** — `panda/lib.json` (via `./panda/*`) with `preset`, `buildInfo`, `importMap`,
  `designSystem` (parent), `files`.
- ✅ **Overlay codegen (single-level)** — see [v1 overlay shape](#v1-overlay-shape-single-level) below.
- ✅ **Runtime virtualization (single-level)** — every runtime import specifier (`helpers`, `css`/`cx`/`cva`/`sva`/
  `conditions`/`index`, not just recipe/pattern/jsx definitions) resolves through `CodegenContext::runtime_import` /
  `CodegenOverlay::resolve` to either the DS package or the local path. With no overlay, output stays byte-identical.
- ✅ **Import-based hydration narrowing** — `optimize.treeshakeDesignSystem` (see
  [build-info.md](./build-info.md#opt-in-consume-narrowing)).
- ⬜ **Overlay codegen (nested chains)** — multi-root barrel disambiguation across a DS-on-DS chain.
- ✅ **Recipe/pattern runtime factory virtualization** — when `virtualizeCss`, `recipes/runtime` /
  `patterns/runtime` are thin star barrels onto `<ds>/recipes/runtime` and `<ds>/patterns/runtime`; delta modules keep
  `./runtime`.
- ⬜ **Plural `designSystems` config field** — consume multiple independent DS packages without a parent-chain relation.
- ✅ **Virtual styled-system DX** — `panda lib` publishes the design system's styled-system subpath exports (`./css`,
  `./css/*`, `./helpers`, `./recipes`, `./patterns`, `./jsx`, `./tokens`, plus `/*` wildcards for deep imports), so the
  consumer's overlay barrels resolve with no bundler aliases. Only categories the codegen emitted are exported. A
  consume-side diagnostic, `design_system_export_missing` (error), fires when a DS `package.json` is missing a subpath
  the overlay needs to virtualize. TS `paths` generation stays optional.

## v1 overlay shape (single-level)

When the app declares a single-level `designSystem`, the host builds a `CodegenOverlay` (`buildCodegenOverlay` in
`@pandacss/config`) from the resolved manifest: the DS `jsx`/`recipes`/`patterns` import roots plus the DS-owned recipe
and pattern names (minus any the app redefined). It rides `GenerateArtifactOptions.overlay` through the driver into the
Rust codegen graph. When absent, codegen output is byte-identical to today.

The overlay re-exports the design system's recipe, pattern, and jsx-component **definitions** and skips re-emitting
them. It also virtualizes the runtime: every generated module's runtime import specifier is routed through
`ctx.runtime_import(RuntimeImport::…, "../local/path")`, which asks `CodegenOverlay::resolve` whether that import should
point at the DS package or fall back to the local relative path. With no overlay, `resolve` never fires and output is
byte-identical to today.

**Overlay input + gate.** At `loadConfig`, the host records `metadata.overlayInput` (`DesignSystemOverlayInput`):

- `authored` — whether the app (config **or** a non-DS preset) authored `conditions` / `breakpoints` /
  `utilities` / `tokens`
- `compatible` — whether every app-authored runtime option matches the leaf DS preset after the same defaults
  (`prefix` / `hash` / `separator` / `jsxFramework` / `jsxFactory` / `jsxStyleProps` / `syntax` /
  `strictTokens` / `strictPropertyValues` / `shorthands`)

`buildCodegenOverlay` is a pure projection of that input:

| Situation | Overlay? | helpers | css/ |
|---|---|---|---|
| Pure consumer | yes | yes | yes |
| App adds a recipe | yes | yes | yes |
| App authors utilities/tokens | yes | yes | **no** |
| App changes `prefix` / `jsxFramework` / `jsxFactory` | **no** | — | — |
| Nested DS chain | **no** | — | — |

When `compatible` is false, the overlay is **absent** (full local tree) — never “runtime local + DS recipe
re-exports.” Class-name mismatches (`hash` / `prefix` / `separator`) also feed hydrate `optionMismatch` from the same
diff.

Virtualization is coarse by design, not per-file:

- `helpers` is a standalone module (not pulled through `css/`), so it virtualizes whenever an overlay exists
  (`virtualizeHelpers`) as a local star barrel onto `<ds>/helpers`.
- The whole `css/` directory (`css`, `cx`, `cva`, `sva`, `conditions`, `index`) is one unit. Its files cross-import as
  siblings, so it virtualizes together or stays local together: `virtualizeCss = !authored.conditions &&
  !authored.breakpoints && !authored.utilities && !authored.tokens`.
- When `css/` stays local, the design system's recipes, patterns, and jsx pattern components are emitted locally too
  (`ownedRecipes` / `ownedPatterns` are empty). The design system's copies import its own `css/` by relative path, so
  re-exporting them would resolve class names against the design system's config and ship a second `css` runtime.
- "Redeclare" means the app **authors** that config field (config or non-DS preset), not merely inherits it through the
  merged design-system preset.

When `css/` is virtualized, `css/index` becomes a deep star barrel (values + types):

```js
export * from '<ds>/css/css'
export * from '<ds>/css/cva'
export * from '<ds>/css/cx'
export * from '<ds>/css/sva'
```

`helpers` stays a single-module star: `export * from "<ds>/helpers"`.

With an overlay, `panda codegen` writes into the app `styled-system`:

- **recipes / patterns** — only app-added (and app-redefined) modules are emitted; the index deep-stars each owned DS
  module (`export * from '<ds>/recipes/chip'`, `export * from '<ds>/patterns/stack'`) and `export *`s the local app
  modules. Deep stars pull both runtime values and companion types (`ChipVariantProps`, `StackProperties`, …). Owned
  and app sets are disjoint, so there is no ambiguous export.
- **jsx pattern components** — only app patterns are emitted; the index deep-stars owned DS components
  (`export * from '<ds>/jsx/rail'`) and star-exports the app's own from `./<stem>`. A redefined pattern is app-owned, so
  it stays local and the DS one isn't re-exported — no collision. Package `./jsx/*` exports must exist for these deep
  paths (required by `design_system_export_missing`).
- **jsx runtime helpers** — `factory`, `helper`, `is-valid-prop`, `create-recipe-context`, and
  `create-slot-recipe-context` virtualize together when `virtualizeCss` (they cross-import as siblings / share css).
  Emitted as `export * from '<ds>/jsx/<stem>'`. `"use client"` stays on the DS recipe-context modules; local barrels are
  directive-free re-exports. Kept local when css stays local so `is-valid-prop`'s utility property set stays correct.
- **helpers** — virtualized independently; re-exports `<ds>/helpers` whenever the overlay is present.
- **css / cva / cx / sva / conditions / index** — virtualized together as the `css/` unit (see overlay input above), or
  all emitted locally together. The local `css/index` deep-stars each sibling from the DS when virtualized.
- **tokens, types** — emitted locally as normal (per-app merged config, not DS-owned runtime).
- **recipes/runtime, patterns/runtime** — when `virtualizeCss` **and** the DS owns that category, emitted as
  `export * from '<ds>/recipes/runtime'` (resp. patterns) so app delta modules can keep importing `./runtime`. When the
  DS owns none (app-only delta) or css stays local, the full factory emits locally.

Name collisions between the app and the design system surface as `design_system_artifact_conflict` (warning); the app
wins. A DS `package.json` missing an `exports` subpath the overlay needs (`./helpers`, `./css`, `./css/*`, `./recipes`,
`./patterns`, `./jsx`, `./jsx/*`, …) surfaces `design_system_export_missing` (error) instead of a silent bundler
failure. `./jsx` / `./jsx/*` are required when `jsxFramework` generates JSX (react, preact, solid, vue) and the
overlay re-exports the jsx runtime (with css) or DS-owned patterns — not tied to patterns alone. `panda lib` syncs those styled-system category exports (including `./jsx` / `./jsx/*` when JSX artifacts
exist). Nested chains skip the overlay entirely and emit the full local tree — merge and hydrate from the earlier
phases still apply.

Verified end-to-end in `sandbox-design-system`: the DS ships a `tag` recipe, the app adds a `panel` recipe and consumes
both, and a Vite build resolves the re-exports.

## Unresolved questions

- Manifest location for the virtual overlay layer: reuse `panda/lib.json`, add a second manifest, or derive from
  `package.json` exports.
- importMap merge: append-only vs user override wins vs explicit `importMap.designSystem: false` opt-out.
- Overlay codegen conflict when app redefines a DS pattern/recipe name.
- TS project references: generate `paths` in tsconfig from effective importMap or rely on package exports only.
- Monorepo workspace: `designSystem: 'workspace:@acme/ui'` resolution.
- Whether local `styled-system/css` re-export barrel is required or dual importMap alone is enough for all bundlers.

## Related

- [Build info](./build-info.md) — portable extraction, manifest sketch, stacked DS hydrate.
- [Config loading](./config-loading-design.md) — snapshot, callbacks, preset resolution.
- [Compiler lifecycle](./compiler-lifecycle.md) — Rust owns extract/emit + artifact generation; JS host orchestrates
  writes.
- [Output & host layer](./output-and-host-layer.md) — driver orchestration, config diff → codegen deps.
- [Panda #3522](https://github.com/chakra-ui/panda/discussions/3522) — virtual / shared styled-system (#7), buildinfo
  tree-shaking (#8).
