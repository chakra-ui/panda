use pandacss_config::JsxStylePropsConfig;

use super::jsx_helper::{type_import, value_import};
use super::solid_recipe_context::{CREATE_RECIPE_CONTEXT_TYPES, CREATE_SLOT_RECIPE_CONTEXT_TYPES};
use crate::{CodegenContext, ImportDecl, Item, Module, RuntimeImport};

pub(super) fn recipe_module(ctx: CodegenContext<'_>) -> Module {
    let factory = ctx.jsx_factory().to_owned();
    Module::new()
        .with_import(value_import(
            &["createComponent", "createContext", "merge", "useContext"],
            "solid-js",
        ))
        .with_import(value_import(&[factory.as_str()], "./factory"))
        .with_import(ImportDecl::value(["getDisplayName"], "./helper"))
        .with_import(type_import(
            &[
                "RecipeDefinition",
                "RecipeRuntimeFn",
                "RecipeSelection",
                "RecipeVariantRecord",
            ],
            "../types/recipe",
        ))
        .with_import(type_import(
            &["Assign", "JsxHTMLProps", "JsxStyleProps"],
            "../types/system",
        ))
        .with_import(type_import(
            &[
                "AsProps",
                "ComponentProps",
                "DataAttrs",
                "ElementType",
                "JsxFactoryOptions",
                "JsxRecipeProps",
                "UnstyledProps",
                "WithForwardedProps",
            ],
            "../types/jsx",
        ))
        .with_import(type_import(
            &["Component", "ContextProviderComponent"],
            "solid-js",
        ))
        .with_item(Item::typed_source(
            format!("{CREATE_RECIPE_CONTEXT_TYPES}\n\n{CREATE_RECIPE_CONTEXT_RUNTIME}")
                .replace("__FACTORY__", &factory),
        ))
}

pub(super) fn slot_recipe_module(ctx: CodegenContext<'_>) -> Module {
    let factory = ctx.jsx_factory().to_owned();
    let mode = ctx.config.jsx_style_props.unwrap_or_default();
    let css_imports = match mode {
        JsxStylePropsConfig::All => vec!["sva"],
        JsxStylePropsConfig::Minimal | JsxStylePropsConfig::None => vec!["css", "sva"],
    };
    let (local_keys, style_source, css_getter, class_expr) = match mode {
        JsxStylePropsConfig::All => (
            "'unstyled', 'class'",
            "() => (props.unstyled || isConfigRecipe ? {} : slotStyles()) as Props, ",
            "",
            "props.class",
        ),
        JsxStylePropsConfig::Minimal => (
            "'unstyled', 'class', 'css'",
            "",
            "get css() {\n        return props.unstyled || isConfigRecipe ? props.css : css.raw(slotStyles() as SystemStyleObject, props.css as SystemStyleObject)\n      },\n      ",
            "props.class",
        ),
        JsxStylePropsConfig::None => (
            "'unstyled', 'class'",
            "",
            "",
            "mergeSolidClass(css(slotStyles() as SystemStyleObject), props.class)",
        ),
    };
    Module::new()
        .with_import(value_import(
            &[
                "createComponent",
                "createContext",
                "createMemo",
                "merge",
                "omit",
                "useContext",
            ],
            "solid-js",
        ))
        .with_import(value_import(&["Dynamic"], "@solidjs/web"))
        .with_import(value_import(
            &css_imports,
            &ctx.runtime_import(RuntimeImport::CssIndex, "../css/index"),
        ))
        .with_import(value_import(&[factory.as_str()], "./factory"))
        .with_import(ImportDecl::value(
            ["getDisplayName", "mergeSolidClass"],
            "./helper",
        ))
        .with_import(type_import(
            &[
                "RecipeSelection",
                "SlotRecipeDefinition",
                "SlotRecipeRuntimeFn",
                "SlotRecipeVariantRecord",
            ],
            "../types/recipe",
        ))
        .with_import(type_import(
            &[
                "Assign",
                "JsxHTMLProps",
                "JsxStyleProps",
                "SystemStyleObject",
            ],
            "../types/system",
        ))
        .with_import(type_import(
            &[
                "AsProps",
                "ComponentProps",
                "DataAttrs",
                "ElementType",
                "JsxFactoryOptions",
                "JsxRecipeProps",
                "MaybeAccessor",
                "UnstyledProps",
                "WithForwardedProps",
            ],
            "../types/jsx",
        ))
        .with_import(type_import(
            &[
                "Accessor",
                "Component",
                "Context",
                "ContextProviderComponent",
            ],
            "solid-js",
        ))
        .with_item(Item::typed_source(format!(
            "{CREATE_SLOT_RECIPE_CONTEXT_TYPES}\n\n{}",
            CREATE_SLOT_RECIPE_CONTEXT_RUNTIME
                .replace("__FACTORY__", &factory)
                .replace("__LOCAL_KEYS__", local_keys)
                .replace("__STYLE_SOURCE__", style_source)
                .replace("__CSS_GETTER__", css_getter)
                .replace("__CLASS_EXPR__", class_expr)
        )))
}

