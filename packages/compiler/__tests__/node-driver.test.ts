import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  symlinkSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { createNodeDriver } from '../src'
import type { RawCompiler } from '../src/types'
import { createProject } from './test-utils'

const CONFIG = `import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

export default {
  outdir: 'styled-system',
  forceImportExtension: true,
  include: ['**/*.tsx'],
  exclude: ['**/generated/**'],
  plugins: [
    {
      name: 'host',
      hooks: {
        'codegen:prepare': ({ artifacts, outdir, cwd }) => {
          writeFileSync(join(cwd, 'codegen-prepare.json'), JSON.stringify({ count: artifacts.length, outdir }))
          return [
            ...artifacts,
            {
              id: 'custom',
              files: [{ path: 'prepared.txt', code: 'prepared', dependencies: [] }],
            },
          ]
        },
        'codegen:done': ({ files, outdir, cwd }) => {
          writeFileSync(join(cwd, 'codegen-done.json'), JSON.stringify({ files, outdir }))
        },
        'cssgen:done': ({ artifact, content, path, cwd }) => {
          const target = join(cwd, 'cssgen-done.json')
          const prev = existsSync(target) ? JSON.parse(readFileSync(target, 'utf8')) : []
          prev.push({ artifact, bytes: content.length, path: path ?? null })
          writeFileSync(target, JSON.stringify(prev))
        },
      },
    },
  ],
  importMap: {
    css: ['@panda/css'],
    recipe: ['@panda/recipes'],
    pattern: ['@panda/patterns'],
    jsx: ['@panda/jsx'],
    tokens: ['@panda/tokens'],
  },
  patterns: {
    stack: {
      properties: { gap: {} },
      defaultValues: { gap: '4' },
      transform(props) {
        return { display: 'flex', gap: props.gap }
      },
    },
  },
}
`

function writeFileTree(root: string, files: Record<string, string>): void {
  for (const [path, content] of Object.entries(files)) {
    const target = join(root, path)
    mkdirSync(dirname(target), { recursive: true })
    writeFileSync(target, content)
  }
}

async function captureDesignSystemError(promise: Promise<unknown>) {
  const error = await promise.then(
    () => {
      throw new Error('Expected design-system loading to fail')
    },
    (reason: unknown) => reason,
  )
  const value = error as {
    message?: string
    diagnostics?: Array<{ code: string; severity: string; message: string; help?: string[] }>
  }
  const normalizeVersion = (message: string | undefined) =>
    message?.replace(/; the consumer uses .*\.$/, '; the consumer uses <version>.')

  return {
    diagnostics: value.diagnostics?.map(({ code, severity, message, help }) => ({
      code,
      help,
      message: normalizeVersion(message),
      severity,
    })),
    message: normalizeVersion(value.message),
  }
}

