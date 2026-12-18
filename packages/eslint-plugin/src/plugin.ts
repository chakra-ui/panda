import { Linter, getContextFilename, getContextSource, type LintRuleContextLike } from './core'
import type { Deprecation } from '@pandacss/compiler'
import { SpecIndex, type Project } from '@pandacss/compiler/tooling'
import pkg from '../package.json'
import {
  createExtractionDiagnosticsRule,
  createFileNotIncludedRule,
  createNoDebugRule,
  createNoDeprecatedRule,
  createNoDescendantSelectorsRule,
  createNoDynamicStylingRule,
  createNoImportantRule,
  createNoInvalidTokenPathsRule,
  createNoMarginPropertiesRule,
  createNoPrimitiveTokenRule,
  createConsistentPropertyStyleRule,
  createNoInvalidNestingRule,
  createNoPhysicalPropertiesRule,
  createNoShorthandLonghandMixRule,
  createNoUnsafeTokenFnUsageRule,
  createPreferTextStyleRule,
  createPreferTokenRule,
  createSortPropertiesRule,
  consistentPropertyStyleRuleName,
  extractionDiagnosticsRuleName,
  fileNotIncludedRuleName,
  noDebugRuleName,
  noDeprecatedRuleName,
  noDescendantSelectorsRuleName,
  noDynamicStylingRuleName,
  noImportantRuleName,
  noInvalidNestingRuleName,
  noInvalidTokenPathsRuleName,
  noMarginPropertiesRuleName,
  noPhysicalPropertiesRuleName,
  noPrimitiveTokenRuleName,
  noShorthandLonghandMixRuleName,
  noUnsafeTokenFnUsageRuleName,
  preferTextStyleRuleName,
  preferTokenRuleName,
  sortPropertiesRuleName,
} from './rules'
import type { RuleModuleLike } from './rules/shared'

/** Flat-config plugin meta, shared by every entry point. */
export const pluginMeta = { name: '@pandacss/eslint-plugin', version: pkg.version }

const DOCS_URL = 'https://github.com/chakra-ui/panda/blob/main/packages/eslint-plugin/README.md#rules'

export interface PandaPluginOptions {
  cwd?: string
  configPath?: string
  linter?: Linter
}

export interface PandaProject {
  linter: Linter
  project: Project
}

export interface PandaPlugin {
  rules: Record<string, RuleModuleLike>
}

/** Preload one Panda project (config load + compiler) for a `(cwd, configPath)`. */
export async function loadPandaProject(options: PandaPluginOptions = {}): Promise<PandaProject> {
  const linter = options.linter ?? new Linter()
  const project = await linter.getProject({
    cwd: options.cwd ?? process.cwd(),
    settings: options.configPath ? { panda: { configPath: options.configPath } } : {},
  })
  return { linter, project }
}

// CSS-wide keywords (and `currentColor`/`transparent` when not defined as
// tokens) pass through resolution raw but aren't hardcoded values.
const RAW_VALUE_KEYWORDS = new Set([
  'inherit',
  'initial',
  'unset',
  'revert',
  'revert-layer',
  'none',
  'auto',
  'currentcolor',
  'transparent',
])

/** Hardcoded: resolves to neither a token nor a CSS custom property. */
function hardcodedValueClassifier(compiler: Project['compiler']): (prop: string, value: string) => boolean {
  const cache = new Map<string, boolean>()
  return (prop: string, value: string) => {
    const key = `${prop}\0${value}`
    const cached = cache.get(key)
    if (cached !== undefined) return cached

    let result = false
    if (!RAW_VALUE_KEYWORDS.has(value.trim().toLowerCase())) {
      const resolved = compiler.resolveUtilityValue({ prop, value })
      result =
        resolved !== null && resolved.tokens.length === 0 && !String(resolved.cssValue).trimStart().startsWith('var(')
    }
    cache.set(key, result)
    return result
  }
}

/** Recipe name → deprecation, merged across recipes and slot recipes. */
function recipeDeprecations(spec: ReturnType<Project['compiler']['spec']>): Record<string, Deprecation> {
  const out: Record<string, Deprecation> = {}
  for (const recipe of Object.values(spec.recipes)) {
    if (recipe.deprecated !== undefined) out[recipe.name] = recipe.deprecated
  }
  for (const recipe of Object.values(spec.slotRecipes)) {
    if (recipe.deprecated !== undefined) out[recipe.name] = recipe.deprecated
  }
  return out
}

