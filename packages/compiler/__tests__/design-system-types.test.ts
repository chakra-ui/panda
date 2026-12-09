import { mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import ts from 'typescript'
import { afterEach, describe, expect, it } from 'vitest'
import { createNodeDriver, type SerializedConfig } from '../src'
import { createProject } from './test-utils'

const baseConfig: SerializedConfig = {
  theme: { tokens: { colors: { black: { value: '#000' } } } },
}

const uiConfig: SerializedConfig = {
  designSystem: '@acme/base',
  theme: { tokens: { colors: { black: { value: '#000' }, brand: { value: '#f00' } } } },
}

const appConfig: SerializedConfig = {
  designSystem: '@acme/ui',
  theme: {
    tokens: { colors: { black: { value: '#000' }, brand: { value: '#f00' }, accent: { value: '#0f0' } } },
    keyframes: { appFade: { from: { opacity: 0 }, to: { opacity: 1 } } },
  },
}

let root: string | undefined

afterEach(() => {
  if (root) rmSync(root, { recursive: true, force: true })
  root = undefined
})

function writeStyledSystem(dir: string, config: SerializedConfig) {
  createProject({ jsxFramework: undefined, ...config }).writeArtifacts({ outdir: 'styled-system', cwd: dir })
}

function writeDesignSystem(name: string, config: SerializedConfig) {
  const dir = join(root!, 'node_modules', ...name.split('/'))
  mkdirSync(dir, { recursive: true })
  writeFileSync(
    join(dir, 'package.json'),
    JSON.stringify({ name, exports: { './types': { types: './styled-system/types/index.d.ts' } } }),
  )
  writeStyledSystem(dir, config)
}

function typeErrors(entry: string, source: string) {
  const file = join(root!, entry)
  mkdirSync(join(file, '..'), { recursive: true })
  writeFileSync(file, source)
  const program = ts.createProgram([file], {
    module: ts.ModuleKind.ESNext,
    moduleResolution: ts.ModuleResolutionKind.Bundler,
    strict: true,
    noEmit: true,
  })
  return ts
    .getPreEmitDiagnostics(program)
    .map((diagnostic) => ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'))
}

describe('design system types follow the consuming app', () => {
  it("accepts the app's styles and tokens where the design system's types are used", () => {
    root = mkdtempSync(join(tmpdir(), 'panda-ds-types-'))
    writeDesignSystem('@acme/base', baseConfig)
    writeDesignSystem('@acme/ui', uiConfig)
    writeStyledSystem(join(root, 'app'), appConfig)

    const errors = typeErrors(
      'app/index.ts',
      [
        `import { css } from './styled-system/css'`,
        `import type { SystemStyleObject, Token } from '@acme/ui/types'`,
        `export const fromRaw: SystemStyleObject = css.raw({ marginTop: '4px' })`,
        `export const animation: SystemStyleObject = { animationName: 'appFade' }`,
        `export const appToken: Token = 'colors.accent'`,
        `// @ts-expect-error not a token of the app or the design system`,
        `export const unknown: Token = 'colors.nope'`,
      ].join('\n'),
    )

    expect(errors).toEqual([])
  })

  it('passes the app types down a stacked design system', () => {
    root = mkdtempSync(join(tmpdir(), 'panda-ds-types-'))
    writeDesignSystem('@acme/base', baseConfig)
    writeDesignSystem('@acme/ui', uiConfig)
    writeStyledSystem(join(root, 'app'), appConfig)

    const errors = typeErrors(
      'app/index.ts',
      [
        `import './styled-system/css'`,
        `import type { Token } from '@acme/base/types'`,
        `export const appToken: Token = 'colors.accent'`,
      ].join('\n'),
    )

    expect(errors).toEqual([])
  })

  it('keeps its own types when no app registers', () => {
    root = mkdtempSync(join(tmpdir(), 'panda-ds-types-'))
    writeDesignSystem('@acme/base', baseConfig)

    const errors = typeErrors(
      'consumer/index.ts',
      [
        `import type { Token } from '@acme/base/types'`,
        `export const own: Token = 'colors.black'`,
        `// @ts-expect-error only the app adds this token`,
        `export const appToken: Token = 'colors.accent'`,
      ].join('\n'),
    )

    expect(errors).toEqual([])
  })
})

describe('design system types through the published overlay', () => {
  const presetBase = createRequire(import.meta.url).resolve('@pandacss/preset-base')

  function writeFiles(dir: string, files: Record<string, string>) {
    for (const [file, content] of Object.entries(files)) {
      mkdirSync(join(dir, file, '..'), { recursive: true })
      writeFileSync(join(dir, file), content)
    }
  }

  async function publishedOverlay() {
    root = realpathSync(mkdtempSync(join(tmpdir(), 'panda-ds-overlay-types-')))
    const ds = join(root, 'ds')
    const app = join(root, 'app')
    writeFiles(ds, {
      'package.json': JSON.stringify({
        name: '@acme/ds',
        version: '1.0.0',
        peerDependencies: { '@pandacss/dev': '^2.0.0' },
      }),
      'panda.config.ts': `import base from ${JSON.stringify(presetBase)}
export default {
  presets: [base],
  include: ['./src/**/*.ts'],
  outdir: 'styled-system',
  strictTokens: true,
  patterns: { extend: { row: { properties: {}, transform: (props) => ({ display: 'flex', ...props }) } } },
  theme: {
    keyframes: { dsFade: { from: { opacity: '0' }, to: { opacity: '1' } } },
    recipes: { chip: { className: 'chip', base: { color: 'red' } } },
  },
}
`,
      'src/index.ts': 'export const x = 1\n',
    })
    const dsDriver = await createNodeDriver({ cwd: ds })
    dsDriver.codegen()
    await dsDriver.writeDesignSystemLib()

    writeFiles(app, {
      'panda.config.ts': `export default {
  designSystem: '@acme/ds',
  include: ['./src/**/*.ts'],
  outdir: 'styled-system',
  strictTokens: true,
  theme: {
    extend: {
      keyframes: { appFade: { from: { opacity: '0' }, to: { opacity: '1' } } },
      recipes: { pill: { className: 'pill', base: { color: 'blue' } } },
      patterns: {},
    },
  },
}
`,
      'src/index.ts': 'export const x = 1\n',
    })
    mkdirSync(join(app, 'node_modules', '@acme'), { recursive: true })
    symlinkSync(ds, join(app, 'node_modules', '@acme', 'ds'))
    const appDriver = await createNodeDriver({ cwd: app })
    appDriver.codegen()
    return app
  }

  function errorsFor(app: string, name: string, source: string) {
    const file = join(app, `${name}.ts`)
    writeFileSync(file, source)
    const program = ts.createProgram([file], {
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      strict: true,
      noEmit: true,
      skipLibCheck: false,
      types: [],
    })
    return ts
      .getPreEmitDiagnostics(program)
      .map((diagnostic) => ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'))
  }

  it("applies the app's own keyframes from each entry imported on its own", async () => {
    const app = await publishedOverlay()

    for (const [name, call] of [
      ['css-only', `import { css } from './styled-system/css'\nconst style = (s: Parameters<typeof css>[0]) => s`],
      [
        'patterns-only',
        `import { row } from './styled-system/patterns'\nconst style = (s: Parameters<typeof row>[0]) => s`,
      ],
    ]) {
      const errors = errorsFor(
        app,
        name,
        [
          call,
          `export const ok = style({ animationName: 'appFade' })`,
          `// @ts-expect-error not a keyframe of the app or the design system`,
          `export const nope = style({ animationName: 'nope' })`,
        ].join('\n'),
      )
      expect(errors, name).toEqual([])
    }
  })

  it('type-checks every generated declaration without TS7016', async () => {
    const app = await publishedOverlay()
    const declarations = readdirSync(join(app, 'styled-system'), { recursive: true })
      .map(String)
      .filter((file) => file.endsWith('.d.ts'))
      .map((file) => join(app, 'styled-system', file))
    const program = ts.createProgram(declarations, {
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      strict: true,
      noEmit: true,
      skipLibCheck: false,
      types: [],
    })
    const errors = ts
      .getPreEmitDiagnostics(program)
      .map((diagnostic) => ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'))

    expect(declarations.length).toBeGreaterThan(0)
    expect(errors).toEqual([])
  })
})
