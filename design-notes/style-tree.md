# StyleTree

## Summary

The extractor attaches one `StyleTree` to each style object (`css()`, JSX, or a CVA base). The tree records span-backed
`Ternary`, `And`, and spread sites so transform can build class expressions without parsing the source again.
`StyleTree` and `style_lower` are the only path for conditional rewrites. The legacy `css_conditional` and
`jsx_conditional` source collectors are gone.

Encoding and NAPI `Literal` `data` both use the same projection rules. Transform extraction borrows the tree through
[`project_literal`](../crates/pandacss_extractor/src/style_tree.rs); normal extraction consumes the tree and moves its
owned strings into `Literal`. The extractor does not run a separate `expression_to_literal` walk over the same AST.

## Structural queries

The extractor owns structural queries in `style_tree/queries.rs`; project lowering consumes those queries alongside the
retained tree. Whole-tree analysis includes spanless `Branches`, while local open-value analysis deliberately skips
those alternatives because they have no local condition to rewrite. A logical spread is distinct from a logical property
value. These policies share one open-value walker and are covered by focused inline snapshots.

## Shape

```rust
pub enum StyleTree {
    String(String),
    Number(f64),
    Bool(bool),
    Null,
    Token { path: String, value: String },
    Object(StyleObject),
    Array(Vec<StyleTree>),
    Ternary { test: Span, consequent: Box<StyleTree>, alternate: Box<StyleTree> },
    And { test: Span, value: Box<StyleTree> },
    Branches(Vec<StyleTree>), // span-less (cross-file / Literal::Conditional)
    Open { span: Span },
    OpenWithFallback { span: Span, fallback: Box<StyleTree> },
}
```

- **`#[serde(skip)]` on attach points** — `ExtractedCall::style_args` and `ExtractedJsx::style` stay inside Rust. The
  serialized NAPI `data` shape is unchanged.
- **Spans, not owned condition strings** — `test` is a `pandacss_shared::Span` into the file source. Tests assert the
  structure and spans; printers read the source during lowering.
- **`Branches`** — encode expands all arms (`Literal::Conditional`). Transform cannot rewrite them without a local
  condition span. Used for cross-file imports and `Literal` rehydration.
- **`Open`** — transform cannot rewrite it, and encode has no fallback. Used for unresolvable values and arms.
  `project_literal(Open)` returns `None`, so encode skips the property.
- **`OpenWithFallback`** — transform cannot rewrite it, but encode can use a known fallback. Used for dynamic left
  operands of `||` and `??`, binding defaults, and duplicate properties with an unresolved value.
  `project_literal(inner)` returns the fallback.
- **Open spans** — both carry the span of the unknown value in the file being extracted. A value that is open as a whole
  is anchored where it's used (`expression_to_style_tree` re-anchors it), so `color={tone}` points at `tone` even when
  `tone` is a defaulted parameter. Members of a resolved container keep the span where they're written. Cross-file
  values anchor at the import binding. Tooling reads these spans; transform and encode ignore them.

`StyleSpread` uses the same split. `Open { span, kind }` represents an opaque spread (`kind: Spread`) or a member Panda
can't key, such as a computed property, method, or accessor (`kind: Property`). Its span tells one `{...props}` from
another in the partial fold. `OpenWithFallback { fallback, overridden }` represents dynamic `...(a || b)` and
`...(a ?? b)`. Transform bails on both; encode combines a known fallback with the values set elsewhere.

Static inline object spreads merge into `entries` and do not consume a `StyleSpread` slot. JSX spread planning skips
them only when every source key is an extractable style prop; runtime-bearing or opaque spreads still bail.

`Ternary` and `And` record keys overwritten by later static entries. Lowering removes those keys from both branches to
preserve source-order overrides. For JSX, the transformer keeps runtime props and the generated class in the same
conditional branch. This preserves prop order and evaluates the condition once.

Conditional sites lower in source order against a base with rewritten paths removed. Overlapping paths bail because
independent atomic classes cannot represent object last-write-wins behavior.

## `project_literal`

Borrowed and consuming projection use separate ownership-specific walkers over shared reducers for branch collapsing,
spread merging, and object precedence. This keeps one semantic contract without cloning the transform tree or the normal
extraction path's owned keys and values.

