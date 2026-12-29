import { describe, expect, test } from 'vitest'
import { patterns } from '../src/patterns'

describe('grid and wrap gap defaults', () => {
  test.each([
    [{}, '8px'],
    [{ rowGap: 0 }, undefined],
    [{ columnGap: 0 }, undefined],
    [{ rowGap: '0' }, undefined],
    [{ columnGap: '4' }, undefined],
  ] as const)('only defaults the gap when neither axis is set: %o', (props, expected) => {
    expect([patterns.grid.defaultValues(props).gap, patterns.wrap.transform(props).gap]).toEqual([expected, expected])
  })
})
