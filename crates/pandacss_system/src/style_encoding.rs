use pandacss_encoder::{
    Atom, ConditionMatcher, Encoder, NestedProperty, compare_atoms_by_emit_order,
};
use pandacss_extractor::{ExtractedJsx, JsxKind};
use pandacss_literal::Literal;
use pandacss_recipes::{Recipe, SlotRecipe, VariantGroup};
use pandacss_shared::Diagnostic;
use pandacss_shared::css_properties::is_css_property;
use pandacss_utility::{ShorthandPolicy, StyleNormalizer};

use crate::{
    PatternStyles, PatternTransformFn, ProjectConditionMatcher, System, literal_entries,
    merge_style_entry, merge_style_props,
};

impl System {
    /// Describe a style path that cannot be encoded with the runtime's class names.
    #[must_use]
    pub fn nested_property_message(&self, nested: &NestedProperty) -> String {
        let NestedProperty { key, nested, path } = nested;
        let condition = format!("_{key}");
        let fix = if self.conditions.is_condition(&condition) {
            format!("`{condition}`")
        } else if matches!(&**key, "has" | "is" | "not" | "where") {
            let leaf = path.rsplit('.').next() == Some(&**nested);
            let argument = if leaf { "…" } else { nested };
            format!("`'&:{key}({argument})'`")
        } else {
            format!("a condition or a selector like `'& {key}'`")
        };
        format!(
            "`{key}` in `{path}` is not a condition or selector, so it is emitted as a CSS property and the styles under it never apply. Use {fix} instead."
        )
    }

    fn process_atomic(
        &self,
        encoder: &mut Encoder<ProjectConditionMatcher>,
        style: &Literal,
        policy: ShorthandPolicy,
    ) {
        let _span = tracing::trace_span!(target: "encode", "encode_style").entered();
        let normalizer = StyleNormalizer::new(self.utility.as_ref(), &self.breakpoints, policy);
        encoder.process_atomic_with(style, &normalizer);
    }

    /// Normalizes inline `cva`/`sva` styles like `css()`, so a shorthand key
    /// reaches its canonical form before the (canonically-keyed) transform runs.
    #[doc(hidden)]
    pub fn process_recipe_atoms(
        &self,
        encoder: &mut Encoder<ProjectConditionMatcher>,
        recipe: &Recipe,
    ) {
        for style in recipe.atomic_styles() {
            self.process_style_props(encoder, style, ShorthandPolicy::UserFacing);
        }
    }

    /// Slot-recipe counterpart to [`Self::process_recipe_atoms`].
    #[doc(hidden)]
    pub fn process_slot_recipe_atoms(
        &self,
        encoder: &mut Encoder<ProjectConditionMatcher>,
        recipe: &SlotRecipe,
    ) {
        for (_slot, styles) in recipe.atomic_styles_per_slot() {
            for style in styles {
                self.process_style_props(encoder, style, ShorthandPolicy::UserFacing);
            }
        }
    }

    /// One `css()` arg. Here an array is a merge-list, not a responsive array,
    /// and a conditional could resolve to either branch — so recurse into both,
    /// treating each element/branch as its own arg. Only style objects reach
    /// `process_atomic`, which still expands value-level conditionals.
    #[doc(hidden)]
    pub fn process_css_arg(&self, encoder: &mut Encoder<ProjectConditionMatcher>, arg: &Literal) {
        match arg {
            Literal::Array(items) | Literal::Conditional(items) => {
                for item in items {
                    if !matches!(item, Literal::Null | Literal::Bool(false)) {
                        self.process_css_arg(encoder, item);
                    }
                }
            }
            _ => self.process_atomic(encoder, arg, ShorthandPolicy::UserFacing),
        }
    }

    /// Encode valid style props from `styled` defaults after recipe variant selection.
    #[doc(hidden)]
    pub fn process_default_prop_styles(
        &self,
        encoder: &mut Encoder<ProjectConditionMatcher>,
        default_props: &Literal,
        variants: &[VariantGroup],
    ) {
        if let Literal::Conditional(branches) = default_props {
            for branch in branches {
                self.process_default_prop_styles(encoder, branch, variants);
            }

            return;
        }

        let Some(entries) = literal_entries(default_props) else {
            return;
        };

        let style_props: Vec<(String, Literal)> = entries
            .iter()
            .filter(|(key, _)| variants.iter().all(|variant| variant.name != *key))
            .filter(|(key, _)| self.is_style_prop(key))
            .cloned()
            .collect();

        if style_props.is_empty() {
            return;
        }

        self.process_style_props(
            encoder,
            &Literal::Object(style_props),
            ShorthandPolicy::UserFacing,
        );
    }

