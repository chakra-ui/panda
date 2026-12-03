use super::jsx_helper::{type_import, value_import};
use crate::{CodegenContext, ImportDecl, Item, Module, RuntimeImport};

pub(super) fn module(
    ctx: CodegenContext<'_>,
    factory: &str,
    component: &str,
    upper: &str,
) -> Module {
    Module::new()
        .with_import(value_import(
            &["createComponent", "merge", "omit"],
            "solid-js",
        ))
        .with_import(value_import(&["Dynamic"], "@solidjs/web"))
        .with_import(ImportDecl::value(
            ["cx", "cva"],
            &ctx.runtime_import(RuntimeImport::CssIndex, "../css/index"),
        ))
        .with_import(ImportDecl::value(
            ["normalizeHTMLProps"],
            &ctx.runtime_import(RuntimeImport::Helpers, "../helpers"),
        ))
        .with_import(ImportDecl::value(
            [
                "composeCvaFn",
                "composeShouldForwardProps",
                "getDisplayName",
                "serializeSplitStyles",
                "splitStyleProps",
            ],
            "./helper",
        ))
        .with_import(ImportDecl::value(["isCssProperty"], "./is-valid-prop"))
        .with_import(type_import(&["Component"], "solid-js"))
        .with_import(type_import(&["ValidComponent"], "@solidjs/web"))
        .with_import(type_import(
            &["JsxRecipeFn", "ShouldForwardProp", "StyledMarkers"],
            "./helper",
        ))
        .with_import(type_import(&["RecipeDefinition"], "../types/recipe"))
        .with_import(type_import(&[upper], "../types/jsx"))
        .with_item(Item::typed_source(
            SOLID_V2_FACTORY_SOURCE
                .replace("__FACTORY__", factory)
                .replace("__COMPONENT__", component)
                .replace("__UPPER__", upper),
        ))
}

const SOLID_V2_FACTORY_SOURCE: &str = r"type Props = Record<string, unknown>

interface StyledOptions {
  shouldForwardProp?: ShouldForwardProp
  forwardProps?: readonly string[]
  dataAttr?: boolean
  defaultProps?: Props | (() => Props)
}

type StyledBase = ValidComponent & StyledMarkers & { __base__?: ValidComponent }

type StyledComponentFn = Component<Props> & StyledMarkers & { displayName?: string }

type RecipeInput = JsxRecipeFn | Props

function withDefaults(defaults: Props, props: Props): Props {
  const fallback: Props = {}
  for (const key of Object.keys(defaults)) {
    Object.defineProperty(fallback, key, { enumerable: true, get: () => (props[key] === undefined ? defaults[key] : props[key]) })
  }
  return merge(props, fallback)
}

function toClass(value: unknown): string | undefined {
  if (!value) return undefined
  if (typeof value === 'string') return value
  if (Array.isArray(value)) return cx(...value.map(toClass))
  if (typeof value === 'object') return cx(...Object.keys(value).map((key) => ((value as Props)[key] ? key : undefined)))
  return undefined
}

const localKeys = new Set(['as', 'unstyled', 'class', 'className'])
const htmlKeys = new Set<string>(normalizeHTMLProps.keys)

