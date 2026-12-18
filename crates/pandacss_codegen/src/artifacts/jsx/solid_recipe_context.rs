use pandacss_config::JsxStylePropsConfig;

use super::jsx_helper::{type_import, value_import};
use crate::{CodegenContext, ImportDecl, Item, Module, RuntimeImport};

pub(super) fn recipe_module(ctx: CodegenContext<'_>) -> Module {
    let factory = factory_name(ctx);
    let module = Module::new()
        .with_import(value_import(
            &["createComponent", "mergeProps"],
            "solid-js/web",
        ))
        .with_import(value_import(&["createContext", "useContext"], "solid-js"))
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
            &[
                "Component",
                "ComponentProps",
                "ContextProviderComponent",
                "JSX",
            ],
            "solid-js",
        ));

    module.with_item(Item::typed_source(
        format!("{CREATE_RECIPE_CONTEXT_TYPES}\n\n{CREATE_RECIPE_CONTEXT_RUNTIME}")
            .replace("__FACTORY__", &factory),
    ))
}

pub(super) fn slot_recipe_module(ctx: CodegenContext<'_>) -> Module {
    let factory = factory_name(ctx);
    let (css_imports, helper_imports) = match style_props(ctx) {
        JsxStylePropsConfig::All => (vec!["cx", "sva"], vec!["getDisplayName"]),
        JsxStylePropsConfig::Minimal | JsxStylePropsConfig::None => {
            (vec!["cx", "css", "sva"], vec!["getDisplayName"])
        }
    };
    let module = Module::new()
        .with_import(value_import(
            &["Dynamic", "createComponent", "mergeProps"],
            "solid-js/web",
        ))
        .with_import(value_import(
            &["createContext", "createMemo", "splitProps", "useContext"],
            "solid-js",
        ))
        .with_import(value_import(
            &css_imports,
            &ctx.runtime_import(RuntimeImport::CssIndex, "../css/index"),
        ))
        .with_import(value_import(&[factory.as_str()], "./factory"))
        .with_import(value_import(&helper_imports, "./helper"))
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
                "ComponentProps",
                "Context",
                "ContextProviderComponent",
                "JSX",
            ],
            "solid-js",
        ));

    module.with_item(Item::typed_source(format!(
        "{CREATE_SLOT_RECIPE_CONTEXT_TYPES}\n\n{}",
        create_slot_recipe_context_runtime(&factory, style_props(ctx))
    )))
}

fn create_slot_recipe_context_runtime(factory: &str, mode: JsxStylePropsConfig) -> String {
    let (local_keys, style_source, css_getter, class_expr) = match mode {
        JsxStylePropsConfig::All => (
            "['unstyled', 'class']",
            "__mergeStyles__: isConfigRecipe || forwardStyles ? undefined : (styleProps: Props) => (local.unstyled ? styleProps : { ...slotStyles() as Props, ...styleProps }),\n      ",
            "",
            "local.class as string",
        ),
        JsxStylePropsConfig::Minimal => (
            "['unstyled', 'class', 'css']",
            "",
            "get css() {\n        return local.unstyled || isConfigRecipe ? local.css : css.raw(slotStyles() as SystemStyleObject, local.css as SystemStyleObject)\n      },\n      ",
            "local.class as string",
        ),
        JsxStylePropsConfig::None => (
            "['unstyled', 'class']",
            "",
            "",
            "cx(css(slotStyles() as SystemStyleObject), local.class as string)",
        ),
    };
    let (helpers, forward_param, props_source) = match mode {
        JsxStylePropsConfig::All => (
            SLOT_STYLE_PROPS_HELPER,
            "forwardStyles",
            "isConfigRecipe || !forwardStyles ? undefined : () => slotStyleProps((local.unstyled ? {} : slotStyles()) as Props, restProps), ",
        ),
        JsxStylePropsConfig::Minimal | JsxStylePropsConfig::None => ("", "_forwardStyles", ""),
    };
    CREATE_SLOT_RECIPE_CONTEXT_RUNTIME
        .replace("__FACTORY__", factory)
        .replace("__HELPERS__", helpers)
        .replace("__FORWARD_PARAM__", forward_param)
        .replace("__PROPS_SOURCE__", props_source)
        .replace("__LOCAL_KEYS__", local_keys)
        .replace("__STYLE_SOURCE__", style_source)
        .replace("__CSS_GETTER__", css_getter)
        .replace("__CLASS_EXPR__", class_expr)
}

