import { readdirSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { PandaError } from './error'

const configFiles = new Set([
  'panda.config.ts',
  'panda.config.js',
  'panda.config.mts',
  'panda.config.mjs',
  'panda.config.cts',
  'panda.config.cjs',
])

const isPandaConfig = (file: string) => configFiles.has(file)

function findUp(cwd: string, searchParents: boolean): string | undefined {
  let dir = resolve(cwd)

  while (true) {
    let entries: string[]
    try {
      entries = readdirSync(dir)
    } catch {
      entries = []
    }

    const match = entries.find(isPandaConfig)
    if (match) return resolve(dir, match)

    const parent = dirname(dir)
    if (!searchParents || parent === dir) return undefined
    dir = parent
  }
}

/** Locate a Panda config. Set `searchParents` to false to check only `cwd`. */
export function findConfig(options: { cwd: string; file?: string; searchParents?: boolean }): string {
  const { cwd, file, searchParents = true } = options

  if (file) {
    return resolve(cwd, file)
  }

  const configPath = findUp(cwd, searchParents)

  if (!configPath) {
    throw new PandaError(
      'CONFIG_NOT_FOUND',
      'Cannot find config file `panda.config.{ts,js,mjs,mts}`. Did you forget to run `panda init`?',
    )
  }

  return configPath
}
