import { describe, expect, it } from 'vitest'
import { loadGeneratedModule } from './generated-runtime'
import { createProject } from './test-utils'

const cases = {
  ternary: 'keyframes({ to: { opacity: ok ? 0 : 1 } })',
  key: 'keyframes({ from: { opacity: 0 }, ...(ok && { to: { opacity: 1 } }) })',
  value: "keyframes({ to: { opacity: 1, color: ok && 'red' } })",
  repeated: 'keyframes({ from: { top: ok ? 0 : 1 }, to: { top: !ok ? 0 : 1 } })',
  whole: 'keyframes(ok ? { to: { opacity: 0 } } : { to: { opacity: 1 } })',
  positionTry: "positionTry({ top: '1px', ...(ok && { left: '1px' }) })",
  viewTransition: 'viewTransition({ old: { opacity: ok ? 0 : 1 } })',
  nested: 'css({ animationName: keyframes({ to: { opacity: ok ? 0 : 1 } }) })',
  shorthand: 'css({ animation: `${keyframes({ to: { opacity: ok ? 0 : 1 } })} 1s` })',
}

describe('css factories with a condition', () => {
  it.each(Object.entries(cases))('%s: every name the runtime returns has CSS', async (_name, call) => {
    const compiler = createProject({ outExtension: 'mjs' })
    const runtime = await loadGeneratedModule<Record<string, unknown>>(compiler, {
      entry: 'css/index.mjs',
    })
    compiler.parseFileSource(
      'src/app.ts',
      `import { css, keyframes, positionTry, viewTransition } from '@panda/css'; export const make = (ok) => ${call}`,
    )
    const css = compiler.compile({ emitLayerDeclaration: false }).css.replace(/\\/g, '')

    const names = [...Object.keys(runtime)]
    const make = new Function(...names, 'ok', `return ${call}`)
    for (const ok of [true, false, undefined, null]) {
      expect(css).toContain(make(...names.map((name) => runtime[name]), ok))
    }
    expect(css).not.toContain('false')
  })
})
