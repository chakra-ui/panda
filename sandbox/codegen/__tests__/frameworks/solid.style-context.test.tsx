/** @jsxImportSource solid-js */
import { render } from '@solidjs/testing-library'
import { createSignal } from 'solid-js'
import { describe, expect, test } from 'vitest'
import { createSlotRecipeContext } from '../../styled-system-solid/jsx'
import { slotButton } from '../../styled-system-solid/recipes'
import { sva } from '../../styled-system-solid/css'

const { withProvider, withContext } = createSlotRecipeContext(slotButton)

const Root = withProvider('div', 'root')
const Icon = withProvider('span', 'icon')
const Label = withContext('span', 'root')

describe('style context - solid', () => {
  test('context slots inherit the root variant, a nested provider slot does not', () => {
    const { container } = render(() => (
      <Root visual="outline">
        <Icon>Icon</Icon>
        <Label>Click me</Label>
      </Root>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="slot-button__root slot-button__root--visual_outline"
        data-slot="root"
      >
        <span
          class="slot-button__icon slot-button__icon--visual_unstyled"
          data-slot="icon"
        >
          Icon
        </span>
        <span
          class="slot-button__root slot-button__root--visual_outline"
          data-slot="root"
        >
          Click me
        </span>
      </div>
    `)
  })

  test('a context slot inherits the variant from its provider', () => {
    const { container } = render(() => (
      <Root visual="solid">
        <Label>Click me</Label>
      </Root>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="slot-button__root slot-button__root--visual_solid"
        data-slot="root"
      >
        <span
          class="slot-button__root slot-button__root--visual_solid"
          data-slot="root"
        >
          Click me
        </span>
      </div>
    `)
  })

  test('default props as object', () => {
    const RootWithDefaults = withProvider('div', 'root', { defaultProps: { 'data-testid': 'button-root' } })

    const { container } = render(() => (
      <RootWithDefaults visual="solid">
        <Label>Click me</Label>
      </RootWithDefaults>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="slot-button__root slot-button__root--visual_solid"
        data-slot="root"
        data-testid="button-root"
      >
        <span
          class="slot-button__root slot-button__root--visual_solid"
          data-slot="root"
        >
          Click me
        </span>
      </div>
    `)
  })

  test('default props as function', () => {
    const RootWithFunctionDefaults = withProvider('div', 'root', {
      defaultProps: () => ({
        'data-testid': 'button-root-function',
        'data-framework': 'solid',
      }),
    })

    const { container } = render(() => (
      <RootWithFunctionDefaults visual="solid">
        <Label>Click me</Label>
      </RootWithFunctionDefaults>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="slot-button__root slot-button__root--visual_solid"
        data-framework="solid"
        data-slot="root"
        data-testid="button-root-function"
      >
        <span
          class="slot-button__root slot-button__root--visual_solid"
          data-slot="root"
        >
          Click me
        </span>
      </div>
    `)
  })

  test('context default props as function can provide children', () => {
    const LabelWithDefaults = withContext('span', 'root', {
      defaultProps: () => ({
        class: 'fallback-label',
        children: <em>Default label</em>,
      }),
    })

    const { container } = render(() => (
      <Root visual="solid">
        <LabelWithDefaults />
      </Root>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="slot-button__root slot-button__root--visual_solid"
        data-slot="root"
      >
        <span
          class="slot-button__root slot-button__root--visual_solid fallback-label"
          data-slot="root"
        >
          <em>
            Default label
          </em>
        </span>
      </div>
    `)
  })

  test('forwardProps exposes the variant to the component', () => {
    const RootWithForward = withProvider('div', 'root', { forwardProps: ['visual'] })

    const { container } = render(() => <RootWithForward visual="outline" />)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="slot-button__root slot-button__root--visual_outline"
        data-slot="root"
        visual="outline"
      />
    `)
  })

  test('forwardProps stays reactive', () => {
    const [visual, setVisual] = createSignal<'outline' | 'solid'>('outline')
    const RootWithForward = withProvider('div', 'root', { forwardProps: ['visual'] })

    const { container } = render(() => <RootWithForward visual={visual()} />)
    const div = () => container.firstChild as HTMLElement

    expect(div().getAttribute('visual')).toBe('outline')

    setVisual('solid')
    expect(div().getAttribute('visual')).toBe('solid')
  })
})

describe('style context defaultProps', () => {
  test('an undefined prop keeps its default on withRootProvider', () => {
    const { withRootProvider } = createSlotRecipeContext(slotButton)
    const RootWithDefaults = withRootProvider((props: Record<string, unknown>) => <div {...props} />, {
      defaultProps: { 'aria-label': 'Close' },
    })

    const { container } = render(() => <RootWithDefaults aria-label={undefined}>Close</RootWithDefaults>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        aria-label="Close"
      >
        Close
      </div>
    `)
  })

  test('an undefined prop keeps its default on withProvider and withContext', () => {
    const RootWithDefaults = withProvider('div', 'root', { defaultProps: { 'aria-label': 'Close' } })
    const LabelWithDefaults = withContext('span', 'root', { defaultProps: { 'aria-label': 'Label' } })

    const { container } = render(() => (
      <RootWithDefaults aria-label={undefined}>
        <LabelWithDefaults aria-label={undefined}>Close</LabelWithDefaults>
      </RootWithDefaults>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        aria-label="Close"
        class="slot-button__root slot-button__root--visual_unstyled"
        data-slot="root"
      >
        <span
          aria-label="Label"
          class="slot-button__root slot-button__root--visual_unstyled"
          data-slot="root"
        >
          Close
        </span>
      </div>
    `)
  })
})

describe('style context PropsProvider', () => {
  test('PropsProvider sets variants and props on withProvider', () => {
    const { withProvider, withContext, PropsProvider } = createSlotRecipeContext(slotButton)
    const ButtonRoot = withProvider('div', 'root')
    const ButtonLabel = withContext('span', 'root')

    const { container } = render(() => (
      <PropsProvider value={{ visual: 'solid', 'data-testid': 'button' }}>
        <ButtonRoot>
          <ButtonLabel>Click me</ButtonLabel>
        </ButtonRoot>
      </PropsProvider>
    ))

    expect(container.querySelector('div')).toMatchInlineSnapshot(`
      <div
        class="slot-button__root slot-button__root--visual_solid"
        data-slot="root"
        data-testid="button"
      >
        <span
          class="slot-button__root slot-button__root--visual_solid"
          data-slot="root"
        >
          Click me
        </span>
      </div>
    `)
  })

  test('passed props override PropsProvider', () => {
    const { withProvider, PropsProvider } = createSlotRecipeContext(slotButton)
    const ButtonRoot = withProvider('div', 'root')

    const { container } = render(() => (
      <PropsProvider value={{ visual: 'solid' }}>
        <ButtonRoot visual="outline">Click me</ButtonRoot>
      </PropsProvider>
    ))

    expect(container.querySelector('div')).toMatchInlineSnapshot(`
      <div
        class="slot-button__root slot-button__root--visual_outline"
        data-slot="root"
      >
        Click me
      </div>
    `)
  })

  test('PropsProvider sets variants on withRootProvider', () => {
    const { withRootProvider, withContext, PropsProvider } = createSlotRecipeContext(slotButton)
    const ButtonRoot = withRootProvider((props: Record<string, unknown>) => <div {...props} />)
    const ButtonLabel = withContext('span', 'root')

    const { container } = render(() => (
      <PropsProvider value={{ visual: 'solid' }}>
        <ButtonRoot>
          <ButtonLabel>Click me</ButtonLabel>
        </ButtonRoot>
      </PropsProvider>
    ))

    expect(container.querySelector('div')).toMatchInlineSnapshot(`
      <div>
        <span
          class="slot-button__root slot-button__root--visual_solid"
          data-slot="root"
        >
          Click me
        </span>
      </div>
    `)
  })
})

describe('style context useClassNames', () => {
  test('a custom part updates when the root variant changes', () => {
    const [visual, setVisual] = createSignal<'outline' | 'solid'>('solid')
    const { withProvider, useClassNames } = createSlotRecipeContext(slotButton)
    const ButtonRoot = withProvider('div', 'root')
    const ButtonIcon = () => {
      const classes = useClassNames()
      return <svg class={classes().icon} />
    }

    const { container } = render(() => (
      <ButtonRoot visual={visual()}>
        <ButtonIcon />
      </ButtonRoot>
    ))
    const icon = () => container.querySelector('svg')?.getAttribute('class')

    expect(icon()).toBe('slot-button__icon slot-button__icon--visual_solid')

    setVisual('outline')
    expect(icon()).toBe('slot-button__icon slot-button__icon--visual_outline')
  })

  test('a custom part in an sva recipe gets the same class as withContext', () => {
    const [size, setSize] = createSignal<'sm' | 'lg'>('sm')
    const card = sva({
      className: 'card',
      slots: ['root', 'title'],
      variants: { size: { sm: { title: { fontSize: 'sm' } }, lg: { title: { fontSize: 'lg' } } } },
    })
    const { withProvider, withContext, useClassNames } = createSlotRecipeContext(card)
    const CardRoot = withProvider('div', 'root')
    const CardTitle = withContext('h2', 'title')
    const CustomTitle = () => {
      const classes = useClassNames()
      return <h3 class={classes().title} />
    }

    const { container } = render(() => (
      <CardRoot size={size()}>
        <CardTitle />
        <CustomTitle />
      </CardRoot>
    ))
    const classOf = (tag: string) => container.querySelector(tag)?.getAttribute('class')

    expect(classOf('h3')).toBe('fs_sm card__title')
    expect(classOf('h2')).toBe('fs_sm card__title')

    setSize('lg')
    expect(classOf('h3')).toBe('fs_lg card__title')
    expect(classOf('h2')).toBe('fs_lg card__title')
  })
})

describe('style context reactivity', () => {
  test('a withContext part follows the root variant', () => {
    const [visual, setVisual] = createSignal<'outline' | 'solid'>('solid')

    const { container } = render(() => (
      <Root visual={visual()}>
        <Label>Click me</Label>
      </Root>
    ))
    const label = () => container.querySelector('span')?.getAttribute('class')

    expect(label()).toBe('slot-button__root slot-button__root--visual_solid')

    setVisual('outline')
    expect(label()).toBe('slot-button__root slot-button__root--visual_outline')
  })

  test('a runtime sva slot root applies a variant turned on after first render', () => {
    const card = createSlotRecipeContext(
      sva({ slots: ['root'], variants: { elevated: { true: { root: { boxShadow: 'lg' } } } } }),
    )
    const CardRoot = card.withProvider('div', 'root')
    const [elevated, setElevated] = createSignal(false)

    const { container } = render(() => <CardRoot elevated={elevated()} />)
    const root = () => container.querySelector('div')!

    expect(root().getAttribute('class')).toBe('')

    setElevated(true)
    expect(root().getAttribute('class')).toBe('bx-sh_lg')
    expect(root().hasAttribute('boxShadow')).toBe(false)

    setElevated(false)
    expect(root().getAttribute('class')).toBe('')
  })

  test('withRootProvider renders a tag name', () => {
    const card = createSlotRecipeContext(sva({ slots: ['root'], base: { root: { color: 'red' } } }))
    const CardRoot = card.withRootProvider('section')

    const { container } = render(() => <CardRoot>hello</CardRoot>)

    expect(container.querySelector('section')?.textContent).toBe('hello')
  })

  test('withRootProvider passes a component prop through to a custom component', () => {
    const card = createSlotRecipeContext(sva({ slots: ['root'], base: {} }))
    const Inner = (props: { component?: string }) => <div data-component={props.component} />
    const CardRoot = card.withRootProvider(Inner)

    const { container } = render(() => <CardRoot component="mine" />)

    expect(container.querySelector('div')?.getAttribute('data-component')).toBe('mine')
  })

  test('a child that renders nothing is created once in a slot part', () => {
    let renders = 0
    const Empty = () => {
      renders++
      return null
    }

    render(() => (
      <Root>
        <Label>
          <Empty />
        </Label>
      </Root>
    ))

    expect(renders).toBe(1)
  })

  test('JSX passed in a prop is not re-created when another prop changes on withProvider', () => {
    const IconRoot = withProvider((props: any) => <div class={props.class}>{props.icon}</div>, 'root')
    const [title, setTitle] = createSignal('a')
    let renders = 0
    const Spinner = () => {
      renders++
      return <span />
    }

    const { container } = render(() => <IconRoot title={title()} icon={<Spinner />} />)
    setTitle('b')

    expect(renders).toBe(1)
    expect(container.querySelector('span')).not.toBeNull()
  })

  test('JSX passed in a prop is not re-created when another prop changes on withContext', () => {
    const IconLabel = withContext((props: any) => <span class={props.class}>{props.icon}</span>, 'root')
    const [title, setTitle] = createSignal('a')
    let renders = 0
    const Spinner = () => {
      renders++
      return <i />
    }

    const { container } = render(() => (
      <Root>
        <IconLabel title={title()} icon={<Spinner />} />
      </Root>
    ))
    setTitle('b')

    expect(renders).toBe(1)
    expect(container.querySelector('i')).not.toBeNull()
  })

  test('unstyled drops the slot class but keeps the user class and data-slot', () => {
    const { container } = render(() => (
      <Root unstyled class="custom">
        x
      </Root>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="custom"
        data-slot="root"
      >
        x
      </div>
    `)
  })

  test('a style prop passed as undefined removes the slot style on a runtime sva part', () => {
    const card = createSlotRecipeContext(sva({ slots: ['root'], base: { root: { color: 'red.500', mx: '2' } } }))
    const CardRoot = card.withProvider('div', 'root')

    const { container } = render(() => <CardRoot color={undefined} />)

    expect(container.firstElementChild?.getAttribute('class')).toBe('mx_2')
  })
})

describe('style context forwarded slot styles', () => {
  const widthCard = createSlotRecipeContext(sva({ slots: ['root', 'label'], base: { root: { width: '4', color: 'red.500' }, label: { width: '2' } } }))
  const WidthHost = (props: { class?: string; width?: string }) => <div class={props.class} data-width={props.width} />

  test('a slot style listed in forwardProps reaches the component on withProvider', () => {
    const Part = widthCard.withProvider(WidthHost, 'root', { forwardProps: ['width'] })

    const { container } = render(() => <Part />)

    expect(container.firstElementChild?.getAttribute('data-width')).toBe('4')
    expect(container.firstElementChild?.getAttribute('class')).toBe('c_red.500')
  })

  test('a slot style accepted by shouldForwardProp reaches the component on withProvider', () => {
    const Part = widthCard.withProvider(WidthHost, 'root', { shouldForwardProp: (prop: string) => prop === 'width' })

    const { container } = render(() => <Part />)

    expect(container.firstElementChild?.getAttribute('data-width')).toBe('4')
    expect(container.firstElementChild?.getAttribute('class')).toBe('c_red.500')
  })

  test('a slot style listed in forwardProps reaches the component on withContext', () => {
    const Root = widthCard.withProvider('div', 'root')
    const Label = widthCard.withContext(WidthHost, 'label', { forwardProps: ['width'] })

    const { container } = render(() => (
      <Root>
        <Label />
      </Root>
    ))

    expect(container.querySelector('[data-width]')?.getAttribute('data-width')).toBe('2')
  })

  test('a slot style that is also a variant key is forwarded on withProvider', () => {
    const variantCard = createSlotRecipeContext(
      sva({
        slots: ['root', 'label'],
        base: { root: { width: '4' }, label: { width: '2' } },
        variants: { width: { wide: { root: { color: 'red.500' } } } },
      }),
    )
    const Part = variantCard.withProvider(WidthHost, 'root', { forwardProps: ['width'] })

    const { container } = render(() => <Part />)

    expect(container.firstElementChild?.getAttribute('data-width')).toBe('4')
  })

  test('a slot style that is also a variant key is forwarded on withContext', () => {
    const variantCard = createSlotRecipeContext(
      sva({
        slots: ['root', 'label'],
        base: { root: { width: '4' }, label: { width: '2' } },
        variants: { width: { wide: { root: { color: 'red.500' } } } },
      }),
    )
    const Root = variantCard.withProvider('div', 'root')
    const Label = variantCard.withContext(WidthHost, 'label', { forwardProps: ['width'] })

    const { container } = render(() => (
      <Root>
        <Label />
      </Root>
    ))

    expect(container.querySelector('[data-width]')?.getAttribute('data-width')).toBe('2')
  })

  test('a passed prop overrides the forwarded slot style', () => {
    const Part = widthCard.withProvider(WidthHost, 'root', { forwardProps: ['width'] })

    const { container } = render(() => <Part width="8" />)

    expect(container.firstElementChild?.getAttribute('data-width')).toBe('8')
  })
})

describe('style context props added after first render', () => {
  test('withProvider receives attributes and style props added later', () => {
    const [on, setOn] = createSignal(false)

    const { container } = render(() => <Root {...(on() ? { 'aria-label': 'x', mx: '2' } : {})} />)
    setOn(true)

    expect(container.firstElementChild?.getAttribute('aria-label')).toBe('x')
    expect(container.firstElementChild?.getAttribute('class')).toContain('mx_2')
  })

  test('withProvider applies a variant added later', () => {
    const [on, setOn] = createSignal(false)

    const { container } = render(() => <Root {...(on() ? { visual: 'outline' } : {})} />)
    setOn(true)

    expect(container.firstElementChild?.getAttribute('class')).toContain('slot-button__root--visual_outline')
  })

  test('a runtime sva withProvider part receives style props added later', () => {
    const card = createSlotRecipeContext(sva({ slots: ['root'], base: { root: { color: 'red.500' } } }))
    const CardRoot = card.withProvider('div', 'root')
    const [on, setOn] = createSignal(false)

    const { container } = render(() => <CardRoot {...(on() ? { 'aria-label': 'x', mx: '2' } : {})} />)
    setOn(true)

    expect(container.firstElementChild?.getAttribute('aria-label')).toBe('x')
    expect(container.firstElementChild?.getAttribute('class')).toBe('c_red.500 mx_2')
  })

  test('withRootProvider receives attributes added later', () => {
    const { withRootProvider } = createSlotRecipeContext(slotButton)
    const RootProvider = withRootProvider('div')
    const [on, setOn] = createSignal(false)

    const { container } = render(() => <RootProvider {...(on() ? { 'aria-label': 'x' } : {})} />)
    setOn(true)

    expect(container.firstElementChild?.getAttribute('aria-label')).toBe('x')
  })
})
