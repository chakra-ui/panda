import { mkdirSync, mkdtempSync, realpathSync, rmSync, unlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, relative } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { startProjectWatch, type WatchEvent } from '../src/watch'

const toPosix = (path: string) => path.replaceAll('\\', '/')

describe('startProjectWatch with the native watcher', () => {
  it.each([
    'styled-system',
    'ui/styled-system',
    'utils/styled-system',
    'xampp/styled-system',
    'c-app/styled-system',
    '0123/styled-system',
    'Program Files (x86)/styled-system',
    'app/[id]/styled-system',
    'café/styled-system',
    'packages/design system/src/styled-system',
  ])('ignores the outdir at %s and rebuilds for source changes', async (outdirPath) => {
    const dir = realpathSync(mkdtempSync(join(tmpdir(), 'panda-watch-native-')))
    const outdir = join(dir, ...outdirPath.split('/'))
    const parent = join(outdir, '..')
    mkdirSync(join(outdir, 'css'), { recursive: true })
    writeFileSync(join(outdir, 'stale.css'), '.a{}')

    const changes: WatchEvent[] = []
    const stop = await startProjectWatch({
      driver: { watchTargets: () => ({ config: [], dirs: [dir] }), isConfigFile: () => false } as any,
      cwd: dir,
      outdir,
      onSourceChange: (events) => void changes.push(...events),
      onConfigChange: vi.fn(),
    })

    try {
      writeFileSync(join(outdir, 'styles.css'), '.a{}')
      writeFileSync(join(outdir, 'styles.css'), '.b{}')
      writeFileSync(join(outdir, 'css', 'index.mjs'), 'export {}')
      mkdirSync(join(outdir, 'tokens', 'nested'), { recursive: true })
      writeFileSync(join(outdir, 'tokens', 'nested', 'index.mjs'), 'export {}')
      unlinkSync(join(outdir, 'stale.css'))
      writeFileSync(join(dir, 'App.tsx'), 'export {}')
      writeFileSync(join(parent, 'styled-system-other.ts'), 'export {}')

      const changed = () => changes.map((event) => toPosix(relative(dir, event.path)))
      const sibling = toPosix(relative(dir, join(parent, 'styled-system-other.ts')))
      await vi.waitFor(() => expect(changed()).toEqual(expect.arrayContaining(['App.tsx', sibling])), {
        timeout: 5000,
        interval: 50,
      })
      expect(changed().filter((path) => path === outdirPath || path.startsWith(`${outdirPath}/`))).toEqual([])
    } finally {
      await stop()
      rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 })
    }
  })
})