// Overlapping keys stay at the slot's position and read the passed value, like `{ ...slotStyles, ...props }`.
const SLOT_STYLE_PROPS_HELPER: &str = r"
  const slotStyleProps = (styles: Props, props: Props): Props => {
    const result: Props = {}
    for (const key in styles) {
      Object.defineProperty(result, key, key in props ? { enumerable: true, get: () => props[key] } : { enumerable: true, value: styles[key] })
    }
    return result
  }
";

const CREATE_RECIPE_CONTEXT_RUNTIME: &str = r"type Props = Record<string, unknown>

type ContextFactoryOptions = JsxFactoryOptions<JsxRecipeProps<ElementType, {}>>

function resolveRecipe(recipe: unknown): RecipeContextRecipe {
  if (recipe == null) throw new Error('createRecipeContext requires a recipe')
  if (typeof recipe === 'function') return recipe as RecipeContextRecipe
  throw new Error('createRecipeContext requires a recipe')
}

export function createRecipeContext<R extends RecipeContextRecipe>(recipeInput: R): RecipeContext<R> {
  const recipe = resolveRecipe(recipeInput)
  const PropsContext = createContext<Props | undefined>(undefined)
  const usePropsContext = () => useContext(PropsContext)

  const withContext = (Component: ElementType, options?: JsxFactoryOptions<Props>) => {
    const StyledComponent = __FACTORY__(Component, recipe as AnyRecipeDefinition, options as ContextFactoryOptions | undefined)
    const componentName = getDisplayName(Component as Parameters<typeof getDisplayName>[0])

    const WithContext = (inProps: Props) => {
      const propsContext = usePropsContext()
      const props = propsContext ? mergeProps(propsContext, inProps) : inProps
      return createComponent(StyledComponent as Component<Props>, props)
    }

    WithContext.displayName = `withContext(${componentName})`
    return WithContext
  }

  return {
    withContext,
    PropsProvider: PropsContext.Provider,
    usePropsContext,
  } as unknown as RecipeContext<R>
}";

const CREATE_SLOT_RECIPE_CONTEXT_RUNTIME: &str = r#"type Props = Record<string, unknown>

type ContextFactoryOptions = JsxFactoryOptions<JsxRecipeProps<ElementType, {}>>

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
  shouldForwardProp?: unknown
}