    fn is_style_prop(&self, key: &str) -> bool {
        if is_nested_style_prop(key) {
            return true;
        }

        if self.extractor_config.jsx.valid_style_props.contains(key) {
            return true;
        }

        if is_css_property(key) {
            return true;
        }

        self.utility
            .as_ref()
            .is_some_and(|utility| utility.is_known(utility.canonical_property(key)))
    }

    #[doc(hidden)]
    pub fn process_style_props(
        &self,
        encoder: &mut Encoder<ProjectConditionMatcher>,
        style: &Literal,
        policy: ShorthandPolicy,
    ) {
        let _span = tracing::trace_span!(target: "encode", "encode_props").entered();
        if let Literal::Conditional(branches) = style {
            for branch in branches {
                self.process_style_props(encoder, branch, policy);
            }
            return;
        }
        let Literal::Object(entries) = style else {
            self.process_atomic(encoder, style, policy);
            return;
        };

        let mut rest = Vec::with_capacity(entries.len());
        let mut css_layers = Vec::new();
        let mut css_always_applies = true;
        for (key, value) in entries {
            if key == "css" {
                css_always_applies &= collect_css_prop_layers(value, &mut css_layers);
            } else if is_nested_style_prop(key) {
                // `inputCss` and friends address a slot, not this element.
                self.process_nested_css_prop(encoder, value, policy);
            } else {
                rest.push((key.clone(), value.clone()));
            }
        }

        if css_always_applies {
            let merged = self.merge_css_layers(rest, &css_layers, policy);
            if !matches!(&merged, Literal::Object(entries) if entries.is_empty()) {
                self.process_atomic(encoder, &merged, policy);
            }
            return;
        }

        // A runtime branch can't merge into the base.
        for layer in &css_layers {
            self.process_atomic(encoder, layer, policy);
        }
        if !rest.is_empty() {
            self.process_atomic(encoder, &Literal::Object(rest), policy);
        }
    }

    /// Mirrors `resolveStyleArgs` -> `mergeProps`: normalize, then merge with the
    /// css prop last. Encoding the halves apart would emit a class for each and
    /// leave the winner to the sheet's order.
    fn merge_css_layers(
        &self,
        base: Vec<(String, Literal)>,
        css_layers: &[Literal],
        policy: ShorthandPolicy,
    ) -> Literal {
        let normalizer = StyleNormalizer::new(self.utility.as_ref(), &self.breakpoints, policy);
        let base = normalizer.normalize(&Literal::Object(base));
        let layers: Vec<Literal> = css_layers
            .iter()
            .map(|layer| normalizer.normalize(layer))
            .collect();
        let mut objects = Vec::with_capacity(layers.len() + 1);
        objects.push(&base);
        objects.extend(layers.iter());
        merge_style_props(&objects)
    }

    #[must_use]
    pub fn resolved_style_literal(&self, style: &Literal) -> Literal {
        let mut base = Vec::new();
        let mut css_layers = Vec::new();
        for (key, value) in literal_entries(style).into_iter().flatten() {
            if key == "css" {
                collect_css_prop_layers(value, &mut css_layers);
            } else {
                base.push((key.clone(), value.clone()));
            }
        }
        self.merge_css_layers(base, &css_layers, ShorthandPolicy::UserFacing)
    }

    pub(crate) fn process_nested_css_prop(
        &self,
        encoder: &mut Encoder<ProjectConditionMatcher>,
        value: &Literal,
        policy: ShorthandPolicy,
    ) {
        match value {
            Literal::Array(items) => {
                for item in items {
                    if !matches!(item, Literal::Null) {
                        self.process_atomic(encoder, item, policy);
                    }
                }
            }
            Literal::Null | Literal::Bool(false) => {}
            _ => self.process_atomic(encoder, value, policy),
        }
    }

    /// Encode one user-facing style object into atoms.
    pub fn encode_style(
        &self,
        encoder: &mut Encoder<ProjectConditionMatcher>,
        style: &Literal,
        policy: ShorthandPolicy,
    ) {
        self.process_style_props(encoder, style, policy);
    }

    /// Resolve a config recipe call to the class string a static runtime call
    /// would return. Slot recipes, JS ternaries, and responsive variants return
    /// `None`.
    #[must_use]
    pub fn class_names_for_recipe_call(
        &self,
        recipe_name: &str,
        args: &[Option<Literal>],
    ) -> Option<Vec<String>> {
        let compiled = self;
        compiled.recipes.class_names_for_recipe_call(
            recipe_name,
            recipe_call_props(args)?,
            &compiled.conditions,
            &compiled.breakpoints,
        )
    }

    #[must_use]
    pub fn slot_recipe_slots(&self, recipe_name: &str) -> Option<&[String]> {
        self.recipes.slot_names(recipe_name)
    }

