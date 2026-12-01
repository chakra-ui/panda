import { describe, expect, test } from 'vitest'
import { memo } from '../styled-system/helpers'

describe('memo', () => {
  test('does not keep the caller object', () => {
    let calls = 0
    const fn = memo((props: { size: string }) => {
      calls++
      return props.size
    })

    const props = { size: 'sm' }
    expect(fn(props)).toBe('sm')
    props.size = 'md'

    expect(fn({ size: 'sm' })).toBe('sm')
    expect(calls).toBe(1)
  })

  test('reads getter props once and caches by value', () => {
    let size = 'sm'
    let calls = 0
    const fn = memo((props: { size: string }) => {
      calls++
      return props.size
    })

    expect(
      fn({
        get size() {
          return size
        },
      }),
    ).toBe('sm')
    size = 'md'

    expect(fn({ size: 'sm' })).toBe('sm')
    expect(fn({ size: 'md' })).toBe('md')
    expect(calls).toBe(2)
  })

  test('caches the values the function saw', () => {
    let reads = 0
    const fn = memo((props: { size: string }) => props.size)

    expect(
      fn({
        get size() {
          return reads++ % 2 ? 'md' : 'sm'
        },
      }),
    ).toBe('md')
    expect(fn({ size: 'sm' })).toBe('sm')
  })

  test('hits for objects with inherited props', () => {
    let calls = 0
    const fn = memo((props: { size: string }) => {
      calls++
      return props.size
    })
    const props = Object.create({ size: 'sm' })

    fn(props)
    fn(props)
    expect(calls).toBe(1)
  })
})
