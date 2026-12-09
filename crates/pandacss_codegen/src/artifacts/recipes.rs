//! The `recipes/*` artifacts: one runtime + type per configured recipe / slot
//! recipe, wiring each to the `cva`/`sva` factories with its variant config.

use std::collections::BTreeMap;

use pandacss_config::{CompoundVariantConfig, RecipeConfig, VariantSelection, VariantTypeMap};
use pandacss_shared::{compound_class_name, file_stem, js_ident, number_to_js_string, pascal_case};
use serde_json::{Map, Value};

use crate::{
    Artifact, ArtifactFile, ArtifactId, CodegenContext, CodegenOverlay, ConfigDependency,
    ConstDecl, DependencySet, Expr, ImportDecl, Item, ItemNode, Module, RuntimeImport, TsType,
    graph::{GenerateOptions, emit_module_files},
};

#[must_use]
pub fn generate(
    ctx: CodegenContext<'_>,
    options: GenerateOptions,
    dependencies: DependencySet,
) -> Artifact {
    Artifact {
        id: ArtifactId::Recipes,
        dependencies,
        files: files(ctx, options),
    }
}

#[must_use]
pub fn files(ctx: CodegenContext<'_>, options: GenerateOptions) -> Vec<ArtifactFile> {
    let recipe_dependencies = DependencySet::from_slice(&[
        ConfigDependency::CodegenFormat,
        ConfigDependency::CodegenImportExtensions,
        ConfigDependency::Recipes,
    ]);
    let runtime_dependencies = DependencySet::from_slice(&[
        ConfigDependency::CodegenFormat,
        ConfigDependency::CodegenImportExtensions,
        ConfigDependency::Conditions,
        ConfigDependency::Hash,
        ConfigDependency::Prefix,
        ConfigDependency::Separator,
    ]);
    let mut module_files = Vec::new();
    let mut stems =
        Vec::with_capacity(ctx.config.theme.recipes.len() + ctx.config.theme.slot_recipes.len());

    let push_recipe = |files: &mut Vec<ArtifactFile>,
                       stems: &mut Vec<String>,
                       name: &str,
                       recipe: &RecipeConfig,
                       slot: bool| {
        if ctx.overlay.is_some_and(|overlay| overlay.owns_recipe(name)) {
            return;
        }
        let stem = file_stem(name);
        stems.push(stem.clone());
        let type_name = if slot {
            ctx.types
                .recipes
                .slot_recipes
                .get(name)
                .map_or_else(|| pascal_case(name), |recipe| recipe.type_name.clone())
        } else {
            ctx.types
                .recipes
                .recipes
                .get(name)
                .map_or_else(|| pascal_case(name), |recipe| recipe.type_name.clone())
        };

        files.extend(emit_module_files(
            &format!("recipes/{stem}"),
            &recipe_module(ctx, name, recipe, &type_name, slot),
            options.format,
            false,
            options.import_extensions,
            recipe_dependencies,
        ));
    };

    for (name, recipe) in &ctx.config.theme.recipes {
        push_recipe(&mut module_files, &mut stems, name, recipe, false);
    }

    for (name, recipe) in &ctx.config.theme.slot_recipes {
        push_recipe(&mut module_files, &mut stems, name, recipe, true);
    }

    let mut files = Vec::new();

    let emit_runtime = ctx.overlay.is_none() || !stems.is_empty();
    if emit_runtime {
        let body = if ctx.virtualizes(RuntimeImport::CssIndex)
            && let Some(overlay) = ctx.overlay
            && !overlay.owned_recipes.is_empty()
        {
            crate::overlay::reexport_like(
                "recipes/runtime",
                [format!("{}/runtime", overlay.recipes)],
                &runtime_module(ctx),
            )
        } else {
            runtime_module(ctx)
        };
        files.extend(emit_module_files(
            "recipes/runtime",
            &body,
            options.format,
            false,
            options.import_extensions,
            runtime_dependencies,
        ));
    }

    files.append(&mut module_files);

    files.extend(emit_module_files(
        "recipes/index",
        &index_module(ctx, &stems),
        options.format,
        false,
        options.import_extensions,
        recipe_dependencies,
    ));

    files
}