    /// Class names a static slot recipe call resolves to, per slot.
    #[must_use]
    pub fn class_names_for_slot_recipe_call(
        &self,
        recipe_name: &str,
        args: &[Option<Literal>],
    ) -> Option<Vec<(String, Vec<String>)>> {
        let compiled = self;
        compiled.recipes.class_names_for_slot_recipe_call(
            recipe_name,
            recipe_call_props(args)?,
            &compiled.conditions,
            &compiled.breakpoints,
        )
    }

    /// Resolves a pattern call to atomic class names. Pass `pattern_transform`
    /// when the pattern declares one; bails only if it's required but missing.
    #[must_use]
    pub fn class_names_for_pattern_call(
        &self,
        pattern_name: &str,
        args: &[Option<Literal>],
        pattern_transform: Option<&mut PatternTransformFn<'_>>,
    ) -> Option<Vec<String>> {
        let styles = self.style_literal_for_pattern_call(pattern_name, args, pattern_transform)?;
        self.class_names_for_style_literal(&styles)
    }

    /// Run a pattern call through its transform and return the style object it
    /// produces — the value `pattern.raw(…)` resolves to at runtime.
    #[must_use]
    pub fn style_literal_for_pattern_call(
        &self,
        pattern_name: &str,
        args: &[Option<Literal>],
        pattern_transform: Option<&mut PatternTransformFn<'_>>,
    ) -> Option<Literal> {
        let empty = Literal::Object(Vec::new());
        let arg = match args.first().and_then(|arg| arg.as_ref()) {
            None => &empty,
            Some(arg @ Literal::Object(_)) => arg,
            Some(_) => return None,
        };
        let resolved = self.pattern_styles(pattern_name, arg, pattern_transform);
        Some(resolved.ok()??.styles)
    }

    /// See [`PatternStyles`]. Every pattern usage resolves through this, so the
    /// build and the source transform agree with the runtime.
    ///
    /// # Errors
    ///
    /// The host transform's diagnostic.
    #[allow(
        clippy::result_large_err,
        reason = "propagates the host callback's Diagnostic unchanged"
    )]
    pub fn pattern_styles(
        &self,
        pattern_name: &str,
        props: &Literal,
        pattern_transform: Option<&mut PatternTransformFn<'_>>,
    ) -> Result<Option<PatternStyles>, Diagnostic> {
        self.patterns.styles(pattern_name, props, pattern_transform)
    }

    /// Resolve one encoded atom to the runtime `css()` class string.
    #[must_use]
    pub fn atomic_class_name(&self, atom: &Atom) -> Option<String> {
        let utility = self.utility().or(self.empty_utility.as_ref())?;
        let literal = atom_value_to_transform_literal(atom.value())?;
        pandacss_utility::runtime_class_name_for_atom(
            utility,
            &self.conditions,
            atom.prop(),
            atom.conditions(),
            &literal,
            atom.important(),
        )
    }

    /// Merge multi-argument `css.raw(a, b, …)` into the single object the
    /// runtime would build.
    ///
    /// Mirrors `mergeCss`: `resolve()` drops empty objects, then normalizes
    /// (shorthand keys, responsive arrays) only when two or more survive.
    /// A lone survivor is returned as authored.
    #[must_use]
    pub fn merged_style_literal(&self, args: &[Option<Literal>]) -> Option<Literal> {
        if args.len() < 2 {
            return None;
        }
        let mut contributing = Vec::with_capacity(args.len());
        for arg in args {
            let Some(style @ Literal::Object(entries)) = arg.as_ref() else {
                return None;
            };
            if !entries.is_empty() {
                contributing.push(style);
            }
        }
        if contributing.len() < 2 {
            return Some(
                contributing
                    .first()
                    .map_or_else(|| Literal::Object(Vec::new()), |style| (*style).clone()),
            );
        }

        let normalizer = StyleNormalizer::new(
            self.utility.as_ref(),
            &self.breakpoints,
            ShorthandPolicy::UserFacing,
        );
        let mut merged = Vec::new();
        for style in contributing {
            let Literal::Object(entries) = normalizer.normalize(style) else {
                return None;
            };
            for (key, value) in entries {
                merge_style_entry(&mut merged, key, value);
            }
        }
        Some(Literal::Object(merged))
    }

    #[must_use]
    pub fn normalized_style_literal(&self, style: &Literal) -> Literal {
        StyleNormalizer::new(
            self.utility.as_ref(),
            &self.breakpoints,
            ShorthandPolicy::UserFacing,
        )
        .normalize(style)
    }

    /// Resolve one static style object to atomic utility class names.
    #[must_use]
    pub fn class_names_for_style_literal(&self, style: &Literal) -> Option<Vec<String>> {
        let mut encoder = Encoder::with_conditions(self.conditions.clone());
        self.encode_style(&mut encoder, style, ShorthandPolicy::UserFacing);
        // The runtime names these classes differently; leave the call to it.
        if encoder.has_nested_properties() {
            return None;
        }
        let mut atoms: Vec<Atom> = encoder.into_atoms().into_iter().collect();
        if atoms.is_empty() {
            return None;
        }
        atoms.sort_by(compare_atoms_by_emit_order);
        let classes: Vec<String> = atoms
            .iter()
            .filter_map(|atom| self.atomic_class_name(atom))
            .collect();
        if classes.is_empty() {
            None
        } else {
            Some(classes)
        }
    }

    /// Resolve a matched JSX element to the class strings a static runtime
    /// render would apply. Recipe JSX merges variant classes with leftover
    /// style props; pattern JSX applies `pattern_transform` when provided.
    #[must_use]
    pub fn class_names_for_jsx_usage(
        &self,
        jsx: &ExtractedJsx,
        pattern_transform: Option<&mut PatternTransformFn<'_>>,
    ) -> Option<Vec<String>> {
        self.classes_for_jsx_usage(jsx, pattern_transform)
            .map(|(classes, _)| classes)
    }

    #[must_use]
    pub fn classes_for_jsx_usage(
        &self,
        jsx: &ExtractedJsx,
        pattern_transform: Option<&mut PatternTransformFn<'_>>,
    ) -> Option<(Vec<String>, Option<Literal>)> {
        let compiled = self;
        let data = &jsx.data;
        let entries = literal_entries(data)?;
        if entries.is_empty() {
            return None;
        }

        match jsx.kind {
            JsxKind::Recipe => {
                let recipe_names = compiled.recipes.find_by_jsx(&jsx.name);
                if recipe_names.is_empty() {
                    return None;
                }
                let recipe_names: Vec<&str> = recipe_names.into_iter().collect();
                let mut classes = Vec::new();
                for recipe_name in &recipe_names {
                    if let Some(recipe_classes) =
                        self.class_names_for_recipe_call(recipe_name, &[Some(data.clone())])
                    {
                        classes.extend(recipe_classes);
                    }
                }
                let style_props = compiled
                    .recipes
                    .style_props_for_recipes(&recipe_names, data);
                if let Some(style_props) = &style_props
                    && let Some(atomic) = self.class_names_for_style_literal(style_props)
                {
                    classes.extend(atomic);
                }
                (!classes.is_empty()).then_some((classes, style_props))
            }
            JsxKind::Pattern => {
                let resolved = compiled.patterns.styles(&jsx.name, data, pattern_transform);
                let styles = resolved.ok()??.styles;
                Some((self.class_names_for_style_literal(&styles)?, Some(styles)))
            }
            JsxKind::Factory | JsxKind::Component => Some((
                self.class_names_for_style_literal(data)?,
                Some(data.clone()),
            )),
        }
    }
}