Maps `StyleTree` to `Option<Literal>` for encoding:

| StyleTree                       | Literal                                         |
| ------------------------------- | ----------------------------------------------- |
| Ternary, both arms              | `Conditional([a,b])` (collapse if equal)        |
| Ternary, one arm `Open`         | the known arm only (encode-lenient)             |
| Branches                        | `Conditional([...])` (collapse if equal/single) |
| And                             | project `value` only (right-only peel)          |
| OpenWithFallback                | project inner (right-only peel for `\|\|`/`??`) |
| Open                            | `None`                                          |
| Object static entries           | merge last-wins                                 |
| `StyleSpread::Ternary` / `And`  | `combine_object_entry` like `spreadConditions`  |
| `StyleSpread::OpenWithFallback` | `combine_object_entry` of fallback object       |
| `StyleSpread::Open`             | skipped for encode                              |
| Leaves                          | 1:1 (`Token` keeps path)                        |

### Layers that may not apply

Encoding merges a JSX `css` prop over the props beside it, so a style that is always overridden gets no CSS. That is
only safe when every layer applies on every render. Two places keep that information in the `Literal`:

- An object or array behind `&&`, `||` or `??` inside an array projects to `Conditional([value, null])`, the same as
  `cond ? value : null`.
- A `css` prop that can leave an earlier value in place gets a `null` alternative. `color: on ? 'red' : 'blue'` doesn't,
  because both sides override.

When a layer is `Conditional`, `process_style_props` encodes every layer and the runtime picks the class. This can emit
an unused rule for a style that another layer always overrides, the same as `css()` does.

### Whole-argument values

`keyframes()`, `positionTry()` and `viewTransition()` hash their whole argument, so per-property alternatives aren't
enough. `runtime_literals` lists every object the argument can be, and `data[0]` becomes a `Conditional` of whole
objects. Each one gets its own name and CSS.

- The same condition written twice gives the same answer, so `from: open ? 0 : 1, to: open ? 1 : 0` has two versions,
  not four. Conditions that call a function are treated as independent.
- `cond && value` has a `false` and a `null` version, since an optional prop can be `undefined`. A comparison or `!cond`
  only has `false`.
- A version that includes an unknown value has no known name, so it gets no CSS.
- Only the first 64 versions get CSS.

A template with a conditional part is expanded the same way, one string per combination.

### Recipe configs

The projected `Literal` can't tell `...(ok && { base })` from `base`, so transform checks the tree with
`recipe_config_depends_on_condition` and leaves the `cva()` or `sva()` call at runtime. The one exception is a condition
inside a `cva` `base`, which lowers to a ternary.

## Lower API

`pandacss_transform::style_lower`:

- `lower_style_tree(...) -> LowerResult { Static(String), Expr(ClassExpr), Bail }`
- `print_class_expr` for nested ternaries / multi-site `Join`
- Budget: at most 64 sites
- `Bail` on rewrite-critical `Open` / `OpenWithFallback`
- Paths: `PathSeg::{Key, Index}` (object keys + array slots)
- Nested bases keep static siblings and remove only rewritten leaves

## Binding resolution

`Resolver` keeps a `style_cache` beside the `Literal` cache:

| API                                 | Role                                                        |
| ----------------------------------- | ----------------------------------------------------------- |
| `resolve_identifier_style_tree`     | Same-file binding → `expression_to_style_tree(init)`        |
| `resolve_raw_style_call_style_tree` | `.raw({…})` via StyleTree                                   |
| Folder arms                         | `Identifier`, raw `CallExpression`, member / optional-chain |

Literal encoding drops spans for `Conditional` and right-only logical values. Transform needs those spans, so do not
rehydrate `Conditional` as `Open` for same-file style bindings.

Cross-file imports resolve to `Literal`, then `literal_to_style_tree` converts `Conditional` to `Branches`. Encoding
keeps every arm; transform does not rewrite foreign conditions. Destructuring reads `StyleTree` entries, and
spread-merged keys fall back to `Literal`.

## Attach points

