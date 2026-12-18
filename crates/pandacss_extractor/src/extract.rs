//! Combined single-parse entrypoint: one Oxc parse feeds import scanning,
//! import-map matching, and both the call and JSX collectors, sharing a single
//! [`Resolver`]. [`extract`] returns the lean production result; `extract_debug`
//! additionally surfaces raw + matched imports for tooling/parity tests.

use crate::calls::{collect_calls_verbose, collect_calls_with_token_refs};
use crate::jsx::{collect_jsx, collect_jsx_verbose};
use std::cell::RefCell;

use crate::dynamic_values::DynamicStyleValue;
use crate::scope::{
    PatternRawTransformCell, PatternRawTransformFn, RecipeRawResolveCell, RecipeRawResolveFn,
    Resolver,
};
use crate::source_refs::{StyleSourceOwner, StyleSourceRef};
use crate::style_blocks::StyleBlock;
use crate::{
    CrossFileSession, Diagnostic, ExportInfo, ExtractedCall, ExtractedJsx, ExtractorConfig,
    ImportRecord, Literal, MatchCategory, MatchedImport, Span, VisitorContext, collect_imports,
    match_import_records_resolved,
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{Comment, Program};
use oxc_ast_visit::{Visit as _, VisitMut as _};
use oxc_parser::Parser;
use rustc_hash::FxHashSet;
use serde::Serialize;

/// A static call on an inline `cva`/`sva` exported from another file, for the transform to fold.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedRecipeFold {
    pub object_literal_context: crate::ObjectLiteralContext,
    pub span: Span,
    pub kind: ImportedRecipeFoldKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImportedRecipeFoldKind {
    /// `imported.raw(props)`, already resolved to its styles.
    Raw(Literal),
    /// `imported(props)`, which the transform resolves to classes.
    Call {
        /// `"cva"` or `"sva"`.
        factory: String,
        definition: Literal,
        props: Literal,
    },
}

/// A resolved `token()` / `token.var()` call site: the referenced token path and
/// its span. Token-call resolution lowers the call to its value/var, erasing the
/// path, so it is captured at resolution time for on-demand tooling (`usages`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TokenRef {
    pub path: String,
    pub span: Span,
    #[serde(default)]
    pub needs_css_var: bool,
    /// `true` when the call was `token.var(...)` rather than `token(...)`.
    #[serde(default)]
    pub is_var: bool,
    /// Resolved value the source transform inlines; `None` keeps the runtime call.
    #[serde(skip)]
    pub value: Option<String>,
}

/// One imported local binding and every Oxc-resolved reference to it.
///
/// This is transform-only IR. It stays off the serialized extraction result so
/// import cleanup can use symbol identity without adding binding payload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportBindingFacts {
    pub local: String,
    pub references: Vec<Span>,
}

/// Module facts retained from the extractor's original Oxc parse.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleFacts {
    pub imports: Vec<ImportRecord>,
    pub import_bindings: Vec<ImportBindingFacts>,
    /// Local bindings initialized from a collected Panda call site.
    /// Populated only by [`extract_transform`].
    pub local_call_bindings: Vec<crate::LocalCallBinding>,
    /// Safe helper-import insertion point after a hashbang/directive prologue.
    pub after_directives: u32,
    pub needs_frontmatter: bool,
    /// Whether `import_bindings` came from an Oxc semantic pass.
    pub symbols_resolved: bool,
}

/// A module read while folding an imported value; `source_hash` is `None` when unreadable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossFileDependency {
    pub path: String,
    pub source_hash: Option<u64>,
}

/// A cross-file import that did not resolve during extraction.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UnresolvedCrossFileDependency {
    pub from_file: String,
    pub specifier: String,
}

/// Lean extraction result for the production hot path — strips `imports`
/// and `matched` so callers don't pay serialization cost for fields they
/// don't use.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractUsage {
    pub calls: Vec<ExtractedCall>,
    pub jsx: Vec<ExtractedJsx>,
    pub diagnostics: Vec<Diagnostic>,
    /// `token()` call sites, captured for on-demand tooling. Not serialized —
    /// it never crosses the binding boundary and stays off the hot path's wire.
    #[serde(skip)]
    pub token_refs: Vec<TokenRef>,
    /// Top-level export facts — drives the build-info `exports` map. Off the
    /// wire (consumed project-side only).
    #[serde(skip)]
    pub exports: ExportInfo,
    /// Cross-file modules read to fold imported values, including nested
    /// re-export / imported-alias modules. Project-side only.
    #[serde(skip)]
    pub dependencies: Vec<CrossFileDependency>,
    /// Failed cross-file resolutions to retry after the filesystem changes.
    #[serde(skip)]
    pub unresolved_dependencies: Vec<UnresolvedCrossFileDependency>,
    /// Original-parse module and symbol facts used by source transforms.
    #[serde(skip)]
    pub module: ModuleFacts,
    /// Static calls on recipes imported from another file.
    #[serde(skip)]
    pub imported_recipe_folds: Vec<ImportedRecipeFold>,
}

