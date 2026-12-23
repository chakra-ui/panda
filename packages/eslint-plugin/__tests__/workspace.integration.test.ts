import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, expect, test, vi } from 'vitest'
import { workspacePlugin } from '../src/workspace'
import type { PandaPlugin } from '../src/plugin'

const roots: string[] = []

afterEach(() => {
  for (const dir of roots.splice(0)) rmSync(dir, { recursive: true, force: true })
})

function fixture(pnpm = false) {
  const parent = realpathSync(mkdtempSync(join(tmpdir(), 'panda-workspace-')))
  roots.push(parent)
  const root = join(parent, 'workspace')
  mkdirSync(root)
  const workspaces = ['apps/*', 'packages/*', 'apps/web/packages/*', '!packages/excluded']
  if (pnpm) {
    writeFileSync(
      join(root, 'pnpm-workspace.yaml'),
      "packages:\n  - apps/*\n  - packages/*\n  - '!packages/excluded'\n",
    )
  } else {
    writeFileSync(join(root, 'package.json'), JSON.stringify({ workspaces }))
  }

  function project(path: string, name: string, ext = 'ts') {
    const dir = join(root, path)
    mkdirSync(join(dir, 'src'), { recursive: true })
    if (dir !== root) writeFileSync(join(dir, 'package.json'), JSON.stringify({ name }))
    writeFileSync(
      join(dir, 'panda.config.' + ext),
      `${ext.startsWith('c') ? 'module.exports =' : 'export default'} {
      include: ['src/**/*.tsx'],
      importMap: { css: ['@acme/css'], tokens: ['@acme/tokens'] },
      utilities: { color: { className: 'c', values: 'colors', shorthand: '${name}Color' } },
      theme: { tokens: { colors: { ${name}: { value: '#aaa' } } } },
    }`,
    )
  }

  function lint(plugin: PandaPlugin, file: string, token: string, rule = 'no-invalid-token-paths') {
    const report = vi.fn()
    const visitor = plugin.rules[rule].create({
      report,
      cwd: root,
      physicalFilename: file,
      sourceCode: { text: `import { token } from '@acme/tokens'; token('colors.${token}')` },
    })
    visitor.Program?.()
    return report.mock.calls.map(([item]) => item.messageId)
  }
  return { root, project, lint }
}

test.each([true, false])('routes sibling projects without a root config (pnpm: %s)', async (pnpm) => {
  const { root, project, lint } = fixture(pnpm)
  project('apps/web', 'web', 'mts')
  project('packages/ui', 'ui', 'mjs')
  project('packages/excluded', 'excluded')
  writeFileSync(join(root, 'packages/excluded/panda.config.ts'), "throw new Error('excluded config')")
  mkdirSync(join(root, 'packages/unlisted'))
  writeFileSync(join(root, 'packages/unlisted/panda.config.ts'), "throw new Error('no package.json')")
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, join(root, 'apps/web/src/a.tsx'), 'web')).toEqual([])
  expect(lint(plugin, 'packages/ui/src/a.tsx', 'web')).toEqual(['token'])
  expect(lint(plugin, 'apps/web/src/a.tsx', 'ui')).toEqual(['token'])
  expect(lint(plugin, 'packages/ui/src/a.tsx', 'ui')).toEqual([])
  expect(lint(plugin, 'packages/ui/src/a.tsx', 'ui', 'file-not-included')).toEqual([])
  expect(lint(plugin, 'packages/ui/outside.tsx', 'ui', 'file-not-included')).toEqual(['notIncluded'])
  expect(lint(plugin, 'packages/ui-extra/src/a.tsx', 'missing')).toEqual([])
  expect(lint(plugin, 'scripts/task.ts', 'missing')).toEqual([])
})