| Surface                   | StyleTree                        | `data`               |
| ------------------------- | -------------------------------- | -------------------- |
| `css()` / pattern args    | `style_args`                     | StyleTree projection |
| JSX style props           | `style`                          | StyleTree projection |
| Vue/Svelte template attrs | `literal_to_style_tree` (static) | object entries       |

A missing StyleTree on a dynamic conditional is an extraction bug. Do not restore the source collectors.

## Transform contract (sole path)

1. Extraction builds a `StyleTree` for the style object (`style_args` or `style`).
2. Extraction projects `data` from that tree. Normal extraction consumes the tree; transform extraction borrows it. It
   does not run a parallel `Literal` fold when attaching a call or JSX node. Leaf folding inside the `StyleTree` folder
   may still use `expression_to_literal`.
3. Transform:
   - A tree with rewrite sites uses `lower_style_tree`. `Static` and `Expr` rewrite the site. `Bail` keeps the original
     site instead of rewriting only its static parts.
   - A tree without rewrite sites uses the static or mixed `classes_for_css_args` and analyze path. Top-level open props
     may become `cx(static, css({…}))`; open spreads keep the call unchanged.
   - Multi-argument CSS lowering wraps trees under ordered argument keys and resolves finite branch combinations before
     encoding all arguments together. Argument keys are sorted numerically at encoding because selecting a
     whole-argument branch may reinsert its key. Open values and combinations above 16 leaves retain runtime calls.
   - A missing tree uses the static path only.

With a dynamic left operand, `||` and `??` produce `OpenWithFallback { fallback: right }` when the right side folds.
Transform bails, while encode uses the right side for `data`. If the right side does not fold, the result is `Open`.
Unknown array slots also retain `Open` in the tree; projection emits `Null` for those slots to keep breakpoint arity
without letting transform silently drop runtime values.

## Dynamic values for tooling

Verbose extraction (`extract_verbose`, used by `inspect_file_source`) walks each style tree before projection and
records every open value as a `DynamicStyleValue { kind, path, span }`: `value` (`Open`), `fallback`
(`OpenWithFallback`), `property` (`StyleSpread::Open` with `kind: Property`), and `argument` (a whole `css()` or pattern
argument that doesn't fold). It runs before the "nothing to emit" early returns, so fully dynamic calls and JSX elements
are covered. Opaque spreads, unknown objects in spread position, recipe and token calls, recipe JSX, and JSX tags Panda
doesn't own (`!panda_owned && !emit_empty`) are skipped. Values dedupe by span. The build path doesn't collect them.

Framework template attributes (Vue, Svelte, Astro, and MDX markup) fold through `Literal`, not `StyleTree`, so they
report from that path's own result. A bound attribute whose final `Literal` is `None` is a `value`. Inline objects and
arrays report each member `object_to_literal` skips, using the same per-member `expression_to_literal` test. There is no
`fallback` kind there, because `tone || 'red'` drops the whole value in templates. The tag gate is the same as JSX.

## Resolved questions

- **Q1 (flipped):** `StyleTree` is the only IR for conditional transforms. The source-parsing collectors are removed.
- **Q2 (resolved):** Extraction builds one `StyleTree` for each style object and projects `data` from it.
  `OpenWithFallback` lets encoding use the right operand of `||` or `??` while transform still bails.
- **Q3 (resolved):** Same-file bindings use a StyleTree cache. Array slots and nested bases are first-class in
  `style_lower`.
- **Q4 (resolved):** Cross-file conditionals use `Branches`: encode every arm and do not rewrite foreign conditions.
  Call `data` comes only from StyleTree projection, with no `Literal` fallback at attachment.

## Extending StyleTree

1. Attach `StyleTree` during extraction. Do not parse the source again during transform.
2. Handle identifiers, `.raw`, and members in the folder and resolver, not in a project-specific path.
3. When adding a path or site kind, update `PathSeg`, `Site`, `collect_*`, and `apply_branch` together.
4. Keep encoding in the shared StyleTree projection reducers.

## Related

- [literal-evaluator](./literal-evaluator.md) — fold rules for `Literal` / non-style contexts
- [cross-file-resolution](./cross-file-resolution.md) — why StyleTree is not cached across files
- [transformer/README](./transformer/README.md) — transform planning
- [extraction-pipeline](./extraction-pipeline.md)