impl ExtractUsage {
    #[must_use]
    pub fn dependency_paths(&self) -> Vec<String> {
        self.dependencies
            .iter()
            .map(|dep| dep.path.clone())
            .collect()
    }
}

/// Verbose extraction result for on-demand tooling. Includes the same core
/// usage data as [`ExtractUsage`] plus source refs that are intentionally kept
/// off the production hot path.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractVerboseResult {
    pub calls: Vec<ExtractedCall>,
    pub jsx: Vec<ExtractedJsx>,
    pub diagnostics: Vec<Diagnostic>,
    pub token_refs: Vec<TokenRef>,
    pub style_source_refs: Vec<StyleSourceRef>,
    pub style_blocks: Vec<StyleBlock>,
    pub dynamic_style_values: Vec<DynamicStyleValue>,
    #[serde(skip)]
    pub exports: ExportInfo,
}

#[derive(Default)]
pub(crate) struct VerboseFacts {
    pub(crate) style_source_refs: Vec<StyleSourceRef>,
    pub(crate) style_blocks: Vec<StyleBlock>,
    pub(crate) dynamic_style_values: Vec<DynamicStyleValue>,
    pub(crate) raw_call_spans: Vec<crate::Span>,
}

impl VerboseFacts {
    fn append(&mut self, mut other: Self) {
        self.style_source_refs.append(&mut other.style_source_refs);
        self.style_blocks.append(&mut other.style_blocks);
        self.dynamic_style_values
            .append(&mut other.dynamic_style_values);
        self.raw_call_spans.append(&mut other.raw_call_spans);
    }
}

/// Kitchen-sink extraction result — includes raw imports and matched
/// imports for tooling / parity-compare flows.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractDebugResult {
    pub imports: Vec<ImportRecord>,
    pub matched: Vec<MatchedImport>,
    pub calls: Vec<ExtractedCall>,
    pub jsx: Vec<ExtractedJsx>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Single-parse, single-pass extract.
///
/// # Parse-error contract
///
/// Oxc recovers from parse errors and emits a partial AST; visitors run
/// on whatever it produces, so the result may carry extractions *and* a
/// non-empty `diagnostics` list at the same time. **`diagnostics` is the
/// authoritative signal** — callers needing strict correctness should
/// check `diagnostics.is_empty()` before trusting `calls` / `jsx`.
#[must_use]
pub fn extract(source: &str, path: &str, config: &ExtractorConfig) -> ExtractUsage {
    let _span =
        tracing::trace_span!(target: "extract", "extract", path = path, source_len = source.len())
            .entered();
    let session = cross_file_session(config);
    let outcome = run_extract(
        source,
        path,
        config,
        RunExtractOptions {
            cross_file: session.as_ref(),
            ..RunExtractOptions::default()
        },
    );
    extract_usage(outcome)
}

/// Extract within an existing cross-file analysis session.
///
/// Reusing a session across project files validates each imported module once
/// and gives every file a consistent view of its analyzed exports.
#[must_use]
pub fn extract_in_session(
    source: &str,
    path: &str,
    config: &ExtractorConfig,
    session: &CrossFileSession,
) -> ExtractUsage {
    let outcome = run_extract(
        source,
        path,
        config,
        RunExtractOptions {
            cross_file: Some(session),
            ..RunExtractOptions::default()
        },
    );
    extract_usage(outcome)
}

/// Extract source while retaining the Oxc facts required by source transforms.
#[must_use]
pub fn extract_transform(source: &str, path: &str, config: &ExtractorConfig) -> ExtractUsage {
    let _span = tracing::trace_span!(
        target: "extract",
        "extract_transform",
        path = path,
        source_len = source.len()
    )
    .entered();
    let session = cross_file_session(config);
    let outcome = run_extract(
        source,
        path,
        config,
        RunExtractOptions {
            cross_file: session.as_ref(),
            retain_transform_facts: true,
            skip_client_scripts: true,
            ..RunExtractOptions::default()
        },
    );
    extract_usage(outcome)
}

