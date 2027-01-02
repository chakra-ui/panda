import type { PatternHelpers } from '@pandacss/types'
import { describe, expect, test } from 'vitest'
import { patterns } from '../src/patterns'

const helpers = { map: (value: any, fn: (value: any) => any) => fn(value) } as PatternHelpers

describe('gridItem', () => {
  test('keeps the span when a start line is set', () => {
    expect(patterns.gridItem.transform?.({ colSpan: 2, colStart: 2, rowSpan: 3, rowStart: 4 }, helpers)).toMatchObject({
      gridColumn: 'span 2 / span 2',
      gridColumnStart: 2,
      gridRow: 'span 3 / span 3',
      gridRowStart: 4,
    })
  })

  test('uses a plain span without a start line', () => {
    expect(patterns.gridItem.transform?.({ colSpan: 2 }, helpers)).toMatchObject({ gridColumn: 'span 2' })
    expect(patterns.gridItem.transform?.({ colSpan: 2, colEnd: 4, rowSpan: 3, rowStart: 1 }, helpers)).toMatchObject({
      gridColumn: 'span 2',
      gridColumnEnd: 4,
      gridRow: 'span 3 / span 3',
    })
  })

  test('passes auto through', () => {
    expect(patterns.gridItem.transform?.({ colSpan: 'auto', colStart: 2 }, helpers)).toMatchObject({
      gridColumn: 'auto',
    })
  })
})
