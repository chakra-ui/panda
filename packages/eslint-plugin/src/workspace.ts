import { existsSync, readFileSync, realpathSync } from 'node:fs'
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from 'node:path'
import { createProjectFromLoadedConfig } from '@pandacss/compiler/tooling'
import { findConfig, loadConfig, type LoadConfigResult } from '@pandacss/config'
import { Linter, getContextFilename } from './core'
import { bindRules, createPandaPlugin, type PandaPlugin } from './plugin'

function loadError(path: string, cause: unknown) {
  return new Error(`Failed to load ${path}. ${cause instanceof Error ? cause.message : cause}`, { cause })
}

async function workspaceDirs(cwd: string) {
  let manifest = join(cwd, 'pnpm-workspace.yaml')
  const pnpm = existsSync(manifest)
  let patterns: unknown
  try {
    if (pnpm) {
      const { parse } = await import('yaml')
      patterns = parse(readFileSync(manifest, 'utf8'))?.packages
    }
    if (patterns == null) {
      manifest = join(cwd, 'package.json')
      if (existsSync(manifest)) {
        const { workspaces } = JSON.parse(readFileSync(manifest, 'utf8').replace(/^\uFEFF/, ''))
        patterns = workspaces?.packages ?? workspaces
      }
    }
  } catch (cause) {
    throw loadError(manifest, cause)
  }
  if (patterns == null) return pnpm ? [] : undefined
  if (!Array.isArray(patterns) || !patterns.every((pattern) => typeof pattern === 'string' && pattern.trim())) {
    throw new Error(`Expected a list of workspace patterns in ${manifest}.`)
  }
  if (!patterns.length) return []

  // Match manifests so !packages/foo excludes just that package, while !packages/foo/** excludes its children too.
  const manifests = patterns
    .filter((pattern) => !isAbsolute(pattern) && !pattern.split(/[\\/]/).includes('..'))
    .map((pattern) => pattern.replace(/\/$/, '') + '/package.json')
  const { glob } = await import('tinyglobby')
  const files = await glob(manifests, {
    cwd,
    expandDirectories: false,
    followSymbolicLinks: false,
    ignore: ['**/node_modules/**', '**/.git/**'],
  })
  return files.map((file) => dirname(resolve(cwd, file))).filter((dir) => dir !== cwd)
}

export async function workspacePlugin(cwd: string): Promise<PandaPlugin> {
  const root = realpathSync.native(cwd)
  const dirs = await workspaceDirs(root)
  if (!dirs) return createPandaPlugin({ cwd })

  const configs = new Map<string, string>()
  // Check the root last so a workspace with no projects keeps Panda's missing-config error.
  for (const dir of [...dirs, root]) {
    // A literal glob prefix can still pass through a directory symlink.
    if (dir !== root && realpathSync.native(dir) !== dir) continue
    try {
      const path = findConfig({ cwd: dir, searchParents: false })
      const target = relative(root, realpathSync.native(path))
      if (target === '..' || isAbsolute(target) || target.startsWith('..' + sep)) {
        throw new Error(`Panda config ${path} points outside the workspace.`)
      }
      configs.set(dir, path)
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'ERR_PANDA_CONFIG_NOT_FOUND' || (dir === root && !configs.size)) {
        throw error
      }
    }
  }

  // Share one iterator so at most four config bundles are in flight.
  const projects = new Map<string, LoadConfigResult | PandaPlugin>()
  const pending = configs.entries()
  async function loadConfigs() {
    for (const [dir, configPath] of pending) {
      try {
        projects.set(dir, await loadConfig({ cwd: dir, file: configPath }))
      } catch (cause) {
        throw loadError(configPath, cause)
      }
    }
  }
  await Promise.all(Array.from({ length: Math.min(4, configs.size) }, loadConfigs))

  // Only one compiler is needed for rule metadata. Bind the others when their first file is linted.
  const linter = new Linter()
  function pluginFor(dir: string): PandaPlugin {
    const loaded = projects.get(dir)!
    if ('rules' in loaded) return loaded
    try {
      const plugin = { rules: bindRules(linter, createProjectFromLoadedConfig(loaded)) }
      projects.set(dir, plugin)
      return plugin
    } catch (cause) {
      throw loadError(loaded.path, cause)
    }
  }
  const [first] = configs.keys()
  if (configs.size === 1 && first === root) return pluginFor(root)

  const owners = new Map<string, { dir: string; plugin?: PandaPlugin }>()
  function select(dir: string) {
    const cached = owners.get(dir)
    if (cached) return cached

    // Editors can lint a new file before its directory exists.
    const physical = existsSync(dir) ? realpathSync.native(dir) : dir
    let parent = physical
    while (!projects.has(parent) && parent !== root && parent !== dirname(parent)) parent = dirname(parent)
    const owner = { dir: physical, plugin: projects.has(parent) ? pluginFor(parent) : undefined }
    owners.set(dir, owner)
    return owner
  }

  const rules: PandaPlugin['rules'] = {}
  for (const [name, rule] of Object.entries(pluginFor(first).rules)) {
    rules[name] = {
      meta: rule.meta,
      create(context) {
        const filename = getContextFilename(context)
        if (filename === '-' || filename.startsWith('<') || filename.includes('\0')) return {}
        if (!isAbsolute(filename) && /^[a-z][\w+.-]*:/i.test(filename)) return {}
        const path = resolve(context.cwd ?? cwd, filename)
        const dir = dirname(path)
        const owner = select(dir)
        if (!owner.plugin) return {}

        // Pass the same absolute path to inspection and file-not-included. Oxlint contexts have inherited getters.
        const absolute = dir === owner.dir ? path : join(owner.dir, basename(path))
        const ctx = filename === absolute ? context : Object.create(context, { physicalFilename: { value: absolute } })
        return owner.plugin.rules[name].create(ctx)
      },
    }
  }
  return { rules }
}