fn recipe_module(
    ctx: CodegenContext<'_>,
    name: &str,
    recipe: &RecipeConfig,
    type_name: &str,
    slot: bool,
) -> Module {
    let export_name = js_ident(name);
    let config_name = format!("{export_name}Config");
    let recipe_type = format!("{type_name}Recipe");
    let (factory, runtime_fn) = if slot {
        ("createSlotRecipe", "ConfigSlotRecipeRuntimeFn")
    } else {
        ("createRecipe", "ConfigRecipeRuntimeFn")
    };

    let empty = VariantTypeMap::default();
    let variants = recipe_variant_data(ctx, name, slot).unwrap_or(&empty);
    let slots = slot.then_some(recipe.slots.as_slice());
    let type_code = crate::artifacts::types::concrete_recipe_types(
        type_name,
        slots,
        variants,
        !recipe.compound_variants.is_empty(),
    )
    .join("\n\n");

    Module::new()
        .with_import(ImportDecl::value([factory], "./runtime"))
        .with_import(ImportDecl::ty(["ConditionalValue"], "../types/system"))
        .with_import(ImportDecl::ty(
            [runtime_fn, "RecipeVariantMap"],
            "../types/recipe",
        ))
        .with_item(Item::ty(ItemNode::RawStmt(type_code)))
        .with_item(Item::const_decl(ConstDecl {
            exported: false,
            declare: false,
            name: config_name.clone(),
            type_annotation: None,
            init: Some(Expr::Raw(recipe_config_code(ctx, name, recipe, slot))),
            js_doc: None,
        }))
        .with_item(Item::both(ItemNode::Const(ConstDecl {
            exported: true,
            declare: false,
            name: export_name,
            type_annotation: Some(TsType::Ref(recipe_type)),
            init: Some(Expr::Raw(format!(
                "/* @__PURE__ */ {factory}({config_name})"
            ))),
            js_doc: None,
        })))
}

fn recipe_variant_data<'a>(
    ctx: CodegenContext<'a>,
    name: &str,
    slot: bool,
) -> Option<&'a VariantTypeMap> {
    if slot {
        ctx.types
            .recipes
            .slot_recipes
            .get(name)
            .map(|recipe| &recipe.variants)
    } else {
        ctx.types
            .recipes
            .recipes
            .get(name)
            .map(|recipe| &recipe.variants)
    }
}

fn runtime_module(ctx: CodegenContext<'_>) -> Module {
    Module::new()
        .with_import(ImportDecl::value(
            [
                "createSerializeCss",
                "getCompoundVariantClassNames",
                "getSlotCompoundVariant",
                "memo",
                "splitProps",
                "toHash",
                "uniq",
                "withDefaults",
                "withoutSpace",
            ],
            &ctx.runtime_import(RuntimeImport::Helpers, "../helpers"),
        ))
        .with_import(ImportDecl::value(
            ["breakpointKeys", "finalizeConditions", "sortConditions"],
            &ctx.runtime_import(RuntimeImport::CssConditions, "../css/conditions"),
        ))
        .with_import(ImportDecl::value(
            ["cx"],
            &ctx.runtime_import(RuntimeImport::CssCx, "../css/cx"),
        ))
        .with_item(Item::runtime(ItemNode::RawStmt(recipe_runtime_code(ctx))))
}

fn index_module(ctx: CodegenContext<'_>, stems: &[String]) -> Module {
    let ds_sources = ctx
        .overlay
        .map_or_else(Vec::new, CodegenOverlay::owned_recipe_sources);
    crate::overlay::index_barrel("recipes/index", &ds_sources, stems)
}

fn recipe_config_code(
    ctx: CodegenContext<'_>,
    name: &str,
    recipe: &RecipeConfig,
    slot: bool,
) -> String {
    let variant_map = recipe_variant_data(ctx, name, slot);

    let mut config = Map::new();
    config.insert("name".into(), Value::String(name.into()));

    if let Some(class_name) = recipe.class_name.as_deref()
        && class_name != name
    {
        config.insert("className".into(), Value::String(class_name.into()));
    }

    if slot && !recipe.slots.is_empty() {
        config.insert(
            "slots".into(),
            Value::Array(recipe.slots.iter().cloned().map(Value::String).collect()),
        );
    }

    if !recipe.default_variants.is_empty() {
        config.insert(
            "defaultVariants".into(),
            serde_json::to_value(&recipe.default_variants)
                .expect("default variants should serialize"),
        );
    }

    if !recipe.compound_variants.is_empty() {
        config.insert(
            "compoundVariants".into(),
            compound_variants_json(
                recipe,
                name,
                slot,
                ctx.config.separator(),
                ctx.config.hash.class_name(),
            ),
        );
    }

    let variant_map = variant_map.map(variant_map_json).unwrap_or_default();
    if !variant_map.is_empty() {
        config.insert(
            "variantMap".into(),
            serde_json::to_value(variant_map).expect("variant map should serialize"),
        );
    }

    serde_json::to_string(&config).expect("recipe config should serialize")
}

