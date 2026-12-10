import { describe, expect, it, vi } from 'vitest'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import {
  createEventDebouncer,
  formatWatchChange,
  formatWatchReady,
  formatWatchRebuildStart,
  formatWatchRebuildSuccess,
  handleWatchBatch,
  isFsEventsRescanError,
  isOutputEvent,
  isWatchableDirectory,
  normalizeParcelEvent,
  startProjectWatch,
} from '../src/watch'
import { createWatchLogger } from '../src/watch-logger'
import * as parcelWatcher from '@parcel/watcher'

vi.mock('@parcel/watcher', () => ({ subscribe: vi.fn() }))

describe('watch helpers', () => {
  it('normalizes parcel event types', () => {
    expect(normalizeParcelEvent({ type: 'create', path: '/x.tsx' })).toEqual({ kind: 'add', path: '/x.tsx' })
    expect(normalizeParcelEvent({ type: 'update', path: '/x.tsx' })).toEqual({ kind: 'change', path: '/x.tsx' })
    expect(normalizeParcelEvent({ type: 'delete', path: '/x.tsx' })).toEqual({ kind: 'unlink', path: '/x.tsx' })
  })

  it('recognizes recoverable @parcel/watcher re-scan errors', () => {
    // The three macOS FSEvents backpressure messages @parcel/watcher can surface.
    expect(
      isFsEventsRescanError(new Error('Events were dropped by the FSEvents client. File system must be re-scanned.')),
    ).toBe(true)
    expect(isFsEventsRescanError(new Error('Events were dropped by the kernel. File system must be re-scanned.'))).toBe(
      true,
    )
    expect(isFsEventsRescanError(new Error('Too many events. File system must be re-scanned.'))).toBe(true)

    // Genuine watcher failures (and non-errors) must not be treated as recoverable.
    expect(isFsEventsRescanError(new Error('Not a directory'))).toBe(false)
    expect(isFsEventsRescanError('must be re-scanned')).toBe(false)
    expect(isFsEventsRescanError(null)).toBe(false)
  })

  it('re-scans instead of crashing when the OS watcher drops events, and rethrows other errors', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-watch-'))
    let captured: ((error: Error | null, events: never[]) => void) | undefined

    vi.mocked(parcelWatcher.subscribe).mockImplementation(async (_dir, callback) => {
      captured = callback
      return { unsubscribe: () => Promise.resolve() }
    })

    const onRescan = vi.fn()
    const onSourceChange = vi.fn()
    const stop = await startProjectWatch({
      driver: { watchTargets: () => ({ config: [], dirs: [dir] }), isConfigFile: () => false } as any,
      cwd: dir,
      outdir: 'styled-system',
      onSourceChange,
      onConfigChange: vi.fn(),
      onRescan,
    })

    try {
      // A dropped-events backpressure signal must recover via a full re-scan, not crash.
      captured!(new Error('Events were dropped by the FSEvents client. File system must be re-scanned.'), [])
      await new Promise((resolve) => setTimeout(resolve, 0))
      expect(onRescan).toHaveBeenCalledTimes(1)
      expect(onSourceChange).not.toHaveBeenCalled()

      // Any other error is a genuine watcher failure and still propagates.
      expect(() => captured!(new Error('watcher backend crashed'), [])).toThrow('watcher backend crashed')
    } finally {
      await stop()
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('ignores the outdir as a plain path so Windows backslashes never reach the glob compiler', async () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-watch-'))
    const outdir = 'C:\\project\\styled-system'
    vi.mocked(parcelWatcher.subscribe).mockResolvedValue({ unsubscribe: () => Promise.resolve() })

    const stop = await startProjectWatch({
      driver: { watchTargets: () => ({ config: [], dirs: [dir] }), isConfigFile: () => false } as any,
      cwd: dir,
      outdir,
      onSourceChange: vi.fn(),
      onConfigChange: vi.fn(),
    })

    try {
      const ignore = vi.mocked(parcelWatcher.subscribe).mock.lastCall![2]!.ignore!
      expect(ignore).toContain(outdir)
      expect(ignore.filter((entry) => entry.includes('styled-system'))).toEqual([outdir])
    } finally {
      await stop()
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('debounces multiple events into one batch', async () => {
    vi.useFakeTimers()
    const calls: string[][] = []
    const debouncer = createEventDebouncer<string>((events) => void calls.push(events), 50)

    debouncer.push(['a'])
    debouncer.push(['b'])
    await vi.advanceTimersByTimeAsync(50)

    expect(calls).toEqual([['a', 'b']])
    vi.useRealTimers()
  })

  it('routes source events through applyChanges', async () => {
    const driver = {
      applyChanges: vi.fn(),
      reload: vi.fn(),
    } as any

    await handleWatchBatch(driver, {
      source: [{ kind: 'change', path: '/src/App.tsx' }],
      config: [],
    })

    expect(driver.applyChanges).toHaveBeenCalledWith([{ kind: 'change', path: '/src/App.tsx' }])
    expect(driver.reload).not.toHaveBeenCalled()
  })

  it('routes config events through reload before source changes', async () => {
    const driver = {
      applyChanges: vi.fn(),
      reload: vi.fn().mockResolvedValue({ hasChanged: true }),
    } as any

    await handleWatchBatch(driver, {
      source: [{ kind: 'change', path: '/src/App.tsx' }],
      config: [{ kind: 'change', path: '/panda.config.ts' }],
    })

    expect(driver.reload).toHaveBeenCalledTimes(1)
    expect(driver.applyChanges).toHaveBeenCalledWith([{ kind: 'change', path: '/src/App.tsx' }])
  })

  it('detects generated output events under the current outdir', () => {
    expect(
      isOutputEvent('/project', 'styled-system', { kind: 'change', path: '/project/styled-system/css/css.mjs' }),
    ).toBe(true)
    expect(
      isOutputEvent('/project', '/tmp/panda-system', { kind: 'change', path: '/tmp/panda-system/styles.css' }),
    ).toBe(true)
    expect(isOutputEvent('/project', 'styled-system', { kind: 'change', path: 'styled-system/styles.css' })).toBe(true)
    expect(isOutputEvent('/project', 'styled-system', { kind: 'change', path: '/project/src/App.tsx' })).toBe(false)
  })

  it('only treats existing directories as watchable', () => {
    const dir = mkdtempSync(join(tmpdir(), 'panda-watch-'))
    const file = join(dir, 'source.tsx')

    writeFileSync(file, '')

    try {
      expect(isWatchableDirectory(dir)).toBe(true)
      expect(isWatchableDirectory(file)).toBe(false)
      expect(isWatchableDirectory(join(dir, 'missing'))).toBe(false)
    } finally {
      rmSync(dir, { recursive: true, force: true })
    }
  })

  it('shows a source change outside the project as an absolute path', () => {
    expect(
      formatWatchChange('/project', { source: [{ kind: 'change', path: '/src/App.tsx' }], config: [] }),
    ).toMatchInlineSnapshot(`"watch: source changed /src/App.tsx"`)
  })

  it('shows a source change inside the project relative to it', () => {
    expect(
      formatWatchChange('/project', {
        source: [{ kind: 'change', path: '/project/src/App.tsx' }],
        config: [],
      }),
    ).toMatchInlineSnapshot(`"watch: source changed src/App.tsx"`)
  })

  it('counts config changes instead of listing them', () => {
    expect(
      formatWatchChange('/project', {
        source: [],
        config: [
          { kind: 'change', path: '/project/panda.config.ts' },
          { kind: 'change', path: '/project/panda.theme.ts' },
        ],
      }),
    ).toMatchInlineSnapshot(`"watch: 2 config files changed"`)
  })

  it('announces readiness with what it watches', () => {
    expect(
      formatWatchReady({ sourceDirs: 2, configFiles: 1, debounceMs: 25, outdir: 'styled-system' }),
    ).toMatchInlineSnapshot(`"watch: ready (2 source dirs, 1 config files, debounce 25ms, outdir styled-system)"`)
  })

  it('reports the start and end of a source rebuild', () => {
    const batch = { source: [{ kind: 'change' as const, path: '/src/App.tsx' }], config: [] }

    expect(formatWatchRebuildStart(batch)).toMatchInlineSnapshot(`"watch: rebuilding (1 source, 0 config)"`)
    expect(formatWatchRebuildSuccess(batch)).toMatchInlineSnapshot(`"watch: rebuilt 1 source events"`)
  })

  it('reports a config-only rebuild as a config reload', () => {
    expect(
      formatWatchRebuildSuccess({ source: [], config: [{ kind: 'change', path: '/panda.config.ts' }] }),
    ).toMatchInlineSnapshot(`"watch: config reloaded"`)
  })

  it('suppresses repeated watch log messages', () => {
    const logs: string[] = []
    const logger = createWatchLogger({ log: (message) => logs.push(message), error: (message) => logs.push(message) })

    logger.log('watch: rebuilt 1 source events')
    logger.log('watch: rebuilt 1 source events')
    logger.log('watch: rebuilt 1 source events')
    logger.log('watch: source changed src/App.tsx')
    logger.log('watch: rebuilt 1 source events')
    logger.error('watch: rebuild failed')
    logger.log('watch: rebuilt 1 source events')
    logger.log('watch: rebuilt 1 source events')

    expect(logs).toMatchInlineSnapshot(`
      [
        "watch: rebuilt 1 source events",
        "watch: source changed src/App.tsx",
        "watch: rebuild failed",
        "watch: rebuilt 1 source events",
      ]
    `)
  })

  it('can suppress variable watch messages with a stable key', () => {
    const logs: string[] = []
    const logger = createWatchLogger({ log: (message) => logs.push(message) })

    logger.log('analyze: refreshed source changed src/App.tsx in 18ms', { dedupeKey: 'refresh:src/App.tsx' })
    logger.log('analyze: refreshed source changed src/App.tsx in 12ms', { dedupeKey: 'refresh:src/App.tsx' })

    expect(logs).toMatchInlineSnapshot(`
      [
        "analyze: refreshed source changed src/App.tsx in 18ms",
      ]
    `)
  })
})