test('uses the nearest configured package and falls back to the root', async () => {
  const { root, project, lint } = fixture()
  project('.', 'root')
  project('apps/web', 'web', 'cts')
  project('apps/web/packages/icons', 'icons', 'cjs')
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, 'apps/web/packages/icons/src/a.tsx', 'icons')).toEqual([])
  expect(lint(plugin, 'apps/web/packages/icons/src/a.tsx', 'web')).toEqual(['token'])
  expect(lint(plugin, 'apps/web/src/a.tsx', 'web')).toEqual([])
  expect(lint(plugin, 'src/a.tsx', 'root')).toEqual([])
  expect(lint(plugin, 'src/a.tsx', 'web')).toEqual(['token'])
  expect(lint(plugin, 'apps/web-extra/src/a.tsx', 'web')).toEqual(['token'])
  expect(lint(plugin, '../outside.tsx', 'missing')).toEqual([])
  expect(lint(plugin, '<input>', 'missing')).toEqual([])
  expect(lint(plugin, '<stdin>', 'missing')).toEqual([])
  expect(lint(plugin, '-', 'missing')).toEqual([])
  expect(lint(plugin, 'untitled:app.tsx', 'missing')).toEqual([])
  expect(lint(plugin, 'vscode-notebook-cell:/example.tsx', 'missing')).toEqual([])
  expect(lint(plugin, '\0virtual.tsx', 'missing')).toEqual([])
})

test('keeps upward config discovery outside a workspace', async () => {
  const { root, project, lint } = fixture()
  writeFileSync(join(root, 'package.json'), '{}')
  project('..', 'parent')
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, join(root, 'src/a.tsx'), 'parent')).toEqual([])
  expect(lint(plugin, join(root, 'src/a.tsx'), 'missing')).toEqual(['token'])
})

test('never loads a config above a workspace, even if no package has a config', async () => {
  const { root, project, lint } = fixture()
  writeFileSync(join(root, '../panda.config.ts'), "throw new Error('parent config')")
  await expect(workspacePlugin(root)).rejects.toMatchObject({ code: 'ERR_PANDA_CONFIG_NOT_FOUND' })
  project('apps/web', 'web', 'js')
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, 'apps/web/src/a.tsx', 'missing')).toEqual(['token'])
  expect(lint(plugin, 'scripts/task.ts', 'missing')).toEqual([])
})

test('respects pnpm exclusions over package.json and skips unrelated manifests', async () => {
  const { root, project, lint } = fixture(true)
  writeFileSync(join(root, 'package.json'), JSON.stringify({ workspaces: ['packages/*'] }))
  project('apps/web', 'web')
  project('packages/excluded', 'excluded')
  mkdirSync(join(root, 'packages/other'))
  writeFileSync(join(root, 'packages/other/package.json'), '{invalid')
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, 'apps/web/src/a.tsx', 'missing')).toEqual(['token'])
  expect(lint(plugin, 'packages/excluded/src/a.tsx', 'missing')).toEqual([])
})

test('supports object workspaces and only loads configs inside the workspace', async () => {
  const { root, project, lint } = fixture()
  const packages = ['apps/*', '../outside/pkg', 'linked/*']
  writeFileSync(join(root, 'package.json'), JSON.stringify({ workspaces: { packages } }))
  writeFileSync(join(root, 'pnpm-workspace.yaml'), '# No pnpm packages')
  project('apps/web', 'web')
  project('../outside/pkg', 'outside')
  writeFileSync(join(root, '../outside/pkg/panda.config.ts'), "throw new Error('outside config')")
  symlinkSync(join(root, '../outside'), join(root, 'linked'), 'junction')
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, 'apps/web/src/a.tsx', 'missing')).toEqual(['token'])
  expect(lint(plugin, 'linked/pkg/src/a.tsx', 'missing')).toEqual([])

  writeFileSync(join(root, 'package.json'), JSON.stringify({ workspaces: ['linked/*'] }))
  await expect(workspacePlugin(root)).rejects.toMatchObject({ code: 'ERR_PANDA_CONFIG_NOT_FOUND' })
})

test('names the failing config and preserves the original message', async () => {
  const { root, project } = fixture()
  project('apps/web', 'web')
  writeFileSync(join(root, 'apps/web/panda.config.ts'), "throw new Error('broken workspace config')")
  await expect(workspacePlugin(root)).rejects.toThrow(/apps[\\/]web[\\/]panda\.config\.ts.*broken workspace config/s)
})

