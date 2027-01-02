import type { PatternHelpers } from '@pandacss/types'
import { describe, expect, test } from 'vitest'
import { patterns } from '../src/patterns'

const helpers = {
  map: (value: any, fn: (value: any) => any) => (Array.isArray(value) ? value.map(fn) : fn(value)),
} as PatternHelpers
const gridItem = (props: Record<string, unknown>) => patterns.gridItem.transform?.(props, helpers)

describe('gridItem', () => {
  test('keeps the span when a start line is set', () => {
    expect(gridItem({ colSpan: 2, colStart: 2, rowSpan: 3, rowStart: 4 })).toMatchObject({
      gridColumn: 'span 2 / span 2',
      gridColumnStart: 2,
      gridRow: 'span 3 / span 3',
      gridRowStart: 4,
    })
  })

  test('uses the same span with or without a start line', () => {
    expect(gridItem({ colSpan: 2, rowSpan: 3 })).toMatchObject({
      gridColumn: 'span 2 / span 2',
      gridRow: 'span 3 / span 3',
    })
  })

  test('passes auto through', () => {
    expect(gridItem({ colSpan: 'auto', rowSpan: 'auto!' })).toMatchObject({ gridColumn: 'auto', gridRow: 'auto!' })
  })

  test('passes start and end lines through', () => {
    expect(gridItem({ colSpan: '1 / -1', rowSpan: '1 / -1!' })).toMatchObject({
      gridColumn: '1 / -1',
      gridRow: '1 / -1!',
    })
  })

  test('treats a slash inside calc as division', () => {
    expect(gridItem({ colSpan: 'calc(4 / 2)' })).toMatchObject({ gridColumn: 'span calc(4 / 2) / span calc(4 / 2)' })
  })

  test('marks the whole span as important', () => {
    expect(gridItem({ colSpan: '2!', rowSpan: '3 !important' })).toMatchObject({
      gridColumn: 'span 2 / span 2!',
      gridRow: 'span 3 / span 3!',
    })
  })

  test('skips null breakpoints', () => {
    expect(gridItem({ colSpan: [2, null, 3] })).toMatchObject({
      gridColumn: ['span 2 / span 2', null, 'span 3 / span 3'],
    })
  })
})
