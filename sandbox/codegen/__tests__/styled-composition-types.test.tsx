import type { ComponentProps, FC } from 'react'
import { describe, expectTypeOf, test } from 'vitest'
import { cva } from '../styled-system/css'
import { styled, type StyledVariantProps } from '../styled-system/jsx'

const tone = cva({ variants: { tone: { info: {}, danger: {} } } })
const size = cva({ variants: { size: { sm: {}, lg: {} } } })

const Base = styled('button', tone)
type BaseProps = ComponentProps<typeof Base>

describe('styled(Component, recipe) types', () => {
  test('a styled component keeps its earlier variants', () => {
    const _Styled = styled(Base, size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'tone' | 'size'>()
    expectTypeOf<StyledVariantProps<typeof _Styled>['tone']>().toEqualTypeOf<'info' | 'danger' | undefined>()
  })

  test('a styled component with statics keeps its earlier variants', () => {
    const _Styled = styled(Object.assign(Base, { Icon: 'svg' }), size)

    expectTypeOf<StyledVariantProps<typeof _Styled>['tone']>().toEqualTypeOf<'info' | 'danger' | undefined>()
  })

  test('a function component that accepts style props adds only the new variants', () => {
    const Plain = (props: BaseProps & { label?: string }) => <Base {...props} />
    const _Styled = styled(Plain, size)

    expectTypeOf<StyledVariantProps<typeof _Styled>>().toEqualTypeOf<{ size?: 'sm' | 'lg' | undefined }>()
    expectTypeOf<ComponentProps<typeof _Styled>['label']>().toEqualTypeOf<string | undefined>()
    expectTypeOf<ComponentProps<typeof _Styled>['tone']>().toEqualTypeOf<'info' | 'danger' | undefined>()
  })

  test('an FC that accepts style props adds only the new variants', () => {
    const Plain: FC<BaseProps & { label?: string }> = (props) => <Base {...props} />
    const _Styled = styled(Plain, size)

    expectTypeOf<StyledVariantProps<typeof _Styled>>().toEqualTypeOf<{ size?: 'sm' | 'lg' | undefined }>()
    expectTypeOf<ComponentProps<typeof _Styled>['label']>().toEqualTypeOf<string | undefined>()
  })
})