test('keeps single-project behavior when no packages have a config', async () => {
  const { root, project, lint } = fixture()
  project('.', 'root')
  mkdirSync(join(root, 'apps/web'), { recursive: true })
  writeFileSync(join(root, 'apps/web/package.json'), '{}')
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, 'apps/web/src/a.tsx', 'root')).toEqual([])
  expect(lint(plugin, 'apps/web/src/a.tsx', 'unknown')).toEqual(['token'])
})

test('matches package exclusions without dropping separately included children', async () => {
  const { root, project, lint } = fixture(true)
  writeFileSync(join(root, 'pnpm-workspace.yaml'), "packages: ['packages/**', '!packages/one', '!packages/two/**']\n")
  project('packages/one', 'one')
  project('packages/one/nested', 'nested')
  project('packages/two/nested', 'excluded')
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, 'packages/one/src/a.tsx', 'missing')).toEqual([])
  expect(lint(plugin, 'packages/one/nested/src/a.tsx', 'missing')).toEqual(['token'])
  expect(lint(plugin, 'packages/two/nested/src/a.tsx', 'missing')).toEqual([])
})

test('does not cross an empty workspace boundary', async () => {
  const { root } = fixture()
  writeFileSync(join(root, '../panda.config.ts'), "throw new Error('parent config')")
  writeFileSync(join(root, 'package.json'), JSON.stringify({ workspaces: [] }))
  await expect(workspacePlugin(root)).rejects.toMatchObject({ code: 'ERR_PANDA_CONFIG_NOT_FOUND' })
})

test('resolves directory aliases before selecting a package and checking include globs', async () => {
  const { root, project, lint } = fixture()
  project('apps/web', 'web')
  symlinkSync(join(root, 'apps/web'), join(root, 'alias'), 'junction')
  const plugin = await workspacePlugin(root)
  expect(lint(plugin, 'alias/src/a.tsx', 'missing')).toEqual(['token'])
  expect(lint(plugin, 'alias/src/a.tsx', 'web', 'file-not-included')).toEqual([])
})

test.skipIf(process.platform === 'win32')(
  'rejects config links outside the workspace before executing them',
  async () => {
    const { root } = fixture()
    mkdirSync(join(root, 'apps/web'), { recursive: true })
    writeFileSync(join(root, 'apps/web/package.json'), '{}')
    writeFileSync(join(root, '../outside.ts'), "throw new Error('outside config ran')")
    symlinkSync(join(root, '../outside.ts'), join(root, 'apps/web/panda.config.ts'))
    await expect(workspacePlugin(root)).rejects.toThrow(/panda\.config\.ts points outside the workspace/)
  },
)

test('uses project-specific utilities for fixes and tokens for suggestions', async () => {
  const { root, project } = fixture()
  project('apps/web', 'web')
  project('packages/ui', 'ui')
  const plugin = await workspacePlugin(root)

  for (const [dir, name] of [
    ['apps/web', 'web'],
    ['packages/ui', 'ui'],
  ]) {
    const context = {
      report: vi.fn(),
      cwd: root,
      filename: join(root, dir, 'src/a.tsx'),
      sourceCode: { text: "import { css } from '@acme/css'; css({ color: '#aaa' })" },
    }
    const replaceTextRange = vi.fn()
    plugin.rules['consistent-property-style'].create({ ...context, options: [{ style: 'shorthand' }] }).Program()
    expect(context.report).toHaveBeenCalledOnce()
    context.report.mock.calls[0][0].fix({ replaceTextRange })
    expect(replaceTextRange).toHaveBeenCalledWith(expect.any(Array), name + 'Color')

    context.report.mockClear()
    plugin.rules['prefer-token'].create(context).Program()
    expect(context.report).toHaveBeenCalledOnce()
    const { suggest } = context.report.mock.calls[0][0]
    expect(suggest).toHaveLength(1)
    expect(suggest[0].desc).toBe(`Use the token "${name}"`)
    suggest[0].fix({ replaceTextRange })
    expect(replaceTextRange).toHaveBeenLastCalledWith(expect.any(Array), `'${name}'`)
  }
})
