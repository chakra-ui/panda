import { dirname, isAbsolute } from 'node:path'
import { pathToFileURL } from 'node:url'
import type { Plugin } from 'rolldown'

const scriptFileRe = /\.[cm]?[jt]sx?$/

const importMetaNames = {
  url: '__panda_import_meta_url',
  dirname: '__panda_import_meta_dirname',
  filename: '__panda_import_meta_filename',
}

/**
 * Point `import.meta.url`, `import.meta.dirname` and `import.meta.filename` in each bundled module at its source
 * file, so the resolved config sees the real path rather than the bundle output's.
 */
export function importMetaPlugin(): Plugin {
  return {
    name: 'panda-import-meta',
    options(options) {
      const define = Object.fromEntries(
        Object.entries(importMetaNames).map(([key, name]) => [`import.meta.${key}`, name]),
      )
      return { ...options, transform: { ...options.transform, define: { ...define, ...options.transform?.define } } }
    },
    transform(code, id) {
      if (!isAbsolute(id) || !scriptFileRe.test(id) || !code.includes('import.meta')) return
      const values = { url: pathToFileURL(id).href, dirname: dirname(id), filename: id }
      const declarations = Object.entries(importMetaNames)
        .map(([key, name]) => `const ${name} = ${JSON.stringify(values[key as keyof typeof values])};`)
        .join(' ')
      const hashbang = /^#!.*\n?/.exec(code)?.[0] ?? ''
      return { code: `${hashbang}${declarations} ${code.slice(hashbang.length)}`, map: null }
    },
  }
}

const sideEffectImportRe = /^[ \t]*import[ \t]*(['"])([^'"\n]+)\1/gm
const nodeModulesRe = /[\\/]node_modules[\\/]/

/**
 * Keep `import 'x'` in the user's own files even when `x` declares `sideEffects: false`,
 * since that import exists only to run it.
 */
export function sideEffectImportsPlugin(): Plugin {
  const importsByFile = new Map<string, Set<string>>()
  return {
    name: 'panda-side-effect-imports',
    transform(code, id) {
      if (nodeModulesRe.test(id) || !code.includes('import')) return
      const specifiers = new Set(Array.from(code.matchAll(sideEffectImportRe), (match) => match[2]))
      if (specifiers.size > 0) importsByFile.set(id, specifiers)
    },
    async resolveId(source, importer) {
      if (!importer || !importsByFile.get(importer)?.has(source)) return
      const resolved = await this.resolve(source, importer, { skipSelf: true })
      return resolved && { ...resolved, moduleSideEffects: true }
    },
  }
}

/**
 * Read `exports.default` from CommonJS packages in the user's own files, as v1 did, even under `"type": "module"`.
 * Rolldown applies Node's stricter interop only to modules that carry a `packageJsonPath`.
 */
export function commonJsInteropPlugin(): Plugin {
  return {
    name: 'panda-commonjs-interop',
    async resolveId(source, importer, options) {
      const resolved = await this.resolve(source, importer, { ...options, skipSelf: true })
      if (!resolved || resolved.external || nodeModulesRe.test(resolved.id)) return resolved
      const { packageJsonPath: _, ...rest } = resolved
      return rest
    },
  }
}