describe('createNodeDriver', () => {
  let dir: string

  beforeAll(() => {
    dir = mkdtempSync(join(tmpdir(), 'panda-driver-'))
    writeFileTree(dir, {
      'panda.config.ts': CONFIG,
      'App.tsx': "import { css } from '@panda/css'; css({ color: 'red' })",
    })
  })

  afterAll(() => {
    rmSync(dir, { recursive: true, force: true })
  })

  it('scans the project via the fs engine and compiles the stylesheet', async () => {
    const driver = await createNodeDriver({ cwd: dir })

    expect(driver.scan()).toHaveLength(1)
    expect(driver.parseFiles().map((report) => ({ ...report, path: report.path.replace(`${dir}/`, '') })))
      .toMatchInlineSnapshot(`
        [
          {
            "path": "App.tsx",
            "cssCalls": 1,
            "cvaCalls": 0,
            "svaCalls": 0,
            "jsxUsages": 0,
            "diagnostics": [],
          },
        ]
      `)
    expect(driver.cssgen().css).toContain('red')
  })

  it('re-extracts importers when a folded token file changes', async () => {
    const watchDir = mkdtempSync(join(tmpdir(), 'panda-driver-cross-file-'))
    try {
      writeFileTree(watchDir, {
        'panda.config.ts': `export default {
          include: ['**/*.{ts,tsx}'],
          importMap: { css: ['@panda/css'] },
        }`,
        'App.tsx': "import { brand } from './tokens'; import { css } from '@panda/css'; css({ color: brand })",
        'ViaBarrel.tsx':
          "import { brand } from './barrel'; import { css } from '@panda/css'; css({ backgroundColor: brand })",
        'barrel.ts': "export { brand } from './tokens'",
        'tokens.ts': "export const brand = 'red'",
      })
      const driver = await createNodeDriver({ cwd: watchDir })
      driver.parseFiles()
      expect(driver.cssgen().css).toContain('red')

      const tokens = driver.scan().find((path) => path.endsWith('tokens.ts'))
      expect(tokens).toBeDefined()

      writeFileSync(tokens!, "export const brand = 'blue'")
      expect(driver.applyChange({ path: tokens!, kind: 'change' })).toBe(true)
      const css = driver.cssgen().css
      expect(css).toContain('color: blue')
      expect(css).toContain('background-color: blue')

      rmSync(tokens!)
      expect(driver.applyChange({ path: tokens!, kind: 'unlink' })).toBe(true)
    } finally {
      rmSync(watchDir, { recursive: true, force: true })
    }
  })

  it('re-extracts importers when a token module outside the source globs changes', async () => {
    const watchDir = mkdtempSync(join(tmpdir(), 'panda-driver-cross-file-outside-'))
    try {
      writeFileTree(watchDir, {
        'panda.config.ts': `export default {
          include: ['**/*.tsx'],
          importMap: { css: ['@panda/css'] },
        }`,
        'App.tsx': "import { brand } from './tokens'; import { css } from '@panda/css'; css({ color: brand })",
        'tokens.ts': "export const brand = 'red'",
      })
      const driver = await createNodeDriver({ cwd: watchDir })
      driver.parseFiles()
      expect(driver.cssgen().css).toContain('red')

      const tokens = join(watchDir, 'tokens.ts')
      expect(driver.isSourceFile(tokens)).toBe(false)

      writeFileSync(tokens, "export const brand = 'blue'")
      expect(driver.applyChange({ path: tokens, kind: 'change' })).toBe(true)
      expect(driver.compiler.getFile(tokens)).toBeNull()
      expect(driver.cssgen().css).toContain('color: blue')

      writeFileSync(tokens, "export const brand = 'green'")
      expect(driver.applyChange({ path: tokens, kind: 'change', content: "export const brand = 'green'" })).toBe(true)
      expect(driver.cssgen().css).toContain('color: green')
    } finally {
      rmSync(watchDir, { recursive: true, force: true })
    }
  })

  it('re-extracts an importer when a missing token module is created', async () => {
    const watchDir = mkdtempSync(join(tmpdir(), 'panda-driver-cross-file-create-'))
    try {
      writeFileTree(watchDir, {
        'panda.config.ts': `export default {
          include: ['**/*.tsx'],
          importMap: { css: ['@panda/css'] },
        }`,
        'App.tsx': "import { brand } from './tokens'; import { css } from '@panda/css'; css({ color: brand })",
      })
      const driver = await createNodeDriver({ cwd: watchDir })
      driver.parseFiles()
      expect(driver.cssgen().css).not.toContain('color: red')

      const tokens = join(watchDir, 'tokens.ts')
      writeFileSync(tokens, "export const brand = 'red'")
      expect(driver.applyChange({ path: tokens, kind: 'add' })).toBe(true)
      expect(driver.compiler.getFile(tokens)).toBeNull()

      const incrementalCss = driver.cssgen().css
      expect(incrementalCss).toContain('color: red')

      const cold = await createNodeDriver({ cwd: watchDir })
      cold.parseFiles()
      expect(incrementalCss).toBe(cold.cssgen().css)
    } finally {
      rmSync(watchDir, { recursive: true, force: true })
    }
  })

  it('re-extracts an importer when its missing module arrives in a batch', async () => {
    const watchDir = mkdtempSync(join(tmpdir(), 'panda-driver-cross-file-batch-'))
    try {
      writeFileTree(watchDir, {
        'panda.config.ts': `export default {
          include: ['**/*.tsx'],
          importMap: { css: ['@panda/css'] },
        }`,
        'App.tsx': "import { brand } from './tokens'; import { css } from '@panda/css'; css({ color: brand })",
      })
      const driver = await createNodeDriver({ cwd: watchDir })
      driver.parseFiles()

      const other = join(watchDir, 'Other.tsx')
      const tokens = join(watchDir, 'tokens.ts')
      writeFileSync(other, "import { css } from '@panda/css'; css({ margin: '2px' })")
      writeFileSync(tokens, "export const brand = 'red'")
      expect(
        driver.applyChanges([
          { path: other, kind: 'add' },
          { path: tokens, kind: 'add' },
        ]),
      ).toEqual([true, true])

      const incrementalCss = driver.cssgen().css
      expect(incrementalCss).toContain('color: red')
      expect(incrementalCss).toContain('margin: 2px')

      const cold = await createNodeDriver({ cwd: watchDir })
      cold.parseFiles()
      expect(incrementalCss).toBe(cold.cssgen().css)
    } finally {
      rmSync(watchDir, { recursive: true, force: true })
    }
  })

  it('re-extracts importers through the config pattern transform', async () => {
    const watchDir = mkdtempSync(join(tmpdir(), 'panda-driver-cross-file-pattern-'))
    try {
      writeFileTree(watchDir, {
        'panda.config.ts': `export default {
          include: ['**/*.{ts,tsx}'],
          importMap: { pattern: ['@panda/patterns'] },
          patterns: {
            box: {
              properties: { tone: { type: 'string' } },
              transform(props) {
                return { outlineColor: props.tone + '-outline' }
              },
            },
          },
        }`,
        'App.tsx': "import { brand } from './tokens'; import { box } from '@panda/patterns'; box({ tone: brand })",
        'tokens.ts': "export const brand = 'red'",
      })
      const driver = await createNodeDriver({ cwd: watchDir })
      driver.parseFiles()
      expect(driver.cssgen().css).toContain('outline-color: red-outline')

      const tokens = driver.scan().find((path) => path.endsWith('tokens.ts'))!
      writeFileSync(tokens, "export const brand = 'blue'")
      expect(driver.applyChange({ path: tokens, kind: 'change' })).toBe(true)
      expect(driver.cssgen().css).toContain('outline-color: blue-outline')
    } finally {
      rmSync(watchDir, { recursive: true, force: true })
    }
  })

  it('reconciles files removed since the previous parseFiles scan', async () => {
    const rescanDir = mkdtempSync(join(tmpdir(), 'panda-driver-rescan-'))
    try {
      writeFileTree(rescanDir, {
        'panda.config.ts': `export default {
          include: ['**/*.tsx'],
          importMap: { css: ['@panda/css'] },
        }`,
        'a.tsx': "import { css } from '@panda/css'; css({ color: 'red' })",
        'b.tsx': "import { css } from '@panda/css'; css({ color: 'blue' })",
      })
      const driver = await createNodeDriver({ cwd: rescanDir })
      const explicit = join(rescanDir, 'virtual.tsx')
      const explicitSource = "import { css } from '@panda/css'; css({ color: 'green' })"
      driver.compiler.parseFileSource(explicit, explicitSource)

      expect(driver.parseFiles()).toHaveLength(2)
      expect(driver.watchTargets().files).toEqual([join(rescanDir, 'a.tsx'), join(rescanDir, 'b.tsx')])
      expect(driver.compiler.getFile(explicit)).not.toBeNull()
      expect(driver.cssgen().css).toContain('red')
      expect(driver.cssgen().css).toContain('blue')
      expect(driver.cssgen().css).toContain('green')

      expect(driver.parseFiles({ include: ['a.tsx'] })).toHaveLength(1)
      expect(driver.compiler.getFile(join(rescanDir, 'b.tsx'))).not.toBeNull()
      expect(driver.cssgen().css).toContain('blue')

      const targeted = join(rescanDir, 'outside.ts')
      writeFileSync(targeted, "import { css } from '@panda/css'; css({ color: 'orange' })")
      expect(driver.parseFiles({ include: ['outside.ts'] })).toHaveLength(1)
      expect(driver.watchTargets().files).toContain(targeted)
      unlinkSync(targeted)
      expect(driver.applyChange({ path: targeted, kind: 'unlink' })).toBe(true)
      expect(driver.watchTargets().files).not.toContain(targeted)

      const added = join(rescanDir, 'added.tsx')
      writeFileSync(added, "import { css } from '@panda/css'; css({ color: 'purple' })")
      expect(driver.applyChange({ path: added, kind: 'add' })).toBe(true)
      expect(driver.watchTargets().files).toContain(added)
      expect(driver.cssgen().css).toContain('purple')

      const removed = join(rescanDir, 'b.tsx')
      unlinkSync(removed)
      unlinkSync(added)

      expect(driver.parseFiles()).toHaveLength(1)
      expect(driver.watchTargets().files).toEqual([join(rescanDir, 'a.tsx')])
      expect(driver.compiler.getFile(removed)).toBeNull()
      expect(driver.compiler.getFile(added)).toBeNull()
      const incrementalCss = driver.cssgen().css
      expect(incrementalCss).toContain('red')
      expect(incrementalCss).not.toContain('blue')
      expect(incrementalCss).not.toContain('purple')
      expect(incrementalCss).toContain('green')
      expect(driver.compiler.getFile(explicit)).not.toBeNull()

      const cold = await createNodeDriver({ cwd: rescanDir })
      cold.compiler.parseFileSource(explicit, explicitSource)
      cold.parseFiles()
      expect(incrementalCss).toBe(cold.cssgen().css)
    } finally {
      rmSync(rescanDir, { recursive: true, force: true })
    }
  })

  it('runs cssgen:done for string sinks and disk writes', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()
    rmSync(join(dir, 'cssgen-done.json'), { force: true })

    driver.cssgen()
    expect(JSON.parse(readFileSync(join(dir, 'cssgen-done.json'), 'utf8'))).toEqual([
      { artifact: 'styles.css', bytes: expect.any(Number), path: null },
    ])

    rmSync(join(dir, 'cssgen-done.json'), { force: true })
    const written = driver.writeCss({ outfile: 'styled-system/styles.css' })
    expect(JSON.parse(readFileSync(join(dir, 'cssgen-done.json'), 'utf8'))).toEqual([
      { artifact: 'styles.css', bytes: expect.any(Number), path: written.path },
    ])

    rmSync(join(dir, 'cssgen-done.json'), { force: true })
    const layered = driver.writeLayerCss({
      outfile: 'styled-system/minimal.css',
      layers: ['utilities'],
    })
    expect(JSON.parse(readFileSync(join(dir, 'cssgen-done.json'), 'utf8'))).toEqual([
      { artifact: 'styles.layer', bytes: expect.any(Number), path: layered.path },
    ])
  })

  it('writes artifacts under outdir via the engine fs, embedding the user transform', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()

    const written = driver.codegen()
    expect(written.some((path) => path.endsWith(join('patterns', 'stack.js')))).toBe(true)

    const stack = readFileSync(join(dir, 'styled-system', 'patterns', 'stack.js'), 'utf8')
    expect(stack).toContain('display: "flex"')
    expect(stack).toContain('./runtime.js')
    expect(stack).not.toContain('(s) => s')
    expect(readFileSync(join(dir, 'styled-system', 'prepared.txt'), 'utf8')).toBe('prepared')

    const prepare = JSON.parse(readFileSync(join(dir, 'codegen-prepare.json'), 'utf8'))
    expect(prepare.count).toBeGreaterThan(0)
    expect(prepare.outdir).toBe(join(dir, 'styled-system'))

    const done = JSON.parse(readFileSync(join(dir, 'codegen-done.json'), 'utf8'))
    expect(done.outdir).toBe(join(dir, 'styled-system'))
    expect(done.files).toContain(join(dir, 'styled-system', 'patterns', 'stack.js'))
    expect(done.files).toContain(join(dir, 'styled-system', 'prepared.txt'))
  })

  it('skips rewriting unchanged codegen outputs in both native and prepare-hook paths', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()

    driver.codegen()
    const nativeTarget = join(dir, 'styled-system', 'patterns', 'stack.js')
    const preparedTarget = join(dir, 'styled-system', 'prepared.txt')
    const before = {
      native: statSync(nativeTarget).mtimeMs,
      prepared: statSync(preparedTarget).mtimeMs,
    }

    await new Promise((resolve) => setTimeout(resolve, 20))
    driver.codegen()
    const after = {
      native: statSync(nativeTarget).mtimeMs,
      prepared: statSync(preparedTarget).mtimeMs,
    }

    expect(after).toEqual(before)
  })

  it('writes stylesheet output through the driver host', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()

    const result = driver.writeCss({ outfile: 'styled-system/styles.css' })

    expect(result.path).toBe(join(dir, 'styled-system', 'styles.css'))
    expect(result.css).toContain('red')
    expect(readFileSync(result.path, 'utf8')).toBe(result.css)
  })

  it('skips rewriting unchanged stylesheet output through the driver host', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()

    const result = driver.writeCss({ outfile: 'styled-system/styles.css' })
    const before = statSync(result.path).mtimeMs

    await new Promise((resolve) => setTimeout(resolve, 20))
    driver.writeCss({ outfile: 'styled-system/styles.css' })
    const after = statSync(result.path).mtimeMs

    expect(after).toBe(before)
  })

  it('writes split stylesheet output under outdir through the driver host', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()
    rmSync(join(dir, 'cssgen-done.json'), { force: true })

    const result = driver.writeSplitCss()

    expect(result.root).toBe(join(dir, 'styled-system'))
    expect(result.paths).toContain(join(dir, 'styled-system', 'styles.css'))
    expect(result.paths).toContain(join(dir, 'styled-system', 'styles', 'utilities.css'))
    expect(readFileSync(join(dir, 'styled-system', 'styles.css'), 'utf8')).toContain(
      "@import './styles/utilities.css';",
    )
    expect(readFileSync(join(dir, 'styled-system', 'styles', 'utilities.css'), 'utf8')).toContain('red')

    const cssgenDone = JSON.parse(readFileSync(join(dir, 'cssgen-done.json'), 'utf8')) as Array<{
      artifact: string
      path: string | null
    }>
    expect(cssgenDone.every((entry) => entry.artifact === 'styles.split')).toBe(true)
    expect(cssgenDone.map((entry) => entry.path)).toEqual(expect.arrayContaining(result.paths))
  })

  it('carries file diagnostics through every CSS output method', async () => {
    const diagnosticsDir = mkdtempSync(join(tmpdir(), 'panda-driver-diagnostics-'))
    try {
      writeFileTree(diagnosticsDir, {
        'panda.config.ts': CONFIG,
        'App.tsx': "import { css } from '@panda/css'; css({ color: ",
      })
      const driver = await createNodeDriver({ cwd: diagnosticsDir })
      driver.parseFiles()

      const outputs = {
        cssgen: driver.cssgen(),
        getLayerCss: driver.getLayerCss({ layers: ['utilities'] }),
        getKeyframeCss: driver.getKeyframeCss(),
        getSplitCss: driver.getSplitCss(),
        writeCss: driver.writeCss({ outfile: 'styled-system/styles.css' }),
        writeLayerCss: driver.writeLayerCss({ outfile: 'styled-system/layers.css', layers: ['utilities'] }),
        writeSplitCss: driver.writeSplitCss(),
      }

      expect(
        Object.entries(outputs).map(([method, output]) => ({
          method,
          diagnostics: output.diagnostics.map((diagnostic) => diagnostic.code),
        })),
      ).toMatchInlineSnapshot(`
        [
          {
            "method": "cssgen",
            "diagnostics": [
              "js_parse_error",
            ],
          },
          {
            "method": "getLayerCss",
            "diagnostics": [
              "js_parse_error",
            ],
          },
          {
            "method": "getKeyframeCss",
            "diagnostics": [
              "js_parse_error",
            ],
          },
          {
            "method": "getSplitCss",
            "diagnostics": [
              "js_parse_error",
            ],
          },
          {
            "method": "writeCss",
            "diagnostics": [
              "js_parse_error",
            ],
          },
          {
            "method": "writeLayerCss",
            "diagnostics": [
              "js_parse_error",
            ],
          },
          {
            "method": "writeSplitCss",
            "diagnostics": [
              "js_parse_error",
            ],
          },
        ]
      `)
    } finally {
      rmSync(diagnosticsDir, { recursive: true, force: true })
    }
  })

  it('skips rewriting unchanged split stylesheet outputs', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()

    driver.writeSplitCss()
    const rootFile = join(dir, 'styled-system', 'styles.css')
    const utilitiesFile = join(dir, 'styled-system', 'styles', 'utilities.css')
    const before = {
      root: statSync(rootFile).mtimeMs,
      utilities: statSync(utilitiesFile).mtimeMs,
    }

    await new Promise((resolve) => setTimeout(resolve, 20))
    driver.writeSplitCss()
    const after = {
      root: statSync(rootFile).mtimeMs,
      utilities: statSync(utilitiesFile).mtimeMs,
    }

    expect(after).toEqual(before)
  })

  it('resolves the configured outdir through the driver host', async () => {
    const driver = await createNodeDriver({ cwd: dir })

    expect(driver.getOutdir()).toBe(join(dir, 'styled-system'))
    expect(driver.getOutdir('system')).toBe(join(dir, 'system'))
    expect(driver.getOutdir('/tmp/panda-system')).toBe('/tmp/panda-system')
    expect(driver.paths('system')).toEqual({
      root: join(dir, 'system'),
      styleFile: join(dir, 'system', 'styles.css'),
      stylesDir: join(dir, 'system', 'styles'),
    })
  })

  it('lists watch targets (parsed files, source patterns, base dirs, config deps)', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()
    const targets = driver.watchTargets()

    expect(targets.files).toEqual([join(dir, 'App.tsx')])
    expect(targets.sources).toMatchInlineSnapshot(`
      [
        "**/*.tsx",
      ]
    `)
    expect(targets.dirs).toEqual([dir])
    expect(targets.config).toContain('panda.config.ts')
  })

  it('classifies the config file (and not source files) for watch routing', async () => {
    const driver = await createNodeDriver({ cwd: dir })

    expect(driver.isConfigFile(join(dir, 'panda.config.ts'))).toBe(true)
    expect(driver.isConfigFile(join(dir, 'App.tsx'))).toBe(false)
    expect(driver.isConfigFile(join(dir, 'nested', '..', 'panda.config.ts'))).toBe(true)
  })

  it('detects a stylesheet root by its layer declaration', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    const hasDecl = (css: string) => driver.compiler.hasLayerDeclaration(css)

    expect(hasDecl('@layer reset, base, tokens, recipes, utilities;')).toBe(true)
    expect(hasDecl('@layer reset, base, tokens, recipes, utilities, custom;\n.x {}')).toBe(true) // superset
    expect(hasDecl('@layer base, utilities;')).toBe(false) // missing layers
    expect(hasDecl('.x { color: red }')).toBe(false) // no declaration
    expect(hasDecl('@layer reset { .x {} }')).toBe(false) // a block, not a statement
  })

  it('classifies source files by the configured include/exclude globs', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    const isSource = (file: string) => driver.compiler.isSourceFile(file)

    expect(isSource(join(dir, 'App.tsx'))).toBe(true) // matches **/*.tsx
    expect(isSource(join(dir, 'nested', 'Deep.tsx'))).toBe(true)
    expect(isSource(join(dir, 'notes.md'))).toBe(false) // wrong extension
    expect(isSource(join(dir, 'styled-system', 'css', 'index.js'))).toBe(false) // generated output
    expect(isSource('/elsewhere/Other.tsx')).toBe(false) // outside cwd
  })

  it('exposes introspection over the current config', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    expect(driver.introspect.patterns()).toMatchInlineSnapshot(`
      [
        "stack",
      ]
    `)
    // cached handle
    expect(driver.introspect).toBe(driver.introspect)
  })

  it('applies a batch of source changes', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()
    const applied = driver.applyChanges([
      {
        path: join(dir, 'App.tsx'),
        kind: 'change',
        content: "import { css } from '@panda/css'; css({ color: 'blue' })",
      },
      {
        path: join(dir, 'Other.tsx'),
        kind: 'add',
        content: "import { css } from '@panda/css'; css({ color: 'green' })",
      },
    ])
    expect(applied).toMatchInlineSnapshot(`
      [
        true,
        true,
      ]
    `)
    expect(driver.cssgen().css).toContain('blue')
    expect(driver.cssgen().css).toContain('green')
  })

  it('ignores unknown changes outside the configured source set', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    const excluded = join(dir, 'generated', 'Ignored.tsx')
    const unsupported = join(dir, 'notes.md')
    writeFileTree(dir, {
      'generated/Ignored.tsx': "import { css } from '@panda/css'; css({ color: 'magenta' })",
    })

    expect(
      driver.applyChanges([
        {
          path: excluded,
          kind: 'add',
        },
        {
          path: unsupported,
          kind: 'change',
          content: "import { css } from '@panda/css'; css({ color: 'cyan' })",
        },
      ]),
    ).toEqual([false, false])
    expect(driver.compiler.getFile(excluded)).toBeNull()
    expect(driver.compiler.getFile(unsupported)).toBeNull()
    expect(driver.cssgen().css).not.toContain('magenta')
    expect(driver.cssgen().css).not.toContain('cyan')
  })

  it('ignores unreadable non-source files without failing a watch batch', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    driver.parseFiles()
    const metadata = join(dir, '.DS_Store')
    const excluded = join(dir, 'generated', 'Binary.tsx')
    const missing = join(dir, 'missing.bin')
    const source = join(dir, 'WatchBatch.tsx')
    mkdirSync(dirname(excluded), { recursive: true })
    writeFileSync(metadata, Buffer.from([0xff, 0xfe]))
    writeFileSync(excluded, Buffer.from([0xff, 0xfe]))
    writeFileSync(source, "import { css } from '@panda/css'; css({ color: 'rebeccapurple' })")

    try {
      for (const kind of ['add', 'change'] as const) {
        expect(
          driver.applyChanges([
            { path: metadata, kind },
            { path: excluded, kind },
            { path: missing, kind },
            { path: source, kind },
          ]),
        ).toEqual([false, false, false, true])
      }
      expect(driver.compiler.getFile(metadata)).toBeNull()
      expect(driver.compiler.getFile(excluded)).toBeNull()
      expect(driver.cssgen().css).toContain('rebeccapurple')
    } finally {
      for (const path of [metadata, excluded, source]) rmSync(path, { force: true })
    }
  })

  it('still reports read errors for source files', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    const source = join(dir, 'Unreadable.tsx')
    try {
      writeFileSync(source, Buffer.from([0xff, 0xfe]))
      expect(() => driver.applyChange({ path: source, kind: 'add' })).toThrow('failed to read')

      driver.compiler.parseFileSource(source, "import { css } from '@panda/css'; css({ color: 'red' })")
      expect(() => driver.applyChange({ path: source, kind: 'change' })).toThrow('failed to read')
    } finally {
      rmSync(source, { force: true })
    }
  })

  it('keeps explicitly registered sources refreshable outside the configured source set', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    const injected = join(dir, 'Injected.ts')
    driver.compiler.parseFileSource(
      injected,
      "import { css } from '@panda/css'; css({ color: 'red', background: 'white' })",
    )

    expect(driver.isSourceFile(injected)).toBe(false)
    expect(
      driver.applyChange({
        path: injected,
        kind: 'change',
        content: "import { css } from '@panda/css'; css({ color: 'blue', background: 'white' })",
      }),
    ).toBe(true)
    expect(driver.cssgen().css).toContain('blue')
    expect(driver.applyChange({ path: injected, kind: 'unlink' })).toBe(true)
    expect(driver.applyChange({ path: injected, kind: 'unlink' })).toBe(false)
  })

  it('reads source changes from disk when content is omitted', async () => {
    const driver = await createNodeDriver({ cwd: dir })
    const file = join(dir, 'DiskChange.tsx')

    writeFileSync(file, "import { css } from '@panda/css'; css({ color: 'purple' })")
    expect(driver.applyChange({ path: file, kind: 'add' })).toBe(true)
    expect(driver.cssgen().css).toContain('purple')

    writeFileSync(file, "import { css } from '@panda/css'; css({ color: 'orange' })")
    expect(driver.applyChange({ path: file, kind: 'change' })).toBe(true)
    expect(driver.cssgen().css).toContain('purple')
    expect(driver.cssgen().css).toContain('orange')
  })
})

