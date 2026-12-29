import { createComponent, createMemo, createSignal, flush, merge, omit } from 'solid-js'
import { Dynamic, render } from '@solidjs/web'
import { afterEach, describe, expect, test } from 'vitest'
import { sva } from '../../../styled-system-solid-v2/css'
import { Stack, createSlotRecipeContext, styled } from '../../../styled-system-solid-v2/jsx'
import { slotButton } from '../../../styled-system-solid-v2/recipes'

type Props = Record<string, any>

let dispose: (() => void) | undefined

afterEach(() => {
  dispose?.()
  dispose = undefined
  document.body.innerHTML = ''
})

const mount = (fn: () => any) => {
  const container = document.createElement('div')
  document.body.appendChild(container)
  dispose = render(fn, container)
  flush()
  return container
}

const counter = (result: unknown) => {
  const counted = { renders: 0, Component: () => result as any }
  counted.Component = () => {
    counted.renders++
    return result as any
  }
  return counted
}

// Renders `icon` and `children` the way an element would: one read each.
const Host = (props: Props) => [props.icon, props.children] as any

const { withProvider, withContext } = createSlotRecipeContext(slotButton)
const Root = withProvider('div', 'root')

describe('solid-v2 styled factory', () => {
  test('a child that renders nothing is created once', () => {
    const child = counter(undefined)

    mount(() =>
      createComponent(styled(Host), {
        get children() {
          return createComponent(child.Component, {})
        },
      }),
    )

    expect(child.renders).toBe(1)
  })

  test('JSX in a prop that has a default is created once', () => {
    const icon = counter('icon')
    const WithDefault = styled(Host, {}, { defaultProps: { icon: 'default' } })

    mount(() =>
      createComponent(WithDefault, {
        get icon() {
          return createComponent(icon.Component, {})
        },
      }),
    )

    expect(icon.renders).toBe(1)
  })

  test.each(['children', 'icon'])('JSX in `%s` is not re-created when a spread changes', (prop) => {
    const [state, setState] = createSignal('a')
    const jsx = counter('jsx')
    const TrackedHost = (props: Props) => {
      const content = createMemo(() => props[prop])
      return createComponent(
        Dynamic as any,
        merge(omit(props, 'children', 'icon'), { component: 'p', children: content }),
      )
    }

    const container = mount(() =>
      createComponent(
        styled(TrackedHost),
        merge(() => ({ 'data-state': state() }), {
          get [prop]() {
            return createComponent(jsx.Component, {})
          },
        }) as any,
      ),
    )
    setState('b')
    flush()

    expect(container.firstElementChild?.getAttribute('data-state')).toBe('b')
    expect(jsx.renders).toBe(1)
  })

  test('typed text survives a spread change', () => {
    const [state, setState] = createSignal('a')

    const container = mount(() =>
      createComponent(
        styled.div,
        merge(() => ({ 'data-state': state(), htmlWidth: state() }), {
          get children() {
            return document.createElement('input')
          },
        }),
      ),
    )
    const input = container.querySelector('input')!
    input.value = 'typed'
    setState('b')
    flush()

    expect(container.firstElementChild?.getAttribute('data-state')).toBe('b')
    expect(container.firstElementChild?.getAttribute('width')).toBe('b')
    expect(container.querySelector('input')).toBe(input)
  })

  test('an html prop wins over the forwarded prop of the same name', () => {
    const [on, setOn] = createSignal(true)
    const Img = styled('img', {}, { forwardProps: ['width'] })

    const container = mount(() =>
      createComponent(Img, merge({ width: '1' }, () => (on() ? { htmlWidth: '2' } : {})) as any),
    )
    const width = () => container.querySelector('img')?.getAttribute('width')

    expect(width()).toBe('2')
    setOn(false)
    flush()
    expect(width()).toBe('1')
    setOn(true)
    flush()
    expect(width()).toBe('2')
  })

  test('an html prop change updates the attribute', () => {
    const [width, setWidth] = createSignal(1)

    const container = mount(() =>
      createComponent(styled.img, {
        get htmlWidth() {
          return width()
        },
      }),
    )
    setWidth(2)
    flush()

    expect(container.querySelector('img')?.getAttribute('width')).toBe('2')
  })

  test('a pattern prop change updates the class', () => {
    const [direction, setDirection] = createSignal<'row' | 'column'>('row')

    const container = mount(() =>
      createComponent(Stack, {
        get direction() {
          return direction()
        },
      }),
    )
    setDirection('column')
    flush()

    expect(container.firstElementChild?.getAttribute('class')).toBe('d_flex flex-d_column gap_8px')
  })
})