const CREATE_RECIPE_CONTEXT_RUNTIME: &str = r"type Props = Record<string, unknown>

type ContextFactoryOptions = JsxFactoryOptions<JsxRecipeProps<ElementType, {}>>

function withDefaults(defaults: Props, props: Props): Props {
  const fallback: Props = {}
  for (const key of Object.keys(defaults)) {
    Object.defineProperty(fallback, key, { enumerable: true, get: () => {
      const value = props[key]
      return value === undefined ? defaults[key] : value
    } })
  }
  return merge(props, fallback)
}

function resolveRecipe(recipe: unknown): RecipeContextRecipe {
  if (recipe == null) throw new Error('createRecipeContext requires a recipe')
  if (typeof recipe === 'function') return recipe as RecipeContextRecipe
  throw new Error('createRecipeContext requires a recipe')
}

export function createRecipeContext<R extends RecipeContextRecipe>(recipeInput: R): RecipeContext<R> {
  const recipe = resolveRecipe(recipeInput)
  const PropsContext = createContext<Props | null>(null)
  const usePropsContext = () => useContext(PropsContext) ?? undefined

  const withContext = (Component: ElementType, options?: JsxFactoryOptions<Props>) => {
    const StyledComponent = __FACTORY__(Component, recipe as AnyRecipeDefinition, options as ContextFactoryOptions | undefined)
    const componentName = getDisplayName(Component as Parameters<typeof getDisplayName>[0])

    const WithContext = (inProps: Props) => {
      const propsContext = usePropsContext()
      const props = propsContext ? withDefaults(propsContext, inProps) : inProps
      return createComponent(StyledComponent as Component<Props>, props)
    }

    WithContext.displayName = `withContext(${componentName})`
    return WithContext
  }

  return {
    withContext,
    PropsProvider: PropsContext,
    usePropsContext,
  } as unknown as RecipeContext<R>
}";

const CREATE_SLOT_RECIPE_CONTEXT_RUNTIME: &str = r#"type Props = Record<string, unknown>

type ContextFactoryOptions = JsxFactoryOptions<JsxRecipeProps<ElementType, {}>>

function withDefaults(defaults: Props, props: Props): Props {
  const fallback: Props = {}
  for (const key of Object.keys(defaults)) {
    Object.defineProperty(fallback, key, { enumerable: true, get: () => {
      const value = props[key]
      return value === undefined ? defaults[key] : value
    } })
  }
  return merge(props, fallback)
}

type SlotStyles = Record<string, unknown> & { _classNameMap?: Record<string, string> | undefined; _variantProps?: Props }

interface SlotRecipeShape {
  splitVariantProps?: unknown
  slots?: unknown
  config?: AnySlotRecipeDefinition
  __recipe__?: unknown
  __name__?: string
}