function styledFn(element: StyledBase, configOrCva: RecipeInput = {}, options: StyledOptions = {}): StyledComponentFn {
  const cvaFn = configOrCva.__cva__ || configOrCva.__recipe__ ? configOrCva as JsxRecipeFn : cva(configOrCva as RecipeDefinition) as unknown as JsxRecipeFn
  const __cvaFn__ = composeCvaFn(element.__cva__, cvaFn)
  const getRaw = __cvaFn__.__memoizedRaw__ || __cvaFn__.raw
  const variantKeys = __cvaFn__.variantKeys
  const variantSet = new Set(variantKeys)
  const forwardFn = options.shouldForwardProp || ((prop: string) => !variantSet.has(prop) && !isCssProperty(prop))
  const forwardProps = options.forwardProps
  const forwardPropSet = forwardProps?.length ? new Set(forwardProps) : void 0
  const shouldForwardProp = forwardPropSet
    ? (prop: string) => forwardPropSet.has(prop) || forwardFn(prop, variantKeys)
    : (prop: string) => forwardFn(prop, variantKeys)

  const getDefaultProps = (): Props => {
    const dataProps: Props = options.dataAttr && configOrCva.__name__ ? { 'data-recipe': configOrCva.__name__ } : {}
    const defaults = typeof options.defaultProps === 'function' ? options.defaultProps() : options.defaultProps
    return Object.assign(dataProps, defaults)
  }

  const __shouldForwardProps__ = composeShouldForwardProps(element, shouldForwardProp)
  const __base__: ValidComponent = element.__base__ || element

  const isOwnKey = (key: string) => localKeys.has(key) || htmlKeys.has(key)
  const isStyleKey = (key: string) => !isOwnKey(key) && !__shouldForwardProps__(key) && (variantSet.has(key) || isCssProperty(key))

  const __COMPONENT__ = (props: Props) => {
    const mergedProps = withDefaults(getDefaultProps(), props)
    const elementProps = omit(mergedProps, (key) => typeof key === 'string' && (isOwnKey(key) || isStyleKey(key)))
    const htmlProps = omit(mergedProps, (key) => typeof key !== 'string' || !htmlKeys.has(key))

    const classes = () => {
      const variantProps: Props = {}
      const styleProps: Props = {}
      for (const key of Object.keys(mergedProps)) {
        if (!isStyleKey(key)) continue
        if (variantSet.has(key)) variantProps[key] = mergedProps[key]
        else styleProps[key] = mergedProps[key]
      }
      const [propStyles, cssStyles] = splitStyleProps(styleProps)
      const hasStyles = propStyles || cssStyles !== void 0
      if (mergedProps.unstyled) return cx(hasStyles && serializeSplitStyles(propStyles, cssStyles), toClass(mergedProps.class), mergedProps.className as string)
      if (configOrCva.__recipe__) {
        const compoundVariantClasses = __cvaFn__.__getCompoundVariantClasses__?.(variantProps)
        return cx(
          __cvaFn__(variantProps, false),
          compoundVariantClasses,
          hasStyles && serializeSplitStyles(propStyles, cssStyles),
          toClass(mergedProps.class),
          mergedProps.className as string,
        )
      }
      return cx(
        hasStyles ? serializeSplitStyles(propStyles, cssStyles, getRaw(variantProps)) : __cvaFn__(variantProps),
        toClass(mergedProps.class),
        mergedProps.className as string,
      )
    }

    return createComponent(
      Dynamic as Component<Props>,
      merge(elementProps, () => normalizeHTMLProps(htmlProps), {
        get component() {
          return (mergedProps.as ?? __base__) as ValidComponent
        },
        get class() {
          return classes()
        },
      }),
    )
  }

  const name = getDisplayName(__base__ as Parameters<typeof getDisplayName>[0])
  __COMPONENT__.displayName = `__FACTORY__.${name}`
  __COMPONENT__.__cva__ = __cvaFn__
  __COMPONENT__.__base__ = __base__
  __COMPONENT__.__shouldForwardProps__ = shouldForwardProp

  return __COMPONENT__
}

function createJsxFactory(): __UPPER__ {
  const cache = new Map<PropertyKey, StyledComponentFn>()
  return new Proxy(styledFn, {
    apply(_, __, args) {
      return styledFn(...args as Parameters<typeof styledFn>)
    },
    get(_, el) {
      if (!cache.has(el)) cache.set(el, styledFn(el as StyledBase))
      return cache.get(el)
    },
  }) as unknown as __UPPER__
}

export const __FACTORY__: __UPPER__ = /* @__PURE__ */ createJsxFactory()";
