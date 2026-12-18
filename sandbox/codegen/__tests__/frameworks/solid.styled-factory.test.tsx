/** @jsxImportSource solid-js */
import { render } from '@solidjs/testing-library'
import { createSignal } from 'solid-js'
import { describe, expect, test } from 'vitest'
import { Box, Stack, styled } from '../../styled-system-solid/jsx'
import { buttonWithCompoundVariants } from '../../styled-system-solid/recipes'

describe('styled factory with an inline recipe', () => {
  const Button = styled('button', {
    base: {
      color: 'red.500',
      bg: 'blue.500',
      _hover: {
        color: 'red.600',
        bg: 'blue.600',
      },
    },
    variants: {
      size: {
        sm: {
          fontSize: 'sm',
          px: 'sm',
          py: 'xs',
        },
        md: {
          fontSize: 'md',
          px: 'md',
          py: 'sm',
        },
        lg: {
          fontSize: 'lg',
          px: 'lg',
          py: 'md',
        },
      },
    },
    compoundVariants: [
      {
        size: 'lg',
        css: { px: '123px', zIndex: 1 },
      },
    ],
  })

  test('base styles', () => {
    const { container } = render(() => <Button>Click me</Button>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.500 bg_blue.500 hover:c_red.600 hover:bg_blue.600"
      >
        Click me
      </button>
    `)
  })

  test('variant styles', () => {
    const { container } = render(() => <Button size="sm">Click me</Button>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.500 bg_blue.500 hover:c_red.600 hover:bg_blue.600 fs_sm px_sm py_xs"
      >
        Click me
      </button>
    `)
  })

  test('compound variants', () => {
    const { container } = render(() => <Button size="lg">Click me</Button>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.500 bg_blue.500 hover:c_red.600 hover:bg_blue.600 fs_lg px_123px py_md z_1"
      >
        Click me
      </button>
    `)
  })

  test('custom className', () => {
    const { container } = render(() => (
      <Button class="custom-btn" size="sm">
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.500 bg_blue.500 hover:c_red.600 hover:bg_blue.600 fs_sm px_sm py_xs custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('style prop', () => {
    const { container } = render(() => (
      <Button class="custom-btn" mx="2">
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.500 bg_blue.500 hover:c_red.600 hover:bg_blue.600 mx_2 custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('style prop with variant', () => {
    const { container } = render(() => (
      <Button class="custom-btn" size="sm" mx="2">
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.500 bg_blue.500 hover:c_red.600 hover:bg_blue.600 fs_sm px_sm py_xs mx_2 custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('css prop', () => {
    const { container } = render(() => (
      <Button class="custom-btn" css={{ color: 'red.100', fontSize: 'md' }}>
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.100 bg_blue.500 hover:c_red.600 hover:bg_blue.600 fs_md custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('css prop with variant', () => {
    const { container } = render(() => (
      <Button class="custom-btn" size="sm" css={{ color: 'red.100', fontSize: 'md' }}>
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.100 bg_blue.500 hover:c_red.600 hover:bg_blue.600 fs_md px_sm py_xs custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('variant, style prop, css prop and className combined', () => {
    const { container } = render(() => (
      <Button class="custom-btn" css={{ color: 'red.200', fontSize: 'xl' }} size="lg" mx="2">
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="c_red.200 bg_blue.500 hover:c_red.600 hover:bg_blue.600 fs_xl px_123px py_md z_1 mx_2 custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('nested composition', () => {
    const StyledButton = styled('button', {
      base: {
        fontWeight: 'semibold',
        h: '10',
      },
      variants: {
        visual: {
          solid: {
            color: 'white',
          },
          outline: {
            borderColor: 'currentColor',
          },
        },
      },
    })
    const WithSize = styled(StyledButton, {
      base: {
        colorPalette: 'blue', // adding new key
      },
      variants: {
        size: {
          // new variant
          sm: { px: '2', fontSize: '12px' },
          lg: { px: '8', fontSize: '24px' },
        },
      },
    })
    const WithOverrides = styled(WithSize, {
      base: {
        borderWidth: '4px', // adding new key
        h: '20', // overriding 1st cva
      },
      variants: {
        visual: {
          outline: {
            // extend 1st cva
            colorPalette: 'red',
          },
        },
        size: {
          lg: { px: '12', fontSize: '32px' }, // override 2nd cva
          '2xl': { px: '20', fontSize: '40px' }, // add new one
        },
      },
    })

    const { container } = render(() => (
      <WithOverrides visual="outline" size="lg">
        Click me
      </WithOverrides>
    ))

    const { firstChild } = container as HTMLElement
    expect(firstChild).toMatchInlineSnapshot(`
      <button
        class="fw_semibold h_20 color-palette_red bd-w_4px bd-c_currentColor px_12 fs_32px"
      >
        Click me
      </button>
    `)

    expect(
      render(() => (
        <WithOverrides visual="solid" size="2xl">
          Click me
        </WithOverrides>
      )).container.firstChild,
    ).toMatchInlineSnapshot(`
      <button
        class="fw_semibold h_20 color-palette_blue bd-w_4px c_white px_20 fs_40px"
      >
        Click me
      </button>
    `)
  })
})

describe('styled factory with the buttonWithCompoundVariants config recipe', () => {
  const Button = styled('button', buttonWithCompoundVariants)

  test('base styles', () => {
    const { container } = render(() => <Button>Click me</Button>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_unstyled"
      >
        Click me
      </button>
    `)
  })

  test('variant styles', () => {
    const { container } = render(() => <Button size="sm">Click me</Button>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_unstyled button--size_sm"
      >
        Click me
      </button>
    `)
  })

  test('compound variants', () => {
    const { container } = render(() => <Button visual="solid">Click me</Button>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_solid button--compound__visual_solid"
      >
        Click me
      </button>
    `)
  })

  test('custom className', () => {
    const { container } = render(() => (
      <Button class="custom-btn" size="sm">
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_unstyled button--size_sm custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('style prop', () => {
    const { container } = render(() => (
      <Button class="custom-btn" mx="2">
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_unstyled mx_2 custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('style prop with variant', () => {
    const { container } = render(() => (
      <Button class="custom-btn" size="sm" mx="2">
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_unstyled button--size_sm mx_2 custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('css prop', () => {
    const { container } = render(() => (
      <Button class="custom-btn" css={{ color: 'red.100', fontSize: 'md' }}>
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_unstyled c_red.100 fs_md custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('css prop with variant', () => {
    const { container } = render(() => (
      <Button class="custom-btn" size="sm" css={{ color: 'red.100', fontSize: 'md' }}>
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_unstyled button--size_sm c_red.100 fs_md custom-btn"
      >
        Click me
      </button>
    `)
  })

  test('variant, style prop, css prop and className combined', () => {
    const { container } = render(() => (
      <Button class="custom-btn" css={{ color: 'red.200', fontSize: 'xl' }} size="md" visual="outline" mx="2">
        Click me
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_outline button--size_md button--compound__size_md__visual_outline mx_2 c_red.200 fs_xl custom-btn"
      >
        Click me
      </button>
    `)
  })
})

describe('styled elements and patterns', () => {
  test('html props', () => {
    const { container } = render(() => (
      <styled.div htmlWidth={123} height="123">
        Click me
      </styled.div>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="h_123"
        width="123"
      >
        Click me
      </div>
    `)
  })

  test('box pattern', () => {
    const { container } = render(() => <Box color="red.300">Click me</Box>)

    expect(container.firstChild).toMatchInlineSnapshot(
      `
      <div
        class="c_red.300"
      >
        Click me
      </div>
    `,
    )
  })

  test('stack pattern', () => {
    const { container } = render(() => (
      <Stack direction="column" color="red.400">
        Click me
      </Stack>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(
      `
      <div
        class="d_flex flex-d_column gap_8px c_red.400"
      >
        Click me
      </div>
    `,
    )
  })

  test('array css prop', () => {
    const { container } = render(() => (
      <styled.div css={[{ color: 'blue.300', backgroundColor: 'yellow.300' }, { backgroundColor: 'green.300' }]}>
        array css prop
      </styled.div>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(
      `
      <div
        class="c_blue.300 bg-c_green.300"
      >
        array css prop
      </div>
    `,
    )
  })
})

describe('styled factory with style defaultProps', () => {
  test('css and style props in defaultProps of an inline recipe', () => {
    const Card = styled('div', { base: { color: 'red.500' } }, { defaultProps: { css: { bg: 'blue.500' }, px: '2' } })

    const { container } = render(() => <Card>card</Card>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <div
        class="c_red.500 px_2 bg_blue.500"
      >
        card
      </div>
    `)
  })

  test('css in defaultProps of a config recipe', () => {
    const Button = styled('button', buttonWithCompoundVariants, { defaultProps: { css: { mx: '2' } } })

    const { container } = render(() => <Button>Click me</Button>)

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        class="button button--visual_unstyled mx_2"
      >
        Click me
      </button>
    `)
  })
})

describe('styled factory defaultProps', () => {
  test('an undefined prop keeps its default', () => {
    const Button = styled('button', buttonWithCompoundVariants, {
      defaultProps: { visual: 'solid', 'aria-label': 'Close' },
    })

    const { container } = render(() => (
      <Button visual={undefined} aria-label={undefined}>
        Close
      </Button>
    ))

    expect(container.firstChild).toMatchInlineSnapshot(`
      <button
        aria-label="Close"
        class="button button--visual_solid button--compound__visual_solid"
      >
        Close
      </button>
    `)
  })
})

describe('styled factory reactivity', () => {
  test('a style prop added after first render gets its class and stays off the element', () => {
    const Div = styled('div')
    const [on, setOn] = createSignal(false)

    const { container } = render(() => <Div {...(on() ? { boxShadow: 'lg' } : {})} />)
    const el = () => container.querySelector('div')!

    expect(el().getAttribute('class')).toBe('')

    setOn(true)
    expect(el().getAttribute('class')).toBe('bx-sh_lg')
    expect(el().hasAttribute('boxShadow')).toBe(false)

    setOn(false)
    expect(el().getAttribute('class')).toBe('')
  })

  test('children are not re-created when a style prop is added later', () => {
    const Div = styled('div')
    const [on, setOn] = createSignal(false)
    let renders = 0
    const Kid = () => {
      renders++
      return <span />
    }

    render(() => (
      <Div {...(on() ? { boxShadow: 'lg' } : {})}>
        <Kid />
      </Div>
    ))
    const initial = renders

    setOn(true)
    setOn(false)
    expect(renders).toBe(initial)
  })

  test('children are not re-created when shouldForwardProp keeps them back', () => {
    const Div = styled('div', {}, { shouldForwardProp: () => false })
    const [on, setOn] = createSignal(false)
    let renders = 0
    const Kid = () => {
      renders++
      return <span />
    }

    const { container } = render(() => (
      <Div {...(on() ? { boxShadow: 'lg' } : {})}>
        <Kid />
      </Div>
    ))
    const initial = renders

    setOn(true)
    expect(container.querySelector('div')?.getAttribute('class')).toBe('bx-sh_lg')
    setOn(false)
    expect(renders).toBe(initial)
  })

  test('a child that renders nothing is created once', () => {
    let renders = 0
    const Empty = () => {
      renders++
      return undefined
    }

    render(() => (
      <styled.div>
        <Empty />
      </styled.div>
    ))

    expect(renders).toBe(1)
  })

  test('a child that renders nothing is created once through nested styled()', () => {
    const Inner = styled('div')
    const Outer = styled((props: any) => <Inner {...props} />)
    let renders = 0
    const Empty = () => {
      renders++
      return undefined
    }

    render(() => (
      <Outer>
        <Empty />
      </Outer>
    ))

    expect(renders).toBe(1)
  })

  test('a pattern prop change updates the class', () => {
    const [direction, setDirection] = createSignal<'row' | 'column'>('row')

    const { container } = render(() => <Stack direction={direction()}>x</Stack>)
    setDirection('column')

    expect(container.firstElementChild?.getAttribute('class')).toBe('d_flex flex-d_column gap_8px')
  })

  test('an html prop change updates the attribute', () => {
    const [width, setWidth] = createSignal(1)

    const { container } = render(() => <styled.img htmlWidth={width()} />)
    setWidth(2)

    expect(container.firstElementChild?.getAttribute('width')).toBe('2')
  })

  test('an html prop added later through a spread sets the attribute', () => {
    const [on, setOn] = createSignal(false)

    const { container } = render(() => <styled.img {...(on() ? { htmlWidth: 2 } : {})} />)
    setOn(true)

    expect(container.firstElementChild?.getAttribute('width')).toBe('2')
  })
})