interface SlotRecipeRuntime {
  (props?: Props): SlotStyles
  raw(props?: Props): SlotStyles
  splitVariantProps(props: Props): [Props, Props]
  variantKeys: readonly string[]
  classNameMap?: Record<string, string>
}

interface SlotOptions {
  defaultProps?: Props | (() => Props)
  forwardProps?: readonly string[]
}

function createSafeContext(contextName: string): [Context<Accessor<SlotStyles> | null>, (componentName: string, slot: string) => Accessor<SlotStyles>] {
  const Context = createContext<Accessor<SlotStyles> | null>(null)
  const useStyleContext = (componentName: string, slot: string) => {
    const context = useContext(Context)
    if (context === null) {
      const componentInfo = componentName ? `Component "${componentName}"` : 'A component'
      const slotInfo = slot ? ` (slot: "${slot}")` : ''
      throw new Error(`${componentInfo}${slotInfo} cannot access ${contextName} because it's missing its Provider.`)
    }
    return context
  }
  return [Context, useStyleContext]
}

function resolveSlotRecipe(recipe: SlotRecipeShape | null | undefined): SlotRecipeShape {
  if (recipe == null) throw new Error('createSlotRecipeContext requires a slot recipe')
  if (typeof recipe.splitVariantProps === 'function') return recipe
  if (recipe.slots) return recipe
  throw new Error('createSlotRecipeContext requires a slot recipe')
}

