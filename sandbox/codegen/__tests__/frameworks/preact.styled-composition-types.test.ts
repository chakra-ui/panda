import { h, type ComponentProps, type JSX } from 'preact'
import { describe, expectTypeOf, test } from 'vitest'
import { cva } from '../../styled-system-preact/css'
import { styled } from '../../styled-system-preact/jsx'
import type { StyledVariantProps } from '../../styled-system-preact/types/jsx'

const tone = cva({ variants: { tone: { info: {}, danger: {} } } })
const size = cva({ variants: { size: { sm: {}, lg: {} } } })

const Base = styled('button', tone)
type BaseProps = ComponentProps<typeof Base>

describe('styled(Component, recipe) types - preact', () => {
  test('a styled component keeps its earlier variants', () => {
    const _Styled = styled(Base, size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'tone' | 'size'>()
  })

  test('a component that accepts style props adds only the new variants', () => {
    const Plain = (_props: BaseProps): JSX.Element => h('button', null)
    const _Styled = styled(Plain, size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'size'>()
  })
})