fn recipe_runtime_code(ctx: CodegenContext<'_>) -> String {
    let prefix =
        serde_json::to_string(&ctx.config.prefix.class_name()).expect("prefix should serialize");
    let separator = ctx.separator();
    let hash = if ctx.config.hash.class_name() {
        "true"
    } else {
        "false"
    };

    RECIPE_RUNTIME_TEMPLATE
        .replace("__PREFIX__", &prefix)
        .replace("__SEPARATOR__", separator)
        .replace("__HASH__", hash)
}

fn variant_map_json(variants: &VariantTypeMap) -> serde_json::Map<String, serde_json::Value> {
    variants
        .iter()
        .map(|(name, data)| (name.clone(), data.values.clone().into()))
        .collect()
}

fn recipe_base_class(recipe: &RecipeConfig, name: &str) -> String {
    recipe.class_name.clone().unwrap_or_else(|| name.to_owned())
}

fn slot_class_name(base_class: &str, slot: &str) -> String {
    format!("{base_class}__{slot}")
}

fn variant_selection_string(value: &VariantSelection) -> String {
    match value {
        VariantSelection::String(value) => value.clone(),
        VariantSelection::Number(value) => number_to_js_string(*value),
        VariantSelection::Bool(true) => "true".to_owned(),
        VariantSelection::Bool(false) => "false".to_owned(),
        VariantSelection::Array(values) => values
            .iter()
            .map(variant_selection_string)
            .collect::<Vec<_>>()
            .join("|"),
    }
}

fn compound_condition_pairs(
    conditions: &BTreeMap<String, VariantSelection>,
) -> Vec<(String, String)> {
    let mut pairs = conditions
        .iter()
        .map(|(key, value)| (key.clone(), variant_selection_string(value)))
        .collect::<Vec<_>>();
    pairs.sort_by_key(|(key, _)| key.clone());
    pairs
}

fn compound_variant_config_json(
    compound: &CompoundVariantConfig,
    base_class: &str,
    slot_recipe: bool,
    separator: &str,
    hash_class_names: bool,
) -> Value {
    let pairs = compound_condition_pairs(&compound.conditions);
    let pair_refs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();

    let mut obj = Map::new();
    for (key, value) in &compound.conditions {
        obj.insert(
            key.clone(),
            serde_json::to_value(value).expect("variant selection should serialize"),
        );
    }
    if slot_recipe {
        let mut class_names = Map::new();
        if let Value::Object(slots_css) = &compound.css {
            for slot in slots_css.keys() {
                let slot_base = slot_class_name(base_class, slot);
                let class_name = compound_class_name(
                    &slot_base,
                    &pair_refs,
                    compound.class_name.as_deref(),
                    separator,
                    hash_class_names,
                );
                class_names.insert(slot.clone(), Value::String(class_name));
            }
        }
        if !class_names.is_empty() {
            obj.insert("classNames".into(), Value::Object(class_names));
        }
    } else {
        let class_name = compound_class_name(
            base_class,
            &pair_refs,
            compound.class_name.as_deref(),
            separator,
            hash_class_names,
        );
        obj.insert("className".into(), Value::String(class_name));
    }

    Value::Object(obj)
}

fn compound_variants_json(
    recipe: &RecipeConfig,
    name: &str,
    slot_recipe: bool,
    separator: &str,
    hash_class_names: bool,
) -> Value {
    let base_class = recipe_base_class(recipe, name);
    Value::Array(
        recipe
            .compound_variants
            .iter()
            .map(|compound| {
                compound_variant_config_json(
                    compound,
                    &base_class,
                    slot_recipe,
                    separator,
                    hash_class_names,
                )
            })
            .collect(),
    )
}

const RECIPE_RUNTIME_TEMPLATE: &str = r#"type Props = Record<string, unknown>

interface RecipeFields {
  __name__: string
  raw(props: Props): Props
  variantKeys: string[]
  variantMap: Record<string, string[]>
  splitVariantProps(props: Props): unknown[]
  getVariantProps(props?: Props): Props
  __recipe__?: boolean
  classNameMap?: Record<string, string>
  __getCompoundVariantClasses__?: (props: Props) => string
  merge?: (other: RuntimeRecipe) => RuntimeRecipe
}

type RuntimeRecipe = ((...args: any[]) => string) & RecipeFields

type SlotRecipeRuntime = ((props?: Props) => Record<string, string>) & Partial<RecipeFields>

function normalize(config: Record<string, any>) {
  const variantMap = config.variantMap ?? {}
  return {
    name: config.name,
    className: config.className ?? config.name,
    slots: config.slots ?? [],
    variantMap,
    variantKeys: Object.keys(variantMap),
    defaults: config.defaultVariants ?? {},
    compounds: config.compoundVariants ?? [],
  }
}

