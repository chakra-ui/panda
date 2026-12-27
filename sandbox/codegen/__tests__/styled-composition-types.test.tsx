import type { ComponentProps, FC } from 'react'
import { describe, expectTypeOf, test } from 'vitest'
import { cva } from '../styled-system/css'
import { styled, type StyledComponent, type StyledVariantProps } from '../styled-system/jsx'
import { cva as libCva } from '../styled-system-format-names/css'
import { styled as libStyled } from '../styled-system-format-names/jsx'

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

  test('a styled component from another styled-system keeps its props and variants', () => {
    const Lib = libStyled('button', libCva({ variants: { tone: { info: {}, danger: {} } } }))
    const _Styled = styled(Lib, size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'tone' | 'size'>()
    expectTypeOf<ComponentProps<typeof _Styled>['tone']>().toEqualTypeOf<'info' | 'danger' | undefined>()
    expectTypeOf<ComponentProps<typeof _Styled>['type']>().toEqualTypeOf<ComponentProps<'button'>['type']>()
  })

  test('a re-wrapped styled component is assignable to a written-out type', () => {
    const _Rewrapped = styled(Base)

    expectTypeOf<typeof _Rewrapped>().toExtend<StyledComponent<'button', { tone?: 'info' | 'danger' | undefined }>>()
    expectTypeOf<typeof _Rewrapped>().toExtend<StyledComponent<any, any>>()
    expectTypeOf<StyledComponent<'a'>>().not.toExtend<StyledComponent<'button'>>()
  })

  test('a nested styled call keeps every variant', () => {
    const _Styled = styled(styled('button', tone), size)

    expectTypeOf<keyof StyledVariantProps<typeof _Styled>>().toEqualTypeOf<'tone' | 'size'>()
  })

  test('a generic styled component is assignable to a looser or narrower type', () => {
    const loosen = <T extends 'button' | 'a', P extends Record<string, unknown>>(component: StyledComponent<T, P>) => {
      const loose: StyledComponent<any, any> = component
      return loose
    }

    const narrow = <T extends 'button' | 'a', U extends T>(component: StyledComponent<T>) => {
      const narrowed: StyledComponent<U> = component
      return narrowed
    }

    expectTypeOf(narrow).toBeFunction()
    expectTypeOf(loosen).returns.toEqualTypeOf<StyledComponent<any, any>>()
    expectTypeOf<typeof Base>().not.toExtend<StyledComponent<'button', { tone?: 'nope' }>>()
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