/// [`extract_transform`] plus the project-supplied `.raw(...)` resolvers, so
/// `pattern.raw(props)` and `imported.raw(props)` fold to their styles.
pub fn extract_transform_with_raw_resolvers<P, R>(
    source: &str,
    path: &str,
    config: &ExtractorConfig,
    pattern_transform: &mut P,
    recipe_resolve: &mut R,
) -> ExtractUsage
where
    P: FnMut(&str, &Literal) -> Result<Option<Literal>, Diagnostic>,
    R: FnMut(&str, &Literal, &Literal) -> Option<Literal>,
{
    let _span = tracing::trace_span!(
        target: "extract",
        "extract_transform",
        path = path,
        source_len = source.len()
    )
    .entered();
    let pattern_erased: &mut PatternRawTransformFn<'_> = pattern_transform;
    let pattern_cell = RefCell::new(pattern_erased);
    let recipe_erased: &mut RecipeRawResolveFn<'_> = recipe_resolve;
    let recipe_cell: RecipeRawResolveCell<'_> = RefCell::new(recipe_erased);
    let session = cross_file_session(config);
    let outcome = run_extract(
        source,
        path,
        config,
        RunExtractOptions {
            cross_file: session.as_ref(),
            pattern_raw_transform: Some(&pattern_cell),
            recipe_raw_resolve: Some(&recipe_cell),
            retain_transform_facts: true,
            skip_client_scripts: true,
            ..RunExtractOptions::default()
        },
    );
    extract_usage(outcome)
}

fn extract_usage(outcome: ExtractResult) -> ExtractUsage {
    ExtractUsage {
        calls: outcome.calls,
        jsx: outcome.jsx,
        diagnostics: outcome.diagnostics,
        token_refs: outcome.token_refs,
        exports: outcome.exports,
        dependencies: outcome.dependencies,
        unresolved_dependencies: outcome.unresolved_dependencies,
        module: outcome.module,
        imported_recipe_folds: outcome.imported_recipe_folds,
    }
}

/// [`extract`] plus the project-supplied hooks that resolve `.raw(...)` calls:
/// the pattern transform, and the resolver for imported inline `cva`/`sva`
/// recipes. Both need config the extractor doesn't own.
pub fn extract_with_raw_resolvers<P, R>(
    source: &str,
    path: &str,
    config: &ExtractorConfig,
    pattern_transform: Option<&mut P>,
    recipe_resolve: &mut R,
) -> ExtractUsage
where
    P: FnMut(&str, &Literal) -> Result<Option<Literal>, Diagnostic>,
    R: FnMut(&str, &Literal, &Literal) -> Option<Literal>,
{
    let session = cross_file_session(config);
    extract_with_raw_resolvers_in_session(
        source,
        path,
        config,
        session.as_ref(),
        pattern_transform,
        recipe_resolve,
    )
}

/// [`extract_with_raw_resolvers`] within a shared cross-file analysis session.
pub fn extract_with_raw_resolvers_in_session<P, R>(
    source: &str,
    path: &str,
    config: &ExtractorConfig,
    session: Option<&CrossFileSession>,
    pattern_transform: Option<&mut P>,
    recipe_resolve: &mut R,
) -> ExtractUsage
where
    P: FnMut(&str, &Literal) -> Result<Option<Literal>, Diagnostic>,
    R: FnMut(&str, &Literal, &Literal) -> Option<Literal>,
{
    let has_pattern_transform = pattern_transform.is_some();
    let _span = tracing::trace_span!(
        target: "extract",
        "extract",
        path = path,
        source_len = source.len(),
        pattern_raw_transform = has_pattern_transform
    )
    .entered();
    let pattern_cell = pattern_transform.map(|transform| {
        let erased: &mut PatternRawTransformFn<'_> = transform;
        RefCell::new(erased)
    });
    let recipe_erased: &mut RecipeRawResolveFn<'_> = recipe_resolve;
    let recipe_cell: RecipeRawResolveCell<'_> = RefCell::new(recipe_erased);
    let outcome = run_extract(
        source,
        path,
        config,
        RunExtractOptions {
            cross_file: session,
            pattern_raw_transform: pattern_cell.as_ref(),
            recipe_raw_resolve: Some(&recipe_cell),
            ..RunExtractOptions::default()
        },
    );
    extract_usage(outcome)
}

