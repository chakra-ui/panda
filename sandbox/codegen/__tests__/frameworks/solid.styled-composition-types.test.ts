import type { Component, ComponentProps } from 'solid-js'
import { describe, expectTypeOf, test } from 'vitest'
import { cva } from '../../styled-system-solid/css'
import { styled } from '../../styled-system-solid/jsx'
import type { StyledVariantProps } from '../../styled-system-solid/types/jsx'

const tone = cva({ variants: { tone: { info: {}, danger: {} } } })
const size = cva({ variants: { size: { sm: {}, lg: {} } } })

const Base = styled('button', tone)
type BaseProps = ComponentProps<typeof Base>

describe('styled(Component, recipe) types - solid', () => {
  test('a styled component keeps its earlier variants', () => {
    const _Styled = styled(Base, size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'tone' | 'size'>()
  })

  test('a component that accepts style props adds only the new variants', () => {
    const Plain: Component<BaseProps> = () => null
    const _Styled = styled(Plain, size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'size'>()
  })
})