describe('NodeDriver writeDesignSystemLib', () => {
  let dir: string | undefined

  afterEach(() => {
    if (dir) rmSync(dir, { recursive: true, force: true })
    dir = undefined
  })

  function createLibProject(extraConfig = ''): string {
    const root = realpathSync(mkdtempSync(join(tmpdir(), 'panda-driver-lib-')))
    const config = extraConfig ? CONFIG.replace('export default {', `export default {\n${extraConfig}`) : CONFIG

    writeFileTree(root, {
      'panda.config.ts': config,
      'package.json': JSON.stringify(
        { name: '@acme/ds', version: '1.2.3', peerDependencies: { '@pandacss/dev': '^2.0.0' } },
        null,
        2,
      ),
      'button.tsx': "import { css } from '@panda/css'; css({ color: 'red' })",
    })

    return root
  }

  function publishOnlyDist(root: string) {
    writeFileTree(root, {
      'package.json': JSON.stringify(
        {
          name: '@acme/ds',
          version: '1.2.3',
          files: ['dist'],
          peerDependencies: { '@pandacss/dev': '^2.0.0' },
        },
        null,
        2,
      ),
    })
  }

  it('writes design-system lib artifacts and syncs package exports', async () => {
    dir = createLibProject()

    const driver = await createNodeDriver({ cwd: dir })
    const result = await driver.writeDesignSystemLib()

    expect(result).toMatchObject({
      manifestPath: join(dir, 'dist', 'panda', 'lib.json'),
      buildInfoPath: join(dir, 'dist', 'panda', 'buildinfo.json'),
      presetPath: join(dir, 'dist', 'panda', 'preset.mjs'),
      exportsChanged: true,
      parsedFileCount: 1,
      diagnostics: [],
    })

    const manifest = JSON.parse(readFileSync(join(dir, 'dist', 'panda', 'lib.json'), 'utf8'))
    expect(manifest).toMatchInlineSnapshot(`
      {
        "schemaVersion": 1,
        "name": "@acme/ds",
        "version": "1.2.3",
        "panda": "^2.0.0",
        "preset": "./preset.mjs",
        "buildInfo": "./buildinfo.json",
        "importMap": {
          "css": "@acme/ds/css",
          "recipes": "@acme/ds/recipes",
          "patterns": "@acme/ds/patterns",
          "jsx": "@acme/ds/jsx",
          "tokens": "@acme/ds/tokens",
        },
        "files": [
          "../button.tsx",
        ],
      }
    `)

    const pkg = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'))
    expect(pkg.exports).toMatchInlineSnapshot(`
      {
        "./panda/*": "./dist/panda/*",
      }
    `)
  })

  it('exports ./css/* and ./helpers when codegen emitted them', async () => {
    dir = createLibProject()

    const driver = await createNodeDriver({ cwd: dir })
    driver.codegen()
    await driver.writeDesignSystemLib()

    const pkg = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'))
    expect(Object.keys(pkg.exports)).toEqual(
      expect.arrayContaining(['./css', './css/*', './helpers', './patterns', './patterns/*', './tokens']),
    )
  })

  it('exports ./types so design systems can annotate exported recipes', async () => {
    dir = createLibProject()

    const driver = await createNodeDriver({ cwd: dir })
    driver.codegen()
    await driver.writeDesignSystemLib()

    const pkg = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'))
    expect(pkg.exports['./types']).toMatchInlineSnapshot(`
      {
        "types": "./styled-system/types/index.d.ts",
      }
    `)
  })

  it('preserves an existing string root export', async () => {
    dir = createLibProject()
    writeFileTree(dir, {
      'package.json': JSON.stringify({ name: '@acme/ds', version: '1.2.3', exports: './dist/index.js' }, null, 2),
    })

    const driver = await createNodeDriver({ cwd: dir })
    await driver.writeDesignSystemLib()

    const pkg = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'))
    expect(pkg.exports).toMatchInlineSnapshot(`
      {
        ".": "./dist/index.js",
        "./panda/*": "./dist/panda/*",
      }
    `)
  })

  it('omits inferred fallback files that package.json files would not publish', async () => {
    dir = createLibProject()
    publishOnlyDist(dir)

    const driver = await createNodeDriver({ cwd: dir })
    const result = await driver.writeDesignSystemLib()

    const manifest = JSON.parse(readFileSync(join(dir, 'dist', 'panda', 'lib.json'), 'utf8'))
    expect(manifest.files).toBeUndefined()
    expect(result.diagnostics).toEqual([
      expect.objectContaining({
        code: 'design_system_files_not_publishable',
        severity: 'warning',
        category: 'designSystem',
      }),
    ])
    expect(result.diagnostics[0]?.message).toContain("panda lib --files './**/*.{js,mjs}'")
  })

  it('keeps explicit --files even when they sit outside package.json files', async () => {
    dir = createLibProject()
    publishOnlyDist(dir)

    const driver = await createNodeDriver({ cwd: dir })
    const result = await driver.writeDesignSystemLib({ files: ['./**/*.{js,mjs}'] })

    const manifest = JSON.parse(readFileSync(join(dir, 'dist', 'panda', 'lib.json'), 'utf8'))
    expect(manifest.files).toEqual(['./**/*.{js,mjs}'])
    expect(result.diagnostics.filter((d) => d.code === 'design_system_files_not_publishable')).toEqual([])
  })

  it('leaves a spec that package.json files would not publish out of the manifest', async () => {
    dir = createLibProject()
    publishOnlyDist(dir)

    const driver = await createNodeDriver({ cwd: dir })
    const result = await driver.writeDesignSystemLib({ spec: join(dir, 'meta.json') })

    const manifest = JSON.parse(readFileSync(join(dir, 'dist', 'panda', 'lib.json'), 'utf8'))
    expect(manifest.spec).toBeUndefined()
    expect(result.diagnostics).toContainEqual(
      expect.objectContaining({
        code: 'design_system_spec_not_publishable',
        severity: 'warning',
        category: 'designSystem',
      }),
    )
  })

  it('records a spec inside the published output even with package.json files set', async () => {
    dir = createLibProject()
    publishOnlyDist(dir)

    const driver = await createNodeDriver({ cwd: dir })
    const result = await driver.writeDesignSystemLib({ spec: join(dir, 'dist', 'panda', 'design-system.json') })

    const manifest = JSON.parse(readFileSync(join(dir, 'dist', 'panda', 'lib.json'), 'utf8'))
    expect(manifest.spec).toBe('./design-system.json')
    expect(result.diagnostics.filter((d) => d.code === 'design_system_spec_not_publishable')).toEqual([])
  })

  it('does not publish hydrated parent build info as fallback files', async () => {
    dir = createLibProject("  designSystem: '@acme/foundations',")

    const parent = createProject()
    parent.parseFileSource('surface.tsx', "import { css } from '@panda/css'; css({ color: 'teal' })")

    writeFileTree(dir, {
      'node_modules/@acme/foundations/package.json': JSON.stringify({
        name: '@acme/foundations',
        version: '1.0.0',
        exports: { './panda/*': './panda/*' },
      }),
      'node_modules/@acme/foundations/panda/lib.json': JSON.stringify({
        schemaVersion: 1,
        name: '@acme/foundations',
        panda: '^2.0.0',
        preset: './preset.mjs',
        buildInfo: './buildinfo.json',
        importMap: { css: '@acme/foundations/css' },
      }),
      'node_modules/@acme/foundations/panda/preset.mjs': 'export default { name: "@acme/foundations" }',
      'node_modules/@acme/foundations/panda/buildinfo.json': JSON.stringify(
        parent.buildInfo.create({ panda: '^2.0.0' }),
      ),
    })

    const driver = await createNodeDriver({ cwd: dir })
    await driver.writeDesignSystemLib()

    const manifest = JSON.parse(readFileSync(join(dir, 'dist', 'panda', 'lib.json'), 'utf8'))
    expect(manifest).toMatchInlineSnapshot(`
      {
        "schemaVersion": 1,
        "name": "@acme/ds",
        "version": "1.2.3",
        "panda": "^2.0.0",
        "preset": "./preset.mjs",
        "buildInfo": "./buildinfo.json",
        "importMap": {
          "css": "@acme/ds/css",
          "recipes": "@acme/ds/recipes",
          "patterns": "@acme/ds/patterns",
          "jsx": "@acme/ds/jsx",
          "tokens": "@acme/ds/tokens",
        },
        "designSystem": "@acme/foundations",
        "files": [
          "../button.tsx",
        ],
      }
    `)
  })

  it('does not write artifacts when diagnostics fail the warning budget', async () => {
    dir = createLibProject()
    writeFileTree(dir, {
      'button.tsx': "import { css } from '@panda/css'; css({ color: })",
    })

    const driver = await createNodeDriver({ cwd: dir })
    const result = await driver.writeDesignSystemLib({ maxWarnings: 0 })

    expect(result.diagnostics.length).toBeGreaterThan(0)
    expect(existsSync(join(dir, 'dist', 'panda', 'lib.json'))).toBe(false)
    expect(existsSync(join(dir, 'dist', 'panda', 'buildinfo.json'))).toBe(false)
    expect(existsSync(join(dir, 'dist', 'panda', 'preset.mjs'))).toBe(false)
  })

  it('invalidates the compiled preset when config reloads', async () => {
    dir = createLibProject("  theme: { tokens: { colors: { brand: { value: 'red' } } } },")

    const driver = await createNodeDriver({ cwd: dir })
    await driver.writeDesignSystemLib()
    expect(readFileSync(join(dir, 'dist', 'panda', 'preset.mjs'), 'utf8')).toContain('red')

    writeFileTree(dir, {
      'panda.config.ts': CONFIG.replace(
        'export default {',
        "export default {\n  theme: { tokens: { colors: { brand: { value: 'blue' } } } },",
      ),
    })

    const diff = await driver.reload()
    expect(diff.hasChanged).toBe(true)

    await driver.writeDesignSystemLib()
    expect(readFileSync(join(dir, 'dist', 'panda', 'preset.mjs'), 'utf8')).toContain('blue')
  })
})

