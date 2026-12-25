import { createPandaPlugin } from './plugin'
import { workspacePlugin } from './workspace'

/**
 * oxlint entry point. oxlint loads this module via dynamic import and reads its
 * default export, so the top-level await below resolves before the plugin runs.
 * Point `.oxlintrc.json` `jsPlugins` at `@pandacss/eslint-plugin/oxlint`.
 *
 * Load configs from the working directory and its workspace packages.
 * `PANDA_CONFIG_PATH` pins all files to one config.
 */
const configPath = process.env.PANDA_CONFIG_PATH
const { rules } = configPath ? await createPandaPlugin({ configPath }) : await workspacePlugin(process.cwd())

// `meta.name` is the oxlint rule prefix, kept as `@pandacss` so rule ids match
// the ESLint flat-config namespace (`@pandacss/no-debug`, …).
export default { meta: { name: '@pandacss' }, rules }