export function createSlotRecipeContext<R extends SlotRecipeContextInput>(recipeInput: R): SlotRecipeContext<R> {
  const recipe = resolveSlotRecipe(recipeInput as SlotRecipeShape)
  const isRuntimeRecipe = typeof recipe.splitVariantProps === 'function'
  const isConfigRecipe = isRuntimeRecipe && recipe.__recipe__ !== undefined
  const recipeName = isRuntimeRecipe && recipe.__name__ ? recipe.__name__ : undefined
  const contextName = recipeName ? `createSlotRecipeContext("${recipeName}")` : 'createSlotRecipeContext'
  const [SlotStylesContext, useSlotStylesContext] = createSafeContext(contextName)
  const PropsContext = createContext<Props | null>(null)
  const usePropsContext = () => useContext(PropsContext) ?? undefined
  const withPropsContext = (props: Props): Props => {
    const propsContext = usePropsContext()
    return propsContext ? withDefaults(propsContext, props) : props
  }
  const slotRecipeFn = isRuntimeRecipe ? recipe as SlotRecipeRuntime : sva(recipe.config ?? recipe as AnySlotRecipeDefinition) as unknown as SlotRecipeRuntime
  const variantKeys = new Set<PropertyKey>(slotRecipeFn.variantKeys)

  const resolveSlotProps = (props: Props, resolvedSlots: Accessor<SlotStyles>, slot: string): Props => {
    const restProps = omit(props, __LOCAL_KEYS__)
    const slotStyles = () => resolvedSlots()[slot]
    return merge(__STYLE_SOURCE__restProps, {
      __CSS_GETTER__get class() {
        const own = props.unstyled ? props.class : isConfigRecipe ? mergeSolidClass(slotStyles() as string, props.class) : __CLASS_EXPR__
        return mergeSolidClass(undefined, own, resolvedSlots()._classNameMap?.[slot])
      },
      'data-slot': slot,
    })
  }

  const withDefaultProps = (props: Props, options: SlotOptions | undefined, defaultProps: Accessor<Props | undefined>): Props =>
    options?.defaultProps ? merge(() => withDefaults(defaultProps() ?? {}, props)) : props

  const createDefaultProps = (options?: SlotOptions): Accessor<Props | undefined> => {
    const defaults = options?.defaultProps
    return typeof defaults === 'function' ? createMemo(defaults) : () => defaults
  }

  const resolveSlots = (props: Props) => {
    const variantProps: Props = {}
    for (const key of slotRecipeFn.variantKeys) if (props[key] !== undefined) variantProps[key] = props[key]
    const styles = isConfigRecipe ? slotRecipeFn(variantProps) : slotRecipeFn.raw(variantProps)
    if (!isConfigRecipe) {
      styles._classNameMap = slotRecipeFn.classNameMap
      styles._variantProps = variantProps
    }
    return styles
  }

  const toClassNames = (resolvedSlots: SlotStyles) =>
    (isConfigRecipe ? resolvedSlots : slotRecipeFn(resolvedSlots._variantProps)) as Record<string, string>

  const withRootProvider = (Component: ElementType, options?: SlotOptions) => {
    const WithRootProvider = (inProps: Props) => {
      const props = withPropsContext(inProps)
      const propsWithoutChildren = omit(props, (key) => key === 'children' || variantKeys.has(key))
      const resolvedSlots = createMemo(() => resolveSlots(props))
      const defaultProps = createDefaultProps(options)

      return createComponent(SlotStylesContext, {
        value: resolvedSlots,
        get children() {
          return createComponent(
            Dynamic,
            merge(() => withDefaults(defaultProps() ?? {}, propsWithoutChildren), {
              component: Component,
              get children() {
                return props.children ?? defaultProps()?.children
              },
            }),
          )
        },
      })
    }
    const componentName = getDisplayName(Component as Parameters<typeof getDisplayName>[0])
    WithRootProvider.displayName = `withRootProvider(${componentName})`
    return WithRootProvider
  }

  const withProvider = (Component: ElementType, slot: string, options?: SlotOptions) => {
    const StyledComponent = __FACTORY__(Component, {}, options as ContextFactoryOptions | undefined)
    const forwardProps = new Set<PropertyKey>(options?.forwardProps)
    const WithProvider = (inProps: Props) => {
      const props = withPropsContext(inProps)
      const propsWithoutChildren = omit(props, (key) => key === 'children' || (variantKeys.has(key) && !forwardProps.has(key)))
      const resolvedSlots = createMemo(() => resolveSlots(props))
      const defaultProps = createDefaultProps(options)

      const resolvedProps = resolveSlotProps(withDefaultProps(propsWithoutChildren, options, defaultProps), resolvedSlots, slot)

      return createComponent(SlotStylesContext, {
        value: resolvedSlots,
        get children() {
          return createComponent(
            StyledComponent as Component<Props>,
            merge(resolvedProps, {
              get children() {
                return props.children ?? defaultProps()?.children
              },
            }),
          )
        },
      })
    }
    const componentName = getDisplayName(Component as Parameters<typeof getDisplayName>[0])
    WithProvider.displayName = `withProvider(${componentName})`
    return WithProvider
  }

  const withContext = (Component: ElementType, slot: string, options?: SlotOptions) => {
    const StyledComponent = __FACTORY__(Component, {}, options as ContextFactoryOptions | undefined)
    const componentName = getDisplayName(Component as Parameters<typeof getDisplayName>[0])
    const WithContext = (props: Props) => {
      const resolvedSlots = useSlotStylesContext(componentName, slot)
      const propsWithoutChildren = omit(props, 'children')
      const defaultProps = createDefaultProps(options)

      const resolvedProps = resolveSlotProps(withDefaultProps(propsWithoutChildren, options, defaultProps), resolvedSlots, slot)

      return createComponent(
        StyledComponent as Component<Props>,
        merge(resolvedProps, {
          get children() {
            return props.children ?? defaultProps()?.children
          },
        }),
      )
    }
    WithContext.displayName = `withContext(${componentName})`
    return WithContext
  }

  const useClassNames = () => {
    const resolvedSlots = useSlotStylesContext('', '')
    return createMemo(() => toClassNames(resolvedSlots()))
  }

  return {
    withRootProvider,
    withProvider,
    withContext,
    PropsProvider: PropsContext,
    usePropsContext,
    useClassNames,
  } as unknown as SlotRecipeContext<R>
}"#;
