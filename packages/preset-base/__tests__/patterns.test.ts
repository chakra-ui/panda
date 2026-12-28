import type { PatternHelpers } from '@pandacss/types'
import { describe, expect, test } from 'vitest'
import { patterns } from '../src/patterns'

const helpers = { map: (value: any, fn: (value: any) => any) => fn(value) } as PatternHelpers

describe('gridItem', () => {
  test('keeps the span when a start or end line is set', () => {
    expect(patterns.gridItem.transform?.({ colSpan: 2, colStart: 2, rowSpan: 3, rowEnd: 4 }, helpers)).toMatchObject({
      gridColumn: 'span 2 / span 2',
      gridColumnStart: 2,
      gridRow: 'span 3 / span 3',
      gridRowEnd: 4,
    })
  })

  test('passes auto through', () => {
    expect(patterns.gridItem.transform?.({ colSpan: 'auto' }, helpers)).toMatchObject({ gridColumn: 'auto' })
  })
})
