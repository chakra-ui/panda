import { realpathSync } from 'node:fs'

const nodeModulesRe = /[\\/]node_modules[\\/]/

export function resolveWatchPath(path: string): string {
  if (!nodeModulesRe.test(path)) return path
  try {
    return realpathSync(path)
  } catch {
    return path
  }
}
