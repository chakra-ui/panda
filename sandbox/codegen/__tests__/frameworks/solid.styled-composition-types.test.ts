import type { Component, ComponentProps } from 'solid-js'
import { describe, expectTypeOf, test } from 'vitest'
import { cva } from '../../styled-system-solid/css'
import { styled } from '../../styled-system-solid/jsx'
import type { StyledComponent, StyledVariantProps } from '../../styled-system-solid/types/jsx'

const tone = cva({ variants: { tone: { info: {}, danger: {} } } })
const size = cva({ variants: { size: { sm: {}, lg: {} } } })

const Base = styled('button', tone)
type BaseProps = ComponentProps<typeof Base>

describe('styled(Component, recipe) types - solid', () => {
  test('a styled component keeps its earlier variants', () => {
    const _Styled = styled(Base, size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'tone' | 'size'>()
  })

  test('a nested styled call keeps every variant', () => {
    const _Styled = styled(styled('button', tone), size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'tone' | 'size'>()
  })

  test('a styled component is assignable to a written-out type', () => {
    const _Rewrapped = styled(Base)

    expectTypeOf<typeof Base>().toExtend<StyledComponent<'button', { tone?: 'info' | 'danger' | undefined }>>()
    expectTypeOf<typeof _Rewrapped>().toExtend<StyledComponent<'button', { tone?: 'info' | 'danger' | undefined }>>()
    expectTypeOf<typeof Base>().toExtend<StyledComponent<any, any>>()
    expectTypeOf<typeof Base>().not.toExtend<StyledComponent<'button', { tone?: 'nope' }>>()
  })

  test('a component that accepts style props adds only the new variants', () => {
    const Plain: Component<BaseProps> = () => null
    const _Styled = styled(Plain, size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'size'>()
  })
})