/** Pattern name → deprecation. */
function patternDeprecations(spec: ReturnType<Project['compiler']['spec']>): Record<string, Deprecation> {
  const out: Record<string, Deprecation> = {}
  for (const pattern of Object.values(spec.patterns)) {
    if (pattern.deprecated !== undefined) out[pattern.name] = pattern.deprecated
  }
  return out
}

/** Bind every rule to an already-loaded project so rule visitors stay synchronous. */
export function bindRules(linter: Linter, project: Project): Record<string, RuleModuleLike> {
  const spec = project.compiler.spec()
  const specIndex = new SpecIndex(spec)
  const categoryOf = (prop: string) => specIndex.resolveTokenCategoryForProperty(prop)
  const isHardcodedValue = hardcodedValueClassifier(project.compiler)
  const suggest = (prop: string, value: string) => project.compiler.suggestTokens(prop, value)
  const resolveValue = (prop: string, value: string) => {
    const resolved = project.compiler.resolveUtilityValue({ prop, value })
    return resolved ? String(resolved.cssValue) : undefined
  }
  const suggestSemanticTokens = (path: string) => project.compiler.suggestSemanticTokens(path)
  const inspect = (context: LintRuleContextLike) =>
    linter.inspectProject(project, getContextFilename(context), getContextSource(context))

  const rules: Record<string, RuleModuleLike> = {
    [extractionDiagnosticsRuleName]: createExtractionDiagnosticsRule({ inspect }),
    [fileNotIncludedRuleName]: createFileNotIncludedRule({
      inspect,
      isSourceFile: (path: string) => project.compiler.isSourceFile(path),
    }),
    [noInvalidTokenPathsRuleName]: createNoInvalidTokenPathsRule({ inspect }),
    [noInvalidNestingRuleName]: createNoInvalidNestingRule({ inspect }),
    [noDynamicStylingRuleName]: createNoDynamicStylingRule({ inspect }),
    [noDeprecatedRuleName]: createNoDeprecatedRule({
      inspect,
      tokens: spec.tokens.deprecated,
      utilities: spec.utilities.deprecated,
      recipes: recipeDeprecations(spec),
      patterns: patternDeprecations(spec),
    }),
    [noDebugRuleName]: createNoDebugRule({ inspect }),
    // `recommended` scopes prefer-token to colors (the old `no-hardcoded-color`).
    [preferTokenRuleName]: createPreferTokenRule({ inspect, categoryOf, isHardcodedValue, suggest }),
    [noPrimitiveTokenRuleName]: createNoPrimitiveTokenRule({ inspect, suggestSemanticTokens }),
    [noUnsafeTokenFnUsageRuleName]: createNoUnsafeTokenFnUsageRule({ inspect, resolveValue }),
    // Opt-in style/enforcement rules (not in `recommended`).
    [noImportantRuleName]: createNoImportantRule({ inspect }),
    [noDescendantSelectorsRuleName]: createNoDescendantSelectorsRule({ inspect }),
    [noMarginPropertiesRuleName]: createNoMarginPropertiesRule({ inspect }),
    [noPhysicalPropertiesRuleName]: createNoPhysicalPropertiesRule({ inspect }),
    [noShorthandLonghandMixRuleName]: createNoShorthandLonghandMixRule({ inspect }),
    [consistentPropertyStyleRuleName]: createConsistentPropertyStyleRule({
      inspect,
      shorthands: spec.utilities.shorthands,
    }),
    [preferTextStyleRuleName]: createPreferTextStyleRule({ inspect }),
    [sortPropertiesRuleName]: createSortPropertiesRule({ inspect, spec }),
  }

  // Editor "see docs" links point at the package README rules section.
  for (const rule of Object.values(rules)) {
    rule.meta.docs.url = DOCS_URL
  }
  return rules
}

export async function createPandaPlugin(options: PandaPluginOptions = {}): Promise<PandaPlugin> {
  const { linter, project } = await loadPandaProject(options)
  return { rules: bindRules(linter, project) }
}
