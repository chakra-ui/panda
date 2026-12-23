// @vitest-environment node
import { execFileSync, spawnSync } from 'node:child_process'
import { cpSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { afterEach, beforeEach, expect, test } from 'vitest'

const require = createRequire(import.meta.url)
const panda = join(dirname(require.resolve('@pandacss/dev/package.json')), 'bin.js')
const oxlint = join(dirname(require.resolve('oxlint/package.json')), 'bin/oxlint')
const plugin = require.resolve('@pandacss/eslint-plugin/oxlint')
let cwd: string

beforeEach(() => {
  cwd = realpathSync(mkdtempSync(join(tmpdir(), 'panda-oxlint-')))
  writeFileSync(
    join(cwd, '.oxlintrc.json'),
    JSON.stringify({
      jsPlugins: [plugin],
      rules: {
        '@pandacss/no-invalid-token-paths': 'error',
        '@pandacss/file-not-included': 'error',
        '@pandacss/no-unsafe-token-fn-usage': 'warn',
      },
    }),
  )
})

afterEach(() => rmSync(cwd, { recursive: true, force: true }))

function runOxlint(args: string[], configPath?: string) {
  const run = spawnSync(process.execPath, [oxlint, '-f', 'json', ...args], {
    cwd,
    env: { ...process.env, PANDA_CONFIG_PATH: configPath },
    encoding: 'utf8',
  })
  expect(run.status, run.stderr + run.stdout).toBe(1)
  const { diagnostics } = JSON.parse(run.stdout)
  return diagnostics
    .map((d: { filename: string; code: string; message: string }) => [
      d.filename.replaceAll('\\', '/'),
      d.code,
      d.message,
    ])
    .sort()
}

test('one Oxlint run checks and fixes a design system and its consumer', () => {
  writeFileSync(join(cwd, 'pnpm-workspace.yaml'), 'packages:\n  - apps/*\n  - packages/*\n')
  const ui = join(cwd, 'packages/ui')
  const web = join(cwd, 'apps/web')
  for (const [dir, name] of [
    [ui, '@acme/ui'],
    [web, '@acme/web'],
  ]) {
    mkdirSync(join(dir, 'src'), { recursive: true })
    writeFileSync(join(dir, 'package.json'), JSON.stringify({ name, version: '1.0.0' }))
  }
  writeFileSync(
    join(ui, 'panda.config.ts'),
    `export default {
      include: ['src/**/*.tsx'],
      theme: { tokens: { colors: { ui: { value: '#abc' } } } },
      utilities: { color: { className: 'c', values: 'colors' } },
    }`,
  )
  execFileSync(process.execPath, [panda, 'lib'], { cwd: ui })
  cpSync(ui, join(cwd, 'node_modules/@acme/ui'), { recursive: true })
  writeFileSync(
    join(web, 'panda.config.ts'),
    `export default {
      designSystem: '@acme/ui',
      include: ['src/**/*.tsx'],
      theme: { extend: { tokens: { colors: { web: { value: '#def' } } } } },
    }`,
  )
  writeFileSync(
    join(ui, 'src/button.tsx'),
    `import { css } from '../styled-system/css'
css({ color: '{colors.ui}' })
css({ color: '{colors.web}' })`,
  )
  writeFileSync(
    join(web, 'src/app.tsx'),
    `import { css } from '@acme/ui/css'
css({ color: '{colors.ui}' })
css({ color: '{colors.web}' })
css({ color: '{colors.missing}' })`,
  )

  expect(runOxlint(['--fix', 'apps/web/src', 'packages/ui/src'])).toEqual([
    ['apps/web/src/app.tsx', '@pandacss(no-invalid-token-paths)', 'Panda token "colors.missing" was not found.'],
    ['packages/ui/src/button.tsx', '@pandacss(no-invalid-token-paths)', 'Panda token "colors.web" was not found.'],
  ])
  expect(readFileSync(join(ui, 'src/button.tsx'), 'utf8')).toContain("color: 'ui'")
  const app = readFileSync(join(web, 'src/app.tsx'), 'utf8')
  expect(app).toContain("color: 'ui'")
  expect(app).toContain("color: 'web'")
})

test('PANDA_CONFIG_PATH bypasses workspace discovery', () => {
  mkdirSync(join(cwd, 'app'))
  writeFileSync(join(cwd, 'package.json'), JSON.stringify({ workspaces: ['app'] }))
  writeFileSync(join(cwd, 'app/package.json'), '{}')
  writeFileSync(join(cwd, 'app/panda.config.ts'), "throw new Error('should not load')")
  writeFileSync(join(cwd, 'custom.ts'), "export default { include: ['app/**/*.tsx'] }")
  writeFileSync(join(cwd, 'app/app.tsx'), "import { token } from '../styled-system/tokens'; token('colors.missing')")
  expect(runOxlint(['app/app.tsx'], './custom.ts')).toEqual([
    ['app/app.tsx', '@pandacss(no-invalid-token-paths)', 'Panda token "colors.missing" was not found.'],
  ])
})