#[must_use]
pub fn extract_debug(source: &str, path: &str, config: &ExtractorConfig) -> ExtractDebugResult {
    let _span = tracing::trace_span!(target: "extract", "extract_debug", path = path, source_len = source.len())
        .entered();
    let session = cross_file_session(config);
    let outcome = run_extract(
        source,
        path,
        config,
        RunExtractOptions {
            cross_file: session.as_ref(),
            retain_transform_facts: true,
            ..RunExtractOptions::default()
        },
    );
    ExtractDebugResult {
        imports: outcome.module.imports,
        matched: outcome.matched,
        calls: outcome.calls,
        jsx: outcome.jsx,
        diagnostics: outcome.diagnostics,
    }
}

#[must_use]
pub fn extract_verbose(source: &str, path: &str, config: &ExtractorConfig) -> ExtractVerboseResult {
    let _span = tracing::trace_span!(
        target: "extract",
        "extract_verbose",
        path = path,
        source_len = source.len()
    )
    .entered();
    let session = cross_file_session(config);
    let outcome = run_extract(
        source,
        path,
        config,
        RunExtractOptions {
            cross_file: session.as_ref(),
            verbose: true,
            ..RunExtractOptions::default()
        },
    );
    ExtractVerboseResult {
        calls: outcome.calls,
        jsx: outcome.jsx,
        diagnostics: outcome.diagnostics,
        token_refs: outcome.token_refs,
        style_source_refs: outcome.verbose.style_source_refs,
        style_blocks: outcome.verbose.style_blocks,
        dynamic_style_values: outcome.verbose.dynamic_style_values,
        exports: outcome.exports,
    }
}

/// Everything the extraction pipeline produces. Public entrypoints project
/// this into their narrower result shape — the work is shared.
struct ExtractResult {
    module: ModuleFacts,
    matched: Vec<MatchedImport>,
    calls: Vec<ExtractedCall>,
    jsx: Vec<ExtractedJsx>,
    diagnostics: Vec<Diagnostic>,
    token_refs: Vec<TokenRef>,
    verbose: VerboseFacts,
    exports: ExportInfo,
    dependencies: Vec<CrossFileDependency>,
    unresolved_dependencies: Vec<UnresolvedCrossFileDependency>,
    imported_recipe_folds: Vec<ImportedRecipeFold>,
}

fn match_file_imports(
    config: &ExtractorConfig,
    path: &str,
    imports: &[ImportRecord],
    session: Option<&CrossFileSession>,
) -> Vec<MatchedImport> {
    let file_path = std::path::Path::new(path);
    match_import_records_resolved(imports, &config.matchers, |specifier| {
        session
            .and_then(|session| session.resolve_path(file_path, specifier))
            .or_else(|| {
                config
                    .cross_file
                    .as_ref()
                    .and_then(|resolver| resolver.resolve_path(file_path, specifier))
            })
            .map(|resolved| resolved.to_string_lossy().into_owned())
    })
}

fn cross_file_session(config: &ExtractorConfig) -> Option<CrossFileSession> {
    config
        .cross_file
        .as_ref()
        .map(crate::CrossFileResolver::session)
}

#[derive(Clone, Copy, Default)]
struct RunExtractOptions<'session, 'callback> {
    cross_file: Option<&'session CrossFileSession>,
    pattern_raw_transform: Option<&'callback PatternRawTransformCell<'callback>>,
    recipe_raw_resolve: Option<&'callback RecipeRawResolveCell<'callback>>,
    verbose: bool,
    retain_transform_facts: bool,
    /// The transform never rewrites client `<script>` bodies, so it skips them.
    skip_client_scripts: bool,
}

fn run_extract(
    source: &str,
    path: &str,
    config: &ExtractorConfig,
    options: RunExtractOptions<'_, '_>,
) -> ExtractResult {
    let adapted = crate::adapter::AdaptedSource::new(source, path);
    let mut result = run_extract_adapted(source, &adapted, path, config, options);
    if !options.skip_client_scripts && !adapted.astro_scripts.is_empty() {
        extract_astro_scripts(
            source,
            &adapted.astro_scripts,
            path,
            config,
            options,
            &mut result,
        );
        result.calls.sort_by_key(|call| call.span.start);
        let owners = result
            .verbose
            .style_source_refs
            .iter_mut()
            .map(|source_ref| &mut source_ref.owner)
            .chain(
                result
                    .verbose
                    .style_blocks
                    .iter_mut()
                    .map(|block| &mut block.owner),
            );

        for owner in owners {
            reindex_call_owner(owner, &result.calls);
        }
        result.token_refs = dedupe_token_refs(std::mem::take(&mut result.token_refs));
    }
    crate::dynamic_values::dedupe(
        &mut result.verbose.dynamic_style_values,
        &result.verbose.raw_call_spans,
    );
    result
}