export function createRecipe<R = RuntimeRecipe>(config: Record<string, any>): R {
  const { name, className, variantMap, variantKeys, defaults, compounds } = normalize(config)
  const classPrefix = __PREFIX__

  const recipeCss = /* @__PURE__ */ createSerializeCss({
    hash: __HASH__,
    conditions: {
      shift: sortConditions,
      finalize: finalizeConditions,
      breakpoints: { keys: breakpointKeys },
    },
    utility: {
      prefix: classPrefix,
      toHash(path: string[], hashFn: (value: string) => string) {
        return hashFn(path.join(":"))
      },
      transform(prop: string, value: string) {
        return { className: value === "__ignore__" ? className : `${className}--${prop}__SEPARATOR__${withoutSpace(value)}` }
      },
    },
  })
  const formatClassName = (name: string) => {
    const next = __HASH__ ? toHash(name) : name
    return classPrefix ? `${classPrefix}-${next}` : next
  }

  function resolve(props: Record<string, any> = {}) {
    return { [className]: "__ignore__", ...withDefaults(defaults, props) }
  }

  function assertNoConditions(props: Record<string, any>) {
    if (compounds.length === 0) return
    for (const key of variantKeys) {
      const value = props[key]
      if (value != null && typeof value === "object") {
        throw new Error(`[recipe:${className}:${key}] Conditions are not supported when using compound variants.`)
      }
    }
  }

  function compoundClasses(props: Record<string, any>) {
    return getCompoundVariantClassNames(compounds, resolve(props), formatClassName)
  }

  const recipe = attach(memo(function recipeFn(props: Record<string, any> = {}, withCompoundVariants = true) {
    assertNoConditions(props)
    const recipeClass = recipeCss(resolve(props))
    if (!withCompoundVariants) return recipeClass
    const compoundsClass = compoundClasses(props)
    return cx(recipeClass, compoundsClass)
  }), name, variantKeys, variantMap, resolve)
  recipe.__recipe__ = true
  recipe.__getCompoundVariantClasses__ = compoundClasses
  recipe.merge = function merge(other: RuntimeRecipe) {
    return mergeRecipes(recipe, other)
  }
  return recipe as unknown as R
}

export function createSlotRecipe<R = SlotRecipeRuntime>(config: Record<string, any>): R {
  const { name, className, slots, variantMap, variantKeys, defaults, compounds } = normalize(config)

  const slotFns = slots.map(function toSlotRecipe(slot: string) {
    return [slot, createRecipe({
      name,
      className: `${className}__${slot}`,
      variantMap,
      defaultVariants: defaults,
      compoundVariants: getSlotCompoundVariant(compounds, slot),
    })]
  })

  const recipe = memo(function slotRecipeFn(props: Record<string, any> = {}) {
    const result: Record<string, any> = {}
    for (const [slot, slotFn] of slotFns) result[slot] = slotFn(props)
    return result
  }) as SlotRecipeRuntime
  attach(recipe, name, variantKeys, variantMap, function getVariantProps(props: Record<string, any> = {}) {
    return withDefaults(defaults, props)
  })
  recipe.__recipe__ = false
  recipe.classNameMap = {}
  return recipe as unknown as R
}

function mergeRecipes(recipeA: RuntimeRecipe, recipeB: RuntimeRecipe | undefined): RuntimeRecipe {
  if (recipeA && !recipeB) return recipeA
  if (!recipeA && recipeB) return recipeB
  function merged(...args: unknown[]) {
    const classA = recipeA(...args)
    const classB = recipeB!(...args)
    return classA && classB ? `${classA} ${classB}` : classA || classB
  }
  const variantKeys = uniq<string>(recipeA.variantKeys, recipeB!.variantKeys)
  const variantMap: Record<string, string[]> = {}
  for (const key of variantKeys) variantMap[key] = uniq<string>(recipeA.variantMap[key], recipeB!.variantMap[key])
  attach(merged, `${recipeA.__name__} ${recipeB!.__name__}`, variantKeys, variantMap, function getVariantProps(props: Props) {
    return props
  })
  merged.__recipe__ = true
  return merged as RuntimeRecipe
}

function attach<T extends object>(recipe: T & Partial<RecipeFields>, name: string, variantKeys: string[], variantMap: Record<string, string[]>, getVariantProps: RecipeFields['getVariantProps']): T & RecipeFields {
  recipe.__name__ = name
  recipe.raw = function raw(props: Props) {
    return props
  }
  recipe.variantKeys = variantKeys
  recipe.variantMap = variantMap
  recipe.splitVariantProps = function splitVariantProps(props: Props) {
    return splitProps(props, variantKeys)
  }
  recipe.getVariantProps = getVariantProps
  return recipe as T & RecipeFields
}"#;