fn is_nested_style_prop(key: &str) -> bool {
    key == "css" || key.ends_with("Css")
}

/// Collects the objects a `css` prop contributes, in application order, and
/// returns whether they all apply on every render.
fn collect_css_prop_layers(value: &Literal, out: &mut Vec<Literal>) -> bool {
    match value {
        Literal::Array(items) => items
            .iter()
            .fold(true, |all, item| collect_css_prop_layers(item, out) && all),
        Literal::Conditional(branches) => {
            for branch in branches {
                collect_css_prop_layers(branch, out);
            }
            false
        }
        Literal::Null | Literal::Bool(false) => true,
        other => {
            out.push(other.clone());
            matches!(other, Literal::Object(_))
        }
    }
}

fn atom_value_to_transform_literal(value: &pandacss_encoder::AtomValue) -> Option<Literal> {
    Some(match value {
        pandacss_encoder::AtomValue::String(raw) => Literal::String(raw.to_string()),
        pandacss_encoder::AtomValue::Number(raw) => Literal::Number(raw.parse().ok()?),
        pandacss_encoder::AtomValue::Token { path, value, .. } => Literal::Token {
            path: path.to_string(),
            value: value.to_string(),
        },
        pandacss_encoder::AtomValue::Bool(value) => Literal::Bool(*value),
        pandacss_encoder::AtomValue::Null => Literal::Null,
    })
}

/// The variant props of a recipe call: its first object argument, or no props at all.
fn recipe_call_props(args: &[Option<Literal>]) -> Option<&Literal> {
    static EMPTY: Literal = Literal::Object(Vec::new());
    match args.first().and_then(Option::as_ref) {
        None => Some(&EMPTY),
        Some(arg @ Literal::Object(_)) => Some(arg),
        Some(_) => None,
    }
}