/// Each client script is parsed as its own module, with spans restored to file offsets.
fn extract_astro_scripts(
    source: &str,
    scripts: &[std::ops::Range<u32>],
    path: &str,
    config: &ExtractorConfig,
    options: RunExtractOptions<'_, '_>,
    result: &mut ExtractResult,
) {
    let line_index = crate::LineIndex::new(source);
    for script in scripts {
        let text = &source[script.start as usize..script.end as usize];
        // Panda calls need an import declaration to match.
        if !text.contains("import") {
            continue;
        }
        extract_astro_script(source, script, &line_index, path, config, options, result);
    }
}

struct OffsetSpans(u32);

impl oxc_ast_visit::VisitMut<'_> for OffsetSpans {
    fn visit_span(&mut self, span: &mut oxc_span::Span) {
        span.start += self.0;
        span.end += self.0;
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "script range preserves original-file coordinates"
)]
fn extract_astro_script(
    source: &str,
    range: &std::ops::Range<u32>,
    line_index: &crate::LineIndex<'_>,
    path: &str,
    config: &ExtractorConfig,
    options: RunExtractOptions<'_, '_>,
    result: &mut ExtractResult,
) {
    let allocator = Allocator::default();
    let text = &source[range.start as usize..range.end as usize];
    let mut parser_return = Parser::new(
        &allocator,
        text,
        oxc_span::SourceType::ts().with_module(true),
    )
    .parse();
    let limit = range.end - range.start;
    let mut diagnostics = crate::collect_parser_diagnostics(&parser_return.errors, text, limit);
    for diagnostic in &mut diagnostics {
        if let Some(span) = &mut diagnostic.span {
            span.start += range.start;
            span.end += range.start;
            diagnostic.location = Some(line_index.locate_range(span.start, span.end));
        }
    }
    result.diagnostics.extend(diagnostics);
    // Parse only the script, then restore file coordinates before semantic analysis.
    OffsetSpans(range.start).visit_program(&mut parser_return.program);
    for comment in &mut parser_return.program.comments {
        comment.span.start += range.start;
        comment.span.end += range.start;
        comment.attached_to += range.start;
    }
    parser_return.program.source_text = source;
    let imports = collect_imports(&parser_return.program);
    let matched = match_file_imports(config, path, &imports, options.cross_file);
    if !should_collect_calls(&matched, config) {
        return;
    }
    let cross_file_context = options
        .cross_file
        .map(crate::cross_file::CrossFileContext::new);
    let resolver = Resolver::build(crate::scope::ResolverBuildInput {
        program: &parser_return.program,
        matched: &matched,
        matchers: Some(&config.matchers),
        tokens: config.token_dictionary.as_deref(),
        prefix: config.class_name_prefix.as_str(),
        cross_file: cross_file_context.as_ref(),
        source_path: Some(std::path::PathBuf::from(path)),
        line_index: Some(line_index),
        pattern_raw_transform: options.pattern_raw_transform,
        recipe_raw_resolve: options.recipe_raw_resolve,
    });
    let ctx = VisitorContext::new(&matched, config)
        .with_resolver(&resolver)
        .with_imports(&imports);
    let (calls, diagnostics, token_refs, verbose) = if options.verbose {
        collect_calls_verbose(&parser_return.program, &ctx, line_index)
    } else {
        let (calls, diagnostics, token_refs) =
            collect_calls_with_token_refs(&parser_return.program, &ctx, line_index, false);
        (calls, diagnostics, token_refs, VerboseFacts::default())
    };
    result.calls.extend(calls);
    result.diagnostics.extend(diagnostics);
    result.diagnostics.extend(resolver.take_diagnostics());
    result.token_refs.extend(token_refs);
    result.token_refs.extend(resolver.take_token_refs());
    result.verbose.append(verbose);
    for dependency in resolver.take_cross_file_deps() {
        if !result.dependencies.contains(&dependency) {
            result.dependencies.push(dependency);
        }
    }
    for dependency in resolver.take_unresolved_cross_file_deps() {
        if !result.unresolved_dependencies.contains(&dependency) {
            result.unresolved_dependencies.push(dependency);
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "single-parse pipeline stays readable as one ordered function; splitting would scatter the per-stage span+record pairs across helpers"
)]
fn run_extract_adapted(
    source: &str,
    adapted: &crate::adapter::AdaptedSource<'_>,
    path: &str,
    config: &ExtractorConfig,
    options: RunExtractOptions<'_, '_>,
) -> ExtractResult {
    let RunExtractOptions {
        cross_file,
        pattern_raw_transform,
        recipe_raw_resolve,
        verbose,
        retain_transform_facts,
        skip_client_scripts: _,
    } = options;
    let allocator = Allocator::default();
    let raw_source = source;
    let source = adapted.code.as_ref();
    let parser_return = {
        let _span = tracing::trace_span!("oxc_parse", path = path).entered();
        Parser::new(&allocator, source, adapted.source_type(path))
            .with_options(adapted.parse_options())
            .parse()
    };
    let mut diagnostics = adapted.parse_diagnostics(&parser_return.errors);
    let imports = {
        let span = tracing::trace_span!(target: "extract", "scan_imports", import_count = tracing::field::Empty);
        let _entered = span.enter();
        let imports = collect_imports(&parser_return.program);
        span.record("import_count", imports.len());
        imports
    };
    let (after_directives, needs_frontmatter) =
        adapted.astro_insertion(module_after_directives(&parser_return.program, source));
    let matched = {
        let span = tracing::trace_span!(target: "extract", "match_imports", matched_count = tracing::field::Empty);
        let _entered = span.enter();
        let matched = match_file_imports(config, path, &imports, cross_file);
        span.record("matched_count", matched.len());
        matched
    };

    // Export surface is collected from the same parse — no second AST walk.
    let exports = {
        let span = tracing::trace_span!(target: "extract", "scan_exports", export_count = tracing::field::Empty);
        let _entered = span.enter();
        let exports = crate::collect_export_info(&parser_return.program);
        span.record(
            "export_count",
            exports.local.len() + exports.re_exports.len() + exports.export_all.len(),
        );
        exports
    };

    // A file with no Panda imports can still consume one: `button(...)` or
    // `button.raw(...)` on a recipe imported from another module, which folds to
    // classes or styles here. Only relevant when the project supplied a recipe
    // resolver.
    let would_skip = should_skip_extraction(&matched, config);
    let collects_calls = should_collect_calls(&matched, config);
    // Checked whenever calls wouldn't be collected anyway, including JSX projects,
    // which never skip extraction but only collect calls for files importing Panda.
    let consumes_imported_recipe = !collects_calls
        && recipe_raw_resolve.is_some()
        && calls_an_imported_binding(&parser_return.program, &imports);

    if would_skip && !consumes_imported_recipe {
        let module = if retain_transform_facts {
            ModuleFacts {
                imports,
                import_bindings: Vec::new(),
                local_call_bindings: Vec::new(),
                after_directives,
                needs_frontmatter,
                symbols_resolved: false,
            }
        } else {
            ModuleFacts::default()
        };
        return ExtractResult {
            module,
            matched,
            calls: Vec::new(),
            jsx: Vec::new(),
            diagnostics,
            token_refs: Vec::new(),
            verbose: VerboseFacts::default(),
            exports,
            dependencies: Vec::new(),
            unresolved_dependencies: Vec::new(),
            imported_recipe_folds: Vec::new(),
        };
    }

    let line_index = crate::LineIndex::new(source);
    let cross_file_context = cross_file.map(crate::cross_file::CrossFileContext::new);
    let resolver = {
        let _span = tracing::trace_span!(target: "parse", "resolve_scopes", path = path).entered();
        Resolver::build(crate::scope::ResolverBuildInput {
            program: &parser_return.program,
            matched: &matched,
            matchers: Some(&config.matchers),
            tokens: config.token_dictionary.as_deref(),
            prefix: config.class_name_prefix.as_str(),
            cross_file: cross_file_context.as_ref(),
            source_path: Some(std::path::PathBuf::from(path)),
            line_index: Some(&line_index),
            pattern_raw_transform,
            recipe_raw_resolve,
        })
    };
    let ctx = VisitorContext::new(&matched, config)
        .with_resolver(&resolver)
        .with_imports(&imports);

    let (calls, call_diagnostics, mut token_refs, mut verbose_facts) = if consumes_imported_recipe
        || collects_calls
    {
        let span = tracing::trace_span!(target: "extract", "extract_calls", call_count = tracing::field::Empty);
        let _entered = span.enter();
        let result = if verbose {
            collect_calls_verbose(&parser_return.program, &ctx, &line_index)
        } else {
            let (calls, diagnostics, token_refs) = collect_calls_with_token_refs(
                &parser_return.program,
                &ctx,
                &line_index,
                retain_transform_facts,
            );
            (calls, diagnostics, token_refs, VerboseFacts::default())
        };
        span.record("call_count", result.0.len());
        result
    } else {
        (Vec::new(), Vec::new(), Vec::new(), VerboseFacts::default())
    };

    let mut jsx = if should_collect_jsx(config) {
        let span = tracing::trace_span!(target: "extract", "extract_jsx", jsx_count = tracing::field::Empty);
        let _entered = span.enter();
        let jsx = if verbose {
            let (jsx, facts) = collect_jsx_verbose(&parser_return.program, &ctx);
            verbose_facts.append(facts);
            jsx
        } else {
            collect_jsx(&parser_return.program, &ctx, retain_transform_facts)
        };
        span.record("jsx_count", jsx.len());
        jsx
    } else {
        Vec::new()
    };
    if should_collect_jsx(config) {
        let span = tracing::trace_span!(
            target: "extract",
            "extract_templates",
            template_count = tracing::field::Empty
        );
        let _entered = span.enter();
        let templates = crate::template_styles::collect_template_styles(
            raw_source,
            adapted,
            path,
            &matched,
            config,
            &parser_return.program,
            &resolver,
            retain_transform_facts,
            verbose.then_some(&mut verbose_facts),
            jsx.len(),
        );
        span.record("template_count", templates.len());
        jsx.extend(templates);
    }

    diagnostics.extend(call_diagnostics);
    diagnostics.extend(resolver.take_diagnostics());
    token_refs.extend(resolver.take_token_refs());
    let token_refs = dedupe_token_refs(token_refs);
    let dependencies = resolver.take_cross_file_deps();
    let unresolved_dependencies = resolver.take_unresolved_cross_file_deps();
    let imported_recipe_folds = resolver.take_imported_recipe_folds();
    let module = if retain_transform_facts {
        let local_call_bindings = if calls.is_empty() {
            Vec::new()
        } else {
            let init_spans = calls.iter().map(|call| call.span).collect();
            crate::local_bindings::collect_local_call_bindings(
                &parser_return.program,
                resolver.semantic(),
                &init_spans,
            )
        };
        ModuleFacts {
            import_bindings: resolver.import_binding_facts(&imports),
            imports,
            local_call_bindings,
            after_directives,
            needs_frontmatter,
            symbols_resolved: true,
        }
    } else {
        ModuleFacts::default()
    };

    ExtractResult {
        module,
        matched,
        calls,
        jsx,
        diagnostics,
        token_refs,
        verbose: verbose_facts,
        exports,
        dependencies,
        unresolved_dependencies,
        imported_recipe_folds,
    }
}

/// Parse only module layout and import-reference facts.
///
/// Source transforms normally receive these facts through [`ExtractUsage`].
/// This entrypoint supports standalone helper-import synchronization without
/// routing through the full Panda extraction pipeline.
#[must_use]
pub fn analyze_module(source: &str, path: &str) -> ModuleFacts {
    let allocator = Allocator::default();
    let adapted = crate::adapter::AdaptedSource::new(source, path);
    let source = adapted.code.as_ref();
    let parser_return = Parser::new(&allocator, source, adapted.source_type(path))
        .with_options(adapted.parse_options())
        .parse();
    let imports = collect_imports(&parser_return.program);
    let (after_directives, needs_frontmatter) =
        adapted.astro_insertion(module_after_directives(&parser_return.program, source));
    let matched = Vec::new();
    let resolver = Resolver::build(crate::scope::ResolverBuildInput {
        program: &parser_return.program,
        matched: &matched,
        matchers: None,
        tokens: None,
        prefix: "",
        cross_file: None,
        source_path: None,
        line_index: None,
        pattern_raw_transform: None,
        recipe_raw_resolve: None,
    });
    let import_bindings = resolver.import_binding_facts(&imports);
    ModuleFacts {
        imports,
        import_bindings,
        local_call_bindings: Vec::new(),
        after_directives,
        needs_frontmatter,
        symbols_resolved: true,
    }
}

fn module_after_directives(program: &Program<'_>, source: &str) -> u32 {
    if let Some(directive) = program.directives.last() {
        return after_statement_line(directive.span.end, &program.comments, source);
    }
    if let Some(hashbang) = &program.hashbang {
        return after_line_terminator(hashbang.span.end, source);
    }
    0
}

fn after_statement_line(start: u32, comments: &[Comment], source: &str) -> u32 {
    let mut cursor = usize::try_from(start)
        .unwrap_or(source.len())
        .min(source.len());

    loop {
        cursor = skip_horizontal_whitespace(source, cursor);
        let Some(comment) = comments
            .iter()
            .find(|comment| usize::try_from(comment.span.start).ok() == Some(cursor))
        else {
            break;
        };
        cursor = usize::try_from(comment.span.end)
            .unwrap_or(source.len())
            .min(source.len());
    }

    after_line_terminator(u32::try_from(cursor).unwrap_or(start), source)
}

fn skip_horizontal_whitespace(source: &str, mut cursor: usize) -> usize {
    while let Some(ch) = source.get(cursor..).and_then(|rest| rest.chars().next()) {
        if !matches!(ch, ' ' | '\t') {
            break;
        }
        cursor += ch.len_utf8();
    }
    cursor
}

fn after_line_terminator(start: u32, source: &str) -> u32 {
    let cursor = usize::try_from(start)
        .unwrap_or(source.len())
        .min(source.len());
    let rest = source.get(cursor..).unwrap_or_default();
    let end = if rest.starts_with("\r\n") {
        cursor + 2
    } else if rest.starts_with(['\n', '\r']) {
        cursor + 1
    } else {
        cursor
    };
    u32::try_from(end).unwrap_or(start)
}

/// True when the file calls `.raw(...)` on a binding it imported.
///
/// Deliberately syntactic: no resolution, no filesystem. A false positive
/// costs one file's extraction, which then finds nothing.
fn calls_an_imported_binding(program: &Program<'_>, imports: &[ImportRecord]) -> bool {
    let locals: FxHashSet<&str> = imports
        .iter()
        .filter(|record| !record.type_only)
        .flat_map(|record| record.specifiers.iter())
        .filter(|specifier| !specifier.type_only)
        .map(|specifier| specifier.local.as_str())
        .collect();
    if locals.is_empty() {
        return false;
    }

    let mut finder = ImportedRawCallFinder {
        locals: &locals,
        found: false,
    };
    finder.visit_program(program);
    finder.found
}

struct ImportedRawCallFinder<'a> {
    locals: &'a FxHashSet<&'a str>,
    found: bool,
}

