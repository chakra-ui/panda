use pandacss_config::{JsxStylePropsConfig, PatternConfig};

use super::jsx_helper::{type_import, value_import};
use crate::{CodegenContext, ImportDecl, Item, Module, RuntimeImport};

pub(super) fn module(ctx: CodegenContext<'_>, name: &str, pattern: &PatternConfig) -> Module {
    let factory = ctx.jsx_factory().to_owned();
    let meta = ctx.pattern_jsx_meta(name, pattern);
    let keys = pattern.properties.keys().cloned().collect::<Vec<_>>();
    let keys = serde_json::to_string(&keys).expect("pattern keys serialize");
    let mode = ctx.config.jsx_style_props.unwrap_or_default();

    let mut module = Module::new()
        .with_import(value_import(
            &["createComponent", "merge", "omit"],
            "solid-js",
        ))
        .with_import(value_import(
            &[meta.raw_name.as_str()],
            &format!("../patterns/{}", meta.stem),
        ))
        .with_import(value_import(&[factory.as_str()], "./factory"))
        .with_import(type_import(&["Component"], "solid-js"))
        .with_import(type_import(
            &[meta.props_name.as_str()],
            &format!("../patterns/{}", meta.stem),
        ))
        .with_import(type_import(&[meta.html_props.as_str()], "../types/jsx"))
        .with_import(type_import(&["DistributiveOmit"], "../types/system"));

    if matches!(mode, JsxStylePropsConfig::Minimal) {
        module = module.with_import(ImportDecl::value(
            ["mergeCss"],
            &ctx.runtime_import(RuntimeImport::CssCss, "../css/css"),
        ));
    }

    let style = &meta.raw_name;
    let merged = match mode {
        JsxStylePropsConfig::All => {
            format!(
                "merge(() => {style}(patternProps() as Parameters<typeof {style}>[0]) as Record<string, unknown>, restProps)"
            )
        }
        JsxStylePropsConfig::Minimal => format!(
            "merge(restProps, {{ get css() {{ return mergeCss({style}(patternProps() as Parameters<typeof {style}>[0]), props.css) }} }})"
        ),
        JsxStylePropsConfig::None => {
            format!(
                "merge(restProps, {{ get css() {{ return {style}(patternProps() as Parameters<typeof {style}>[0]) }} }})"
            )
        }
    };

    module.with_item(Item::typed_source(format!(
        r"export interface {component_props} extends {props_name}, DistributiveOmit<{html_props}<{jsx_element:?}>, {omit_keys}> {{}}

const {jsx_name}Keys = {keys} as const

export const {jsx_name}: Component<{component_props}> = function {jsx_name}(props: {component_props}) {{
  const restProps = omit(props, ...{jsx_name}Keys)
  const patternProps = () => {{
    const picked: Record<string, unknown> = {{}}
    for (const key of {jsx_name}Keys) if (key in props) picked[key] = props[key]
    return picked
  }}
  return createComponent({factory}[{jsx_element:?}] as Component<Record<string, unknown>>, {merged} as Record<string, unknown>)
}}",
        component_props = meta.component_props,
        props_name = meta.props_name,
        html_props = meta.html_props,
        jsx_element = meta.jsx_element,
        omit_keys = meta.omit_keys,
        jsx_name = meta.jsx_name,
    )))
}
