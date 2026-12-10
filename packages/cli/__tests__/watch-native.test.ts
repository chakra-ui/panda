import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, relative } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { startProjectWatch, type WatchEvent } from '../src/watch'

describe('startProjectWatch with the native watcher', () => {
  it('subscribes with an absolute outdir and rebuilds only for source changes', async () => {
    const dir = realpathSync(mkdtempSync(join(tmpdir(), 'panda-watch-native-')))
    const outdir = join(dir, 'styled-system')
    mkdirSync(join(outdir, 'css'), { recursive: true })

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
      writeFileSync(join(outdir, 'css', 'index.mjs'), 'export {}')
      writeFileSync(join(dir, 'App.tsx'), 'export {}')
      writeFileSync(join(dir, 'styled-system-other.ts'), 'export {}')

      const changed = () => changes.map((event) => relative(dir, event.path).replaceAll('\\', '/'))
      await vi.waitFor(() => expect(changed()).toEqual(expect.arrayContaining(['App.tsx', 'styled-system-other.ts'])), {
        timeout: 5000,
        interval: 50,
      })
      expect(changed().filter((path) => path.startsWith('styled-system/'))).toEqual([])
    } finally {
      await stop()
      rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 50 })
    }
  })
})