function createSafeContext(contextName: string): [Context<Accessor<SlotStyles> | undefined>, (componentName: string, slot: string) => Accessor<SlotStyles>] {
  const Context = createContext<Accessor<SlotStyles> | undefined>(undefined)
  const useStyleContext = (componentName: string, slot: string) => {
    const context = useContext(Context)
    if (context === undefined) {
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
  const PropsContext = createContext<Props | undefined>(undefined)
  const usePropsContext = () => useContext(PropsContext)
  const withPropsContext = (props: Props): Props => {
    const propsContext = usePropsContext()
    return propsContext ? mergeProps(propsContext, props) : props
  }
  const slotRecipeFn = isRuntimeRecipe ? recipe as SlotRecipeRuntime : sva(recipe.config ?? recipe as AnySlotRecipeDefinition) as unknown as SlotRecipeRuntime

  const variantKeys = slotRecipeFn.variantKeys as string[]

  // Slot styles stay props the factory can forward when the part forwards style keys.
  const forwardsSlotStyles = (options?: SlotOptions): boolean =>
    !!options?.shouldForwardProp || !!options?.forwardProps?.length
__HELPERS__
  const resolveSlotProps = (props: Props, resolvedSlots: Accessor<SlotStyles>, slot: string, __FORWARD_PARAM__: boolean): Props => {
    const [local, restProps]: [Props, Props] = splitProps(props, __LOCAL_KEYS__)
    const slotStyles = () => resolvedSlots()[slot]
    return mergeProps(__PROPS_SOURCE__restProps, {
      __STYLE_SOURCE____CSS_GETTER__get class() {
        const own = local.unstyled ? local.class as string : isConfigRecipe ? cx(slotStyles() as string, local.class as string) : __CLASS_EXPR__
        return cx(own, resolvedSlots()._classNameMap?.[slot])
      },
      'data-slot': slot,
    })
  }

  const withDefaultProps = (props: Props, options: SlotOptions | undefined, defaultProps: Accessor<Props | undefined>): Props =>
    options?.defaultProps ? mergeProps(defaultProps, props) : props

  const createDefaultProps = (options?: SlotOptions): Accessor<Props | undefined> => {
    const defaults = options?.defaultProps
    return typeof defaults === 'function' ? createMemo(defaults) : () => defaults
  }

  const resolveSlots = (variantProps: Props) => {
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
      const [variantProps, otherProps]: [Props, Props] = splitProps(props, variantKeys)
      const [local, propsWithoutChildren]: [Props, Props] = splitProps(otherProps, ['children'])

      const resolvedSlots = createMemo(() => {
        return resolveSlots(variantProps)
      })
      const defaultProps = createDefaultProps(options)

      const mergedProps = createMemo(() => {
        const defaults = defaultProps()
        if (!defaults) return propsWithoutChildren
        return mergeProps(defaults, propsWithoutChildren)
      })

      return createComponent(SlotStylesContext.Provider, {
        value: resolvedSlots,
        get children() {
          const rootProps = mergeProps(mergedProps, {
            get children() {
              return local.children ?? defaultProps()?.children
            },
          })
          if (typeof Component !== 'string') return createComponent(Component as Component<Props>, rootProps)
          return createComponent(Dynamic as Component<Props>, mergeProps(rootProps, { component: Component }))
        },
      })
    }
    const componentName = getDisplayName(Component as Parameters<typeof getDisplayName>[0])
    WithRootProvider.displayName = `withRootProvider(${componentName})`
    return WithRootProvider
  }

  const withProvider = (Component: ElementType, slot: string, options?: SlotOptions) => {
    const StyledComponent = __FACTORY__(Component, {}, options as ContextFactoryOptions | undefined)
    const WithProvider = (inProps: Props) => {
      const props = withPropsContext(inProps)
      const [variantProps, restProps]: [Props, Props] = splitProps(props, variantKeys)
      const [local, propsWithoutChildren]: [Props, Props] = splitProps(restProps, ['children'])

      const forwardedProps: Props = {}
      options?.forwardProps?.forEach((key) => {
        if (variantKeys.includes(key)) {
          Object.defineProperty(forwardedProps, key, { get: () => variantProps[key], enumerable: true })
        }
      })

      const resolvedSlots = createMemo(() => {
        return resolveSlots(variantProps)
      })
      const defaultProps = createDefaultProps(options)

      const resolvedProps = resolveSlotProps(withDefaultProps(propsWithoutChildren, options, defaultProps), resolvedSlots, slot, forwardsSlotStyles(options))

      return createComponent(SlotStylesContext.Provider, {
        value: resolvedSlots,
        get children() {
          return createComponent(
            StyledComponent as Component<Props>,
            mergeProps(resolvedProps, forwardedProps, {
              get children() {
                return local.children ?? defaultProps()?.children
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
      const [local, propsWithoutChildren]: [Props, Props] = splitProps(props, ['children'])
      const defaultProps = createDefaultProps(options)

      const resolvedProps = resolveSlotProps(withDefaultProps(propsWithoutChildren, options, defaultProps), resolvedSlots, slot, forwardsSlotStyles(options))

      return createComponent(
        StyledComponent as Component<Props>,
        mergeProps(resolvedProps, {
          get children() {
            return local.children ?? defaultProps()?.children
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
    PropsProvider: PropsContext.Provider,
    usePropsContext,
    useClassNames,
  } as unknown as SlotRecipeContext<R>
}"#;

pub(super) const CREATE_RECIPE_CONTEXT_TYPES: &str = r"export type AnyRecipeDefinition = RecipeDefinition<RecipeVariantRecord>

export interface RuntimeRecipeFn {
  __type: unknown
  (props?: never): string
}

export type RecipeContextRecipe = RecipeRuntimeFn<any, any, any> | RuntimeRecipeFn | AnyRecipeDefinition

export type RecipePropsOf<R extends RecipeContextRecipe> = R extends RuntimeRecipeFn
  ? R['__type']
  : R extends RecipeRuntimeFn<infer P, any, any>
    ? P
    : R extends RecipeDefinition<infer T>
      ? RecipeSelection<T>
      : never

export type RecipeContextComponentProps<T extends ElementType, R extends RecipeContextRecipe, F extends string> = JsxHTMLProps<
  ComponentProps<T> & UnstyledProps & AsProps,
  WithForwardedProps<Assign<RecipePropsOf<R>, JsxStyleProps>, T, F>
>

export type RecipeContextComponent<T extends ElementType, R extends RecipeContextRecipe, F extends string = never> = Component<
  RecipeContextComponentProps<T, R, F>
>

export interface RecipeContext<R extends RecipeContextRecipe> {
  withContext: <T extends ElementType, F extends string = never>(
    Component: T,
    options?: JsxFactoryOptions<ComponentProps<T>, F> | undefined
  ) => RecipeContextComponent<T, R, F>
  PropsProvider: ContextProviderComponent<Partial<RecipePropsOf<R>> & DataAttrs>
  usePropsContext: () => RecipePropsOf<R> | undefined
}";

pub(super) const CREATE_SLOT_RECIPE_CONTEXT_TYPES: &str = r"export type AnySlotRecipeDefinition = SlotRecipeDefinition<string, SlotRecipeVariantRecord<string>>

export interface RuntimeSlotRecipeFn {
  __type: unknown
  __slot: string
  (props?: never): unknown
}

export type SlotRecipeContextInput = SlotRecipeRuntimeFn<string, any, any, any> | RuntimeSlotRecipeFn | AnySlotRecipeDefinition

export type SlotNameOf<R extends SlotRecipeContextInput> = R extends RuntimeSlotRecipeFn
  ? R['__slot']
  : R extends SlotRecipeRuntimeFn<infer S, any, any, any>
    ? S
    : R extends SlotRecipeDefinition<infer S, any>
      ? S
      : string

export type SlotRecipePropsOf<R extends SlotRecipeContextInput> = R extends RuntimeSlotRecipeFn
  ? R['__type']
  : R extends SlotRecipeRuntimeFn<any, infer P, any, any>
    ? P
    : R extends SlotRecipeDefinition<any, infer T>
      ? RecipeSelection<T>
      : never

export interface WithProviderOptions<P> {
  defaultProps?: MaybeAccessor<Partial<P> & DataAttrs> | undefined
}

export type SlotRecipeProviderComponent<T extends ElementType, R extends SlotRecipeContextInput, F extends string = never> = Component<
  JsxHTMLProps<ComponentProps<T> & UnstyledProps & AsProps, WithForwardedProps<Assign<SlotRecipePropsOf<R>, JsxStyleProps>, T, F>>
>

export type SlotRecipeRootProviderComponent<T extends ElementType, R extends SlotRecipeContextInput> = Component<
  ComponentProps<T> & UnstyledProps & SlotRecipePropsOf<R>
>

export type SlotRecipeConsumerComponent<T extends ElementType, F extends string = never> = Component<
  JsxHTMLProps<ComponentProps<T> & UnstyledProps & AsProps, WithForwardedProps<JsxStyleProps, T, F>>
>

export interface SlotRecipeContext<R extends SlotRecipeContextInput> {
  withRootProvider: <T extends ElementType>(
    Component: T,
    options?: WithProviderOptions<ComponentProps<T>> | undefined
  ) => SlotRecipeRootProviderComponent<T, R>
  withProvider: <T extends ElementType, F extends string = never>(
    Component: T,
    slot: SlotNameOf<R>,
    options?: JsxFactoryOptions<ComponentProps<T>, F> | undefined
  ) => SlotRecipeProviderComponent<T, R, F>
  withContext: <T extends ElementType, F extends string = never>(
    Component: T,
    slot: SlotNameOf<R>,
    options?: JsxFactoryOptions<ComponentProps<T>, F> | undefined
  ) => SlotRecipeConsumerComponent<T, F>
  PropsProvider: ContextProviderComponent<Partial<SlotRecipePropsOf<R>> & DataAttrs>
  usePropsContext: () => SlotRecipePropsOf<R> | undefined
  useClassNames: () => Accessor<Record<SlotNameOf<R>, string>>
}";

fn factory_name(ctx: CodegenContext<'_>) -> String {
    ctx.jsx_factory().to_owned()
}

fn style_props(ctx: CodegenContext<'_>) -> JsxStylePropsConfig {
    ctx.config.jsx_style_props.unwrap_or_default()
}
