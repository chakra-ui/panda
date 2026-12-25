import { existsSync, readFileSync, readdirSync, realpathSync } from 'node:fs'
import { basename, dirname, join, resolve } from 'node:path'
import { glob } from 'tinyglobby'
import { parse } from 'yaml'
import { getContextFilename } from './core'
import { createPandaPlugin, type PandaPlugin } from './plugin'

function hasPandaConfig(dir: string): boolean {
  return readdirSync(dir).some((file) => /^panda\.config\.[cm]?[jt]s$/.test(file))
}

function loadError(path: string, cause: unknown): Error {
  return new Error(`Failed to load ${path}. ${cause instanceof Error ? cause.message : cause}`, { cause })
}

function readManifest(path: string, parseText: (text: string) => any) {
  if (!existsSync(path)) return
  try {
    return parseText(readFileSync(path, 'utf8').replace(/^\uFEFF/, ''))
  } catch (cause) {
    throw loadError(path, cause)
  }
}

function workspacePatterns(root: string): string[] {
  const pnpm = readManifest(join(root, 'pnpm-workspace.yaml'), parse)
  const workspaces = readManifest(join(root, 'package.json'), JSON.parse)?.workspaces
  return [pnpm?.packages ?? workspaces?.packages ?? workspaces]
    .flat()
    .filter((pattern) => typeof pattern === 'string')
    .map((pattern) => pattern.replace(/^(!?)(?:\.?\/)+/, '$1').replace(/\/+$/, ''))
}

async function findPackageProjects(root: string): Promise<string[]> {
  const manifests = await glob(
    workspacePatterns(root).map((pattern) => `${pattern}/package.json`),
    { cwd: root, expandDirectories: false, followSymbolicLinks: false, ignore: ['**/node_modules/**', '**/.git/**'] },
  )
  const dirs = new Set(manifests.map((manifest) => realpathSync.native(dirname(join(root, manifest)))))
  return [...dirs].filter((dir) => dir !== root && hasPandaConfig(dir))
}

async function loadProject(dir: string): Promise<[string, PandaPlugin]> {
  try {
    return [dir, await createPandaPlugin({ cwd: dir })]
  } catch (cause) {
    throw loadError(`the Panda config in ${dir}`, cause)
  }
}

function createRealDirResolver() {
  const cache = new Map<string, string>()
  return function realDir(dir: string): string {
    const cached = cache.get(dir)
    if (cached) return cached
    if (!existsSync(dir) && dir !== dirname(dir)) return join(realDir(dirname(dir)), basename(dir))
    const real = realpathSync.native(dir)
    cache.set(dir, real)
    return real
  }
}

export async function workspacePlugin(cwd: string): Promise<PandaPlugin> {
  const root = realpathSync.native(cwd)
  const packages = await findPackageProjects(root)
  if (!packages.length) return createPandaPlugin({ cwd })

  const dirs = hasPandaConfig(root) ? [...packages, root] : packages
  const projects = new Map(await Promise.all(dirs.map(loadProject)))
  const realDir = createRealDirResolver()

  function closestProject(dir: string): PandaPlugin | undefined {
    const project = projects.get(dir)
    const parent = dirname(dir)
    return project || parent === dir ? project : closestProject(parent)
  }

  const [{ rules }] = projects.values()
  return {
    rules: Object.fromEntries(
      Object.entries(rules).map(([name, { meta }]) => [
        name,
        {
          meta,
          create(context) {
            const filename = getContextFilename(context)
            const path = resolve(context.cwd ?? cwd, filename)
            const dir = realDir(dirname(path))
            const project = closestProject(dir)
            if (!project) return {}

            const physicalFilename = join(dir, basename(path))
            return project.rules[name].create(
              physicalFilename === filename
                ? context
                : Object.create(context, { physicalFilename: { value: physicalFilename } }),
            )
          },
        },
      ]),
    ),
  }
}