describe('createNodeDriver isConfigFile (symlinks)', () => {
  it('matches the config file through a symlinked cwd', async () => {
    const real = realpathSync(mkdtempSync(join(tmpdir(), 'panda-real-')))
    writeFileTree(real, {
      'panda.config.ts': CONFIG,
    })
    const parent = realpathSync(mkdtempSync(join(tmpdir(), 'panda-link-')))
    const link = join(parent, 'proj')
    try {
      symlinkSync(real, link)
    } catch {
      return // symlinks not permitted (e.g. Windows without privilege) — skip
    }

    const driver = await createNodeDriver({ cwd: link })
    // realpath collapses the symlink, so both the canonical and symlinked paths match.
    expect(driver.isConfigFile(join(real, 'panda.config.ts'))).toBe(true)
    expect(driver.isConfigFile(join(link, 'panda.config.ts'))).toBe(true)

    rmSync(parent, { recursive: true, force: true }) // unlinks the `proj` symlink
    rmSync(real, { recursive: true, force: true })
  })
})

describe('createNodeDriver designSystem', () => {
  it('loads a package manifest, hydrates build info, and tracks design-system dependencies', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-driver-ds-'))
    const pkg = join(dir, 'node_modules', '@acme', 'ds')

    writeFileTree(dir, {
      'panda.config.ts': "export default { designSystem: '@acme/ds', include: ['App.tsx'] }",
      'App.tsx': '',
      ...acmeDsPackage({
        buildInfo: buildInfoFrom({
          'button.tsx': ["import { css } from '@panda/css'", "export const Button = css({ color: 'red' })"].join('\n'),
        }),
      }),
    })

    try {
      const driver = await createNodeDriver({ cwd: dir })
      const css = driver.cssgen().css
      const realPkg = realpathSync(pkg)

      expect(css).toContain('color: red')
      expect(driver.designSystemWatchTargets()).toMatchInlineSnapshot(`
        [
          {
            "name": "@acme/ds",
            "manifestPath": "${realPkg}/panda/lib.json",
            "buildInfoPath": "${realPkg}/panda/buildinfo.json",
            "presetPath": "${realPkg}/panda/preset.mjs",
            "sourceFiles": [],
          },
        ]
      `)
      expect(driver.isConfigFile(join(pkg, 'panda', 'lib.json'))).toBe(true)
      expect(driver.isConfigFile(join(pkg, 'panda', 'preset.mjs'))).toBe(true)
      expect(driver.isConfigFile(join(pkg, 'panda', 'buildinfo.json'))).toBe(true)
      expect(driver.isDesignSystemFile(join(pkg, 'panda', 'lib.json'))).toBe('artifact')
      expect(driver.isDesignSystemFile(join(pkg, 'panda', 'preset.mjs'))).toBe('artifact')
      expect(driver.isDesignSystemFile(join(pkg, 'panda', 'buildinfo.json'))).toBe('artifact')
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('leaves generated files of linked design systems alone when transforming source', async () => {
    const dir = realpathSync(mkdtempSync(join(tmpdir(), 'panda-driver-ds-generated-')))
    const cva = `import { css } from './css.js'\nexport const cva = (config) => (props) => css(config(props))`
    const component = [
      "import { css } from './css/index.js'",
      "export const red = css({ color: 'red' })",
      'export const dynamic = (styles) => css(styles)',
    ].join('\n')
    const library = (root: string, name: string, designSystem?: string) => ({
      [`${root}/package.json`]: JSON.stringify({
        name,
        type: 'module',
        exports: {
          './panda/*': './dist/panda/*',
          './css': './dist/styled-system/css/index.js',
          './helpers': './dist/styled-system/helpers.js',
        },
      }),
      [`${root}/dist/panda/lib.json`]: JSON.stringify({
        schemaVersion: 1,
        name,
        panda: '^2.0.0',
        preset: './preset.mjs',
        buildInfo: './buildinfo.json',
        designSystem,
      }),
      [`${root}/dist/panda/preset.mjs`]: `export default { name: '${name}' }`,
      [`${root}/dist/panda/buildinfo.json`]: JSON.stringify(buildInfoFrom({})),
      [`${root}/dist/styled-system/css/index.js`]: "export * from './css.js'",
      [`${root}/dist/styled-system/css/css.js`]: 'export const css = (styles) => styles',
      [`${root}/dist/styled-system/css/cva.js`]: cva,
      [`${root}/dist/styled-system/helpers.js`]: '',
      [`${root}/dist/styled-system/button.js`]: component,
    })

    writeFileTree(dir, {
      'panda.config.ts': "export default { designSystem: '@acme/ui', include: ['App.tsx'] }",
      'App.tsx': '',
      ...library('ui', '@acme/ui', '@acme/base'),
      ...library('base', '@acme/base'),
    })
    mkdirSync(join(dir, 'node_modules/@acme'), { recursive: true })
    symlinkSync(join(dir, 'ui'), join(dir, 'node_modules/@acme/ui'), 'junction')
    symlinkSync(join(dir, 'base'), join(dir, 'node_modules/@acme/base'), 'junction')

    try {
      const driver = await createNodeDriver({ cwd: dir })
      const compiler = driver.compiler as RawCompiler

      for (const root of ['ui', 'base']) {
        const path = join(dir, root, 'dist/styled-system/css/cva.js')
        expect(compiler.transformSource({ path, source: cva })).toMatchObject({ code: cva, diagnostics: [] })
      }

      const authored = compiler.transformSource({
        path: join(dir, 'ui/dist/styled-system/button.js'),
        source: component,
      })
      expect(authored.code).toContain('export const red = "')
      expect(authored.diagnostics.map((diagnostic) => diagnostic.code)).toEqual(['panda_call_unextractable'])
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('tracks design-system source files listed in the manifest', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-driver-ds-source-watch-'))
    const pkg = join(dir, 'node_modules', '@acme', 'ds')
    const redButton = ["import { css } from '@panda/css'", "export const Button = css({ color: 'red' })"].join('\n')

    writeFileTree(dir, {
      'panda.config.ts': "export default { designSystem: '@acme/ds', include: ['App.tsx'] }",
      'App.tsx': '',
      ...acmeDsPackage({
        manifest: { files: ['./src/**/*.tsx'] },
        buildInfo: buildInfoFrom({ 'src/button.tsx': redButton }),
      }),
      'node_modules/@acme/ds/src/button.tsx': redButton,
    })

    try {
      const driver = await createNodeDriver({ cwd: dir })
      const source = realpathSync(join(pkg, 'src', 'button.tsx'))

      expect(driver.designSystemWatchTargets()[0]?.sourceFiles).toEqual([source])
      expect(driver.isDesignSystemFile(source)).toBe('source')

      writeFileTree(dir, {
        'node_modules/@acme/ds/src/button.tsx': [
          "import { css } from '@panda/css'",
          "export const Button = css({ color: 'blue' })",
        ].join('\n'),
      })
      expect(driver.syncDesignSystemSources()).toEqual([])
      expect(driver.cssgen().css).toContain('color: red')
      expect(driver.cssgen().css).not.toContain('color: blue')

      rmSync(source)
      expect(driver.isDesignSystemFile(source)).toBe('source')

      await expect(
        driver.syncDesignSystemFileChange({
          path: source,
          kind: 'change',
          content: ["import { css } from '@acme/ds/css'", "export const Button = css({ color: 'blue' })"].join('\n'),
        }),
      ).resolves.toBe(true)
      expect(driver.cssgen().css).toContain('color: blue')
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('reloads when design-system build info changes', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-driver-ds-reload-'))

    writeFileTree(dir, {
      'panda.config.ts': "export default { designSystem: '@acme/ds', include: ['App.tsx'] }",
      'App.tsx': '',
      ...acmeDsPackage({
        buildInfo: buildInfoFrom({
          'button.tsx': ["import { css } from '@panda/css'", "export const Button = css({ color: 'red' })"].join('\n'),
        }),
      }),
    })

    try {
      const driver = await createNodeDriver({ cwd: dir })
      expect(driver.cssgen().css).toContain('color: red')

      writeFileTree(dir, {
        'node_modules/@acme/ds/panda/buildinfo.json': JSON.stringify(
          buildInfoFrom({
            'button.tsx': ["import { css } from '@panda/css'", "export const Button = css({ color: 'blue' })"].join(
              '\n',
            ),
          }),
        ),
      })

      const diff = await driver.reload()
      expect(diff.hasChanged).toBe(true)
      expect(driver.cssgen().css).toContain('color: blue')
      expect(driver.cssgen().css).not.toContain('color: red')
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('syncs design-system artifact changes without dropping consumer source state', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-driver-ds-artifact-sync-'))

    writeFileTree(dir, {
      'panda.config.ts':
        "export default { designSystem: '@acme/ds', include: ['App.tsx'], importMap: { css: ['@panda/css'] } }",
      'App.tsx': ["import { css } from '@panda/css'", "css({ color: 'green' })"].join('\n'),
      ...acmeDsPackage({
        buildInfo: buildInfoFrom({
          'button.tsx': ["import { css } from '@panda/css'", "export const Button = css({ color: 'red' })"].join('\n'),
        }),
      }),
    })

    try {
      const driver = await createNodeDriver({ cwd: dir })
      driver.parseFiles()
      expect(driver.cssgen().css).toContain('color: green')

      const buildInfoPath = join(dir, 'node_modules', '@acme', 'ds', 'panda', 'buildinfo.json')
      writeFileTree(dir, {
        'node_modules/@acme/ds/panda/buildinfo.json': JSON.stringify(
          buildInfoFrom({
            'button.tsx': ["import { css } from '@panda/css'", "export const Button = css({ color: 'blue' })"].join(
              '\n',
            ),
          }),
        ),
      })

      await expect(driver.syncDesignSystemFileChange({ path: buildInfoPath, kind: 'change' })).resolves.toBe(true)
      const css = driver.cssgen().css
      expect(css).toContain('color: green')
      expect(css).toContain('color: blue')
      expect(css).not.toContain('color: red')
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('fails clearly when the manifest build info cannot be read', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-driver-ds-missing-'))

    writeFileTree(dir, {
      'panda.config.ts': "export default { designSystem: '@acme/ds' }",
      ...acmeDsPackage({ manifest: { buildInfo: './missing.buildinfo.json' } }),
    })

    try {
      await expect(captureDesignSystemError(createNodeDriver({ cwd: dir }))).resolves.toMatchInlineSnapshot(`
        {
          "diagnostics": [
            {
              "code": "design_system_buildinfo_stale",
              "help": [
                "Run \`panda lib\` in "@acme/ds" to rebuild panda/buildinfo.json.",
              ],
              "message": ""@acme/ds" build info could not be read: file not found. No fallback source files were available.",
              "severity": "error",
            },
          ],
          "message": ""@acme/ds" build info could not be read: file not found. No fallback source files were available.",
        }
      `)
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('fails clearly when the manifest schema is incompatible', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-driver-ds-schema-'))

    writeFileTree(dir, {
      'panda.config.ts': "export default { designSystem: '@acme/ds' }",
      ...acmeDsPackage({ manifest: { schemaVersion: 999 }, buildInfo: buildInfoFrom({}) }),
    })

    try {
      await expect(captureDesignSystemError(createNodeDriver({ cwd: dir }))).resolves.toMatchInlineSnapshot(`
        {
          "diagnostics": [
            {
              "code": "design_system_version_mismatch",
              "help": [
                "Upgrade "@acme/ds", or rebuild it with a compatible version of Panda.",
              ],
              "message": ""@acme/ds" panda/lib.json uses schemaVersion 999; expected 1.",
              "severity": "error",
            },
          ],
          "message": ""@acme/ds" panda/lib.json uses schemaVersion 999; expected 1.",
        }
      `)
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('fails clearly when the manifest Panda range is incompatible', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-driver-ds-range-'))

    writeFileTree(dir, {
      'panda.config.ts': "export default { designSystem: '@acme/ds' }",
      ...acmeDsPackage({ manifest: { panda: '^999.0.0' }, buildInfo: buildInfoFrom({}) }),
    })

    try {
      await expect(captureDesignSystemError(createNodeDriver({ cwd: dir }))).resolves.toMatchInlineSnapshot(`
        {
          "diagnostics": [
            {
              "code": "design_system_peer_range_unsatisfied",
              "help": [
                "Install a compatible Panda version or update "@acme/ds".",
              ],
              "message": ""@acme/ds" requires Panda ^999.0.0; the consumer uses <version>.",
              "severity": "error",
            },
          ],
          "message": ""@acme/ds" requires Panda ^999.0.0; the consumer uses <version>.",
        }
      `)
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })
})

describe('createNodeDriver reload', () => {
  let dir: string

  beforeAll(() => {
    dir = mkdtempSync(join(tmpdir(), 'panda-driver-reload-'))
    writeFileTree(dir, {
      'panda.config.ts': CONFIG,
    })
  })

  afterAll(() => {
    rmSync(dir, { recursive: true, force: true })
  })

  it('returns a non-empty diff after a config edit', async () => {
    const driver = await createNodeDriver({ cwd: dir })

    writeFileTree(dir, {
      'panda.config.ts': CONFIG.replace("defaultValues: { gap: '4' }", "defaultValues: { gap: '8' }"),
    })
    const diff = await driver.reload()

    expect({ hasChanged: diff.hasChanged, dependencies: diff.dependencies, patterns: diff.patterns })
      .toMatchInlineSnapshot(`
        {
          "hasChanged": true,
          "dependencies": [
            "patterns",
          ],
          "patterns": [
            "stack",
          ],
        }
      `)
  })

  it('watches the new preset after switching to one with the same values', async () => {
    const presetDir = mkdtempSync(join(tmpdir(), 'panda-driver-reload-preset-'))
    const preset = "export default { theme: { tokens: { colors: { brand: { value: 'red' } } } } }"
    const config = (file: string) =>
      [`import preset from './${file}'`, 'export default { presets: [preset], include: [] }'].join('\n')
    writeFileTree(presetDir, {
      'preset-a.ts': preset,
      'preset-b.ts': preset,
      'panda.config.ts': config('preset-a'),
    })

    try {
      const driver = await createNodeDriver({ cwd: presetDir })
      writeFileTree(presetDir, { 'panda.config.ts': config('preset-b') })
      const diff = await driver.reload()

      expect({ hasChanged: diff.hasChanged, dependencies: driver.configDependencies.sort() }).toMatchInlineSnapshot(`
        {
          "hasChanged": false,
          "dependencies": [
            "panda.config.ts",
            "preset-b.ts",
          ],
        }
      `)
      expect(driver.isConfigFile(join(presetDir, 'preset-b.ts'))).toBe(true)
      expect(driver.isConfigFile(join(presetDir, 'preset-a.ts'))).toBe(false)
    } finally {
      rmSync(presetDir, { recursive: true, force: true })
    }
  })
})

describe('NodeDriver with sources outside cwd', () => {
  let root: string

  beforeAll(() => {
    root = realpathSync(mkdtempSync(join(tmpdir(), 'panda-driver-monorepo-')))
  })

  afterAll(() => {
    rmSync(root, { recursive: true, force: true })
  })

  async function monorepoDriver(name: string, include: string) {
    const dir = join(root, name)
    writeFileTree(dir, {
      'apps/demo/panda.config.ts': `export default {
        include: ['./src/**/*.tsx', ${include.replace('<root>', dir)}],
        importMap: { css: ['@panda/css'] },
      }`,
      'apps/demo/src/App.tsx': "import { css } from '@panda/css'; css({ color: 'red' })",
      'packages/ui/src/Card.tsx': "import { css } from '@panda/css'; css({ color: 'chartreuse' })",
      'packages/other/src/Other.tsx': "import { css } from '@panda/css'; css({ color: 'tomato' })",
    })
    const driver = await createNodeDriver({ cwd: join(dir, 'apps/demo') })
    driver.parseFiles()
    return { driver, ui: join(dir, 'packages/ui/src'), other: join(dir, 'packages/other/src') }
  }

  it('scans a ../ include into normalized paths', async () => {
    const { driver, ui } = await monorepoDriver('scan-dotdot', "'../../packages/ui/src/**/*.tsx'")
    expect(driver.scan()).toContain(join(ui, 'Card.tsx'))
    expect(driver.scan().some((path) => path.includes('..'))).toBe(false)
  })

  it('treats files under a ../ include as sources', async () => {
    const { driver, ui, other } = await monorepoDriver('source-dotdot', "'../../packages/ui/src/**/*.tsx'")
    expect(driver.isSourceFile(join(ui, 'Card.tsx'))).toBe(true)
    expect(driver.isSourceFile(join(ui, 'New.tsx'))).toBe(true)
    expect(driver.isSourceFile(join(other, 'Other.tsx'))).toBe(false)
  })

  it('treats files under an absolute include outside cwd as sources', async () => {
    const { driver, ui, other } = await monorepoDriver('source-absolute', "'<root>/packages/ui/src/**/*.tsx'")
    expect(driver.isSourceFile(join(ui, 'Card.tsx'))).toBe(true)
    expect(driver.isSourceFile(join(other, 'Other.tsx'))).toBe(false)
  })

  it('applies an edit to a sibling package file', async () => {
    const { driver, ui } = await monorepoDriver('edit-dotdot', "'../../packages/ui/src/**/*.tsx'")
    expect(driver.cssgen().css).toContain('chartreuse')

    const card = join(ui, 'Card.tsx')
    writeFileSync(card, "import { css } from '@panda/css'; css({ color: 'orchid' })")
    expect(driver.applyChange({ path: card, kind: 'change' })).toBe(true)
    expect(driver.cssgen().css).toContain('orchid')
  })

  it('adds a new sibling package file', async () => {
    const { driver, ui } = await monorepoDriver('add-absolute', "'<root>/packages/ui/src/**/*.tsx'")
    const created = join(ui, 'Created.tsx')
    writeFileSync(created, "import { css } from '@panda/css'; css({ color: 'peru' })")
    expect(driver.applyChange({ path: created, kind: 'add' })).toBe(true)
    expect(driver.cssgen().css).toContain('peru')
  })

  it('ignores a new file in a package the config does not include', async () => {
    const { driver, other } = await monorepoDriver('ignore-other', "'../../packages/ui/src/**/*.tsx'")
    const created = join(other, 'Created.tsx')
    writeFileSync(created, "import { css } from '@panda/css'; css({ color: 'sienna' })")
    expect(driver.applyChange({ path: created, kind: 'add' })).toBe(false)
    expect(driver.cssgen().css).not.toContain('sienna')
  })

  it('watches the normalized sibling package directory', async () => {
    const { driver, ui } = await monorepoDriver('watch-dotdot', "'../../packages/ui/src/**/*.tsx'")
    expect(driver.watchTargets().dirs.map((dir) => driver.resolvePath(dir))).toContain(ui)
  })
})

describe('NodeDriver with symlinked paths', () => {
  let root: string
  let link: string

  beforeAll(() => {
    root = realpathSync(mkdtempSync(join(tmpdir(), 'panda-driver-symlink-')))
    link = `${root}-link`
    symlinkSync(root, link, 'dir')
  })

  afterAll(() => {
    unlinkSync(link)
    rmSync(root, { recursive: true, force: true })
  })

  const card = (color: string) => `import { css } from '@panda/css'; css({ color: '${color}' })`

  function writeMonorepo(name: string, { linkPackage = false } = {}) {
    const dir = join(root, name)
    writeFileTree(dir, {
      'apps/demo/panda.config.ts': `export default {
        include: ['./src/**/*.tsx', '../../packages/ui/src/**/*.tsx'],
        importMap: { css: ['@panda/css'] },
      }`,
      'apps/demo/src/App.tsx': card('red'),
      [`${linkPackage ? 'real-ui' : 'packages/ui'}/src/Card.tsx`]: card('chartreuse'),
    })
    if (linkPackage) {
      mkdirSync(join(dir, 'packages'))
      symlinkSync(join(dir, 'real-ui'), join(dir, 'packages/ui'), 'dir')
    }
    return dir
  }

  async function expectEditAndAdd(cwd: string, eventDir: string, diskDir: string) {
    const driver = await createNodeDriver({ cwd })
    driver.parseFiles()
    expect(driver.cssgen().css).toContain('chartreuse')

    writeFileSync(join(diskDir, 'Card.tsx'), card('orchid'))
    expect(driver.isSourceFile(join(eventDir, 'Card.tsx'))).toBe(true)
    expect(driver.applyChange({ path: join(eventDir, 'Card.tsx'), kind: 'change' })).toBe(true)
    expect(driver.cssgen().css).toContain('orchid')

    writeFileSync(join(diskDir, 'Created.tsx'), card('peru'))
    expect(driver.applyChange({ path: join(eventDir, 'Created.tsx'), kind: 'add' })).toBe(true)
    expect(driver.cssgen().css).toContain('peru')

    rmSync(join(diskDir, 'Card.tsx'))
    expect(driver.applyChange({ path: join(eventDir, 'Card.tsx'), kind: 'unlink' })).toBe(true)
    expect(driver.cssgen().css).not.toContain('orchid')
  }

  it('matches real-path events when cwd is a symlink', async () => {
    writeMonorepo('cwd-link')
    await expectEditAndAdd(
      join(link, 'cwd-link/apps/demo'),
      join(root, 'cwd-link/packages/ui/src'),
      join(root, 'cwd-link/packages/ui/src'),
    )
  })

  it('matches symlinked events when cwd is the real path', async () => {
    writeMonorepo('event-link')
    await expectEditAndAdd(
      join(root, 'event-link/apps/demo'),
      join(link, 'event-link/packages/ui/src'),
      join(root, 'event-link/packages/ui/src'),
    )
  })

  it('matches events through a symlinked package directory', async () => {
    const dir = writeMonorepo('package-link', { linkPackage: true })
    await expectEditAndAdd(join(dir, 'apps/demo'), join(dir, 'packages/ui/src'), join(dir, 'real-ui/src'))
  })

  it('matches events at the target of a symlinked package directory', async () => {
    const dir = writeMonorepo('package-target', { linkPackage: true })
    await expectEditAndAdd(join(dir, 'apps/demo'), join(dir, 'real-ui/src'), join(dir, 'real-ui/src'))
  })

  it('maps several real-path events in one batch back to their tracked spellings', async () => {
    const dir = writeMonorepo('batch-link', { linkPackage: true })
    writeFileSync(join(dir, 'real-ui/src/Badge.tsx'), card('teal'))
    const driver = await createNodeDriver({ cwd: join(dir, 'apps/demo') })
    driver.parseFiles()

    writeFileSync(join(dir, 'real-ui/src/Card.tsx'), card('orchid'))
    writeFileSync(join(dir, 'real-ui/src/Badge.tsx'), card('salmon'))
    expect(
      driver.applyChanges([
        { path: join(dir, 'real-ui/src/Card.tsx'), kind: 'change' },
        { path: join(dir, 'real-ui/src/Badge.tsx'), kind: 'change' },
      ]),
    ).toEqual([true, true])

    expect(driver.compiler.getFile(join(dir, 'real-ui/src/Card.tsx'))).toBeNull()
    expect(driver.compiler.getFile(join(dir, 'real-ui/src/Badge.tsx'))).toBeNull()
    expect(driver.cssgen().css).toContain('orchid')
    expect(driver.cssgen().css).toContain('salmon')
  })

  it('follows a symlinked package retargeted between change batches', async () => {
    const dir = join(root, 'retarget')
    writeFileTree(dir, {
      'apps/demo/panda.config.ts': `export default {
        include: ['./src/**/*.tsx', '../../packages/ui/src/**/*.tsx'],
        importMap: { css: ['@panda/css'] },
      }`,
      'apps/demo/src/App.tsx': card('red'),
      'v1/src/Card.tsx': card('peru'),
      'v2/src/Card.tsx': card('tomato'),
    })
    mkdirSync(join(dir, 'packages'))
    symlinkSync(join(dir, 'v1'), join(dir, 'packages/ui'), 'dir')
    const driver = await createNodeDriver({ cwd: join(dir, 'apps/demo') })
    driver.parseFiles()
    driver.applyChanges([{ path: join(dir, 'v1/src/Card.tsx'), kind: 'change' }])

    unlinkSync(join(dir, 'packages/ui'))
    symlinkSync(join(dir, 'v2'), join(dir, 'packages/ui'), 'dir')
    driver.applyChanges([{ path: join(dir, 'v2/src/Card.tsx'), kind: 'change' }])

    // The real path maps back to the tracked symlinked spelling instead of being tracked twice.
    expect(driver.compiler.getFile(join(dir, 'v2/src/Card.tsx'))).toBeNull()
    expect(driver.cssgen().css).toContain('tomato')
  })

  it('scans files under the cwd as given when cwd is a symlink', async () => {
    writeMonorepo('scan-link')
    const driver = await createNodeDriver({ cwd: join(link, 'scan-link/apps/demo') })
    expect(driver.scan().filter((path) => path.endsWith('Card.tsx'))).toEqual([
      join(link, 'scan-link/packages/ui/src/Card.tsx'),
    ])
  })
})

/** A published `@acme/ds` design system: `panda lib` manifest, preset, and (optionally) build info. */
function acmeDsPackage({ manifest, buildInfo }: { manifest?: Record<string, unknown>; buildInfo?: unknown }) {
  return {
    'node_modules/@acme/ds/package.json': JSON.stringify({
      name: '@acme/ds',
      version: '1.0.0',
      exports: { './panda/*': './panda/*' },
    }),
    'node_modules/@acme/ds/panda/lib.json': JSON.stringify({
      schemaVersion: 1,
      name: '@acme/ds',
      panda: '^2.0.0',
      preset: './preset.mjs',
      buildInfo: './buildinfo.json',
      importMap: { css: '@acme/ds/css' },
      ...manifest,
    }),
    'node_modules/@acme/ds/panda/preset.mjs': 'export default { name: "@acme/ds" }',
    ...(buildInfo ? { 'node_modules/@acme/ds/panda/buildinfo.json': JSON.stringify(buildInfo) } : {}),
  }
}

function buildInfoFrom(files: Record<string, string>) {
  const lib = createProject()
  for (const [path, source] of Object.entries(files)) lib.parseFileSource(path, source)
  return lib.buildInfo.create({ panda: '^2.0.0' })
}