impl<'a> oxc_ast_visit::Visit<'a> for ImportedRawCallFinder<'_> {
    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        if !self.found {
            let callee = match call.callee.get_inner_expression() {
                oxc_ast::ast::Expression::StaticMemberExpression(member)
                    if member.property.name == "raw" =>
                {
                    member.object.get_inner_expression()
                }
                callee => callee,
            };
            if let oxc_ast::ast::Expression::Identifier(object) = callee
                && self.locals.contains(object.name.as_str())
            {
                self.found = true;
            }
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }
}

fn should_collect_calls(matched: &[MatchedImport], config: &ExtractorConfig) -> bool {
    matched
        .iter()
        .any(|import| import.category != MatchCategory::Jsx || config.has_jsx_framework)
}

fn should_skip_extraction(matched: &[MatchedImport], config: &ExtractorConfig) -> bool {
    !should_collect_calls(matched, config) && !should_collect_jsx(config)
}

fn should_collect_jsx(config: &ExtractorConfig) -> bool {
    config.has_jsx_framework
}

fn dedupe_token_refs(token_refs: Vec<TokenRef>) -> Vec<TokenRef> {
    let mut deduped = Vec::with_capacity(token_refs.len());
    for token_ref in token_refs {
        if !deduped.iter().any(|existing: &TokenRef| {
            existing.path == token_ref.path
                && existing.span == token_ref.span
                && existing.needs_css_var == token_ref.needs_css_var
        }) {
            deduped.push(token_ref);
        }
    }
    deduped
}

fn reindex_call_owner(owner: &mut StyleSourceOwner, calls: &[ExtractedCall]) {
    if owner.kind != crate::source_refs::StyleSourceOwnerKind::Call {
        return;
    }

    if let Ok(index) = calls.binary_search_by_key(&owner.span.start, |call| call.span.start) {
        owner.index = u32::try_from(index).unwrap_or(u32::MAX);
    }
}