describe('solid-v2 slot recipe context', () => {
  test('a slot part renders its slot class and data-slot', () => {
    const container = mount(() => createComponent(Root, { visual: 'outline', class: 'custom' }))

    expect(container.innerHTML).toMatchInlineSnapshot(
      `"<div data-slot="root" class="slot-button__root slot-button__root--visual_outline custom"></div>"`,
    )
  })

  test('unstyled drops the slot class but keeps the user class and data-slot', () => {
    const container = mount(() => createComponent(Root, { unstyled: true, class: 'custom' }))

    expect(container.innerHTML).toMatchInlineSnapshot(`"<div data-slot="root" class="custom"></div>"`)
  })

  test('a runtime sva slot part applies its slot styles', () => {
    const card = createSlotRecipeContext(sva({ slots: ['root'], base: { root: { color: 'red.500' } } }))
    const CardRoot = card.withProvider('div', 'root')

    const container = mount(() => createComponent(CardRoot, { mx: '2' }))

    expect(container.innerHTML).toMatchInlineSnapshot(`"<div data-slot="root" class="c_red.500 mx_2"></div>"`)
  })

  test('JSX passed in a prop is not re-created when another prop changes on withProvider', () => {
    const icon = counter('icon')
    const IconRoot = withProvider(Host, 'root')
    const [title, setTitle] = createSignal('a')

    mount(() =>
      createComponent(IconRoot, {
        get title() {
          return title()
        },
        get icon() {
          return createComponent(icon.Component, {})
        },
      }),
    )
    setTitle('b')
    flush()

    expect(icon.renders).toBe(1)
  })

  test('JSX passed in a prop is not re-created when another prop changes on withContext', () => {
    const icon = counter('icon')
    const IconLabel = withContext(Host, 'icon')
    const [title, setTitle] = createSignal('a')

    mount(() =>
      createComponent(Root, {
        get children() {
          return createComponent(IconLabel, {
            get title() {
              return title()
            },
            get icon() {
              return createComponent(icon.Component, {})
            },
          })
        },
      }),
    )
    setTitle('b')
    flush()

    expect(icon.renders).toBe(1)
  })

  test('JSX in a prop that has a default is created once on a slot part', () => {
    const icon = counter('icon')
    const IconRoot = withProvider(Host, 'root', { defaultProps: { icon: 'default' } })

    mount(() =>
      createComponent(IconRoot, {
        get icon() {
          return createComponent(icon.Component, {})
        },
      }),
    )

    expect(icon.renders).toBe(1)
  })

  test('a child that renders nothing is created once in a slot part', () => {
    const child = counter(undefined)
    const EmptyRoot = withProvider(Host, 'root')

    mount(() =>
      createComponent(EmptyRoot, {
        get children() {
          return createComponent(child.Component, {})
        },
      }),
    )

    expect(child.renders).toBe(1)
  })
})

describe('solid-v2 forwarded slot styles', () => {
  const widthCard = createSlotRecipeContext(sva({ slots: ['root'], base: { root: { width: '4', color: 'red.500' } } }))
  const seen: Props = {}
  const WidthHost = (props: Props) => {
    seen.width = props.width
    seen.class = props.class
    return null as any
  }

  test('a slot style listed in forwardProps reaches the component', () => {
    const Part = widthCard.withProvider(WidthHost, 'root', { forwardProps: ['width'] })

    mount(() => createComponent(Part, {} as any))

    expect(seen.width).toBe('4')
    expect(seen.class).toBe('c_red.500')
  })
})

describe('solid-v2 props added after first render', () => {
  const spread = (on: () => boolean, extra: Props) => () => (on() ? extra : {})

  test('withProvider receives attributes and style props added later', () => {
    const [on, setOn] = createSignal(false)

    const container = mount(() => createComponent(Root, merge(spread(on, { 'aria-label': 'x', mx: '2' }))))
    setOn(true)
    flush()

    expect(container.firstElementChild?.getAttribute('aria-label')).toBe('x')
    expect(container.firstElementChild?.getAttribute('class')).toContain('mx_2')
  })

  test('withProvider applies a variant added later', () => {
    const [on, setOn] = createSignal(false)

    const container = mount(() => createComponent(Root, merge(spread(on, { visual: 'outline' }))))
    setOn(true)
    flush()

    expect(container.firstElementChild?.getAttribute('class')).toContain('slot-button__root--visual_outline')
  })

  test('withRootProvider receives attributes added later', () => {
    const RootProvider = createSlotRecipeContext(slotButton).withRootProvider('div')
    const [on, setOn] = createSignal(false)

    const container = mount(() => createComponent(RootProvider, merge(spread(on, { 'aria-label': 'x' }))))
    setOn(true)
    flush()

    expect(container.firstElementChild?.getAttribute('aria-label')).toBe('x')
  })

  test('an html prop added later through a spread sets the attribute', () => {
    const [on, setOn] = createSignal(false)

    const container = mount(() => createComponent(styled.img, merge(spread(on, { htmlWidth: 2 }))))
    setOn(true)
    flush()

    expect(container.querySelector('img')?.getAttribute('width')).toBe('2')
  })
})
