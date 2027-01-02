import { describe, expect, test } from 'vitest'
import { css } from '../styled-system/css/css'
import { firstThatWorks } from '../styled-system/css/first-that-works'

describe('css', () => {
  test('native CSS prop and value', () => {
    const className = css({ display: 'flex' })

    expect(className).toMatchInlineSnapshot('"d_flex"')
  })

  test('corner-shape squircle', () => {
    const className = css({ borderRadius: '50%', cornerShape: 'squircle', cornerTopLeftShape: 'superellipse(2)' })

    expect(className).toMatchInlineSnapshot(`"bdr_50% corner-shape_squircle corner-top-left-shape_superellipse(2)"`)
  })

  test('newer CSS properties', () => {
    const className = css({ baselineSource: 'last', dynamicRangeLimit: 'standard', textDecorationInset: 'auto' })

    expect(className).toMatchInlineSnapshot(
      `"baseline-source_last dynamic-range-limit_standard text-decoration-inset_auto"`,
    )
  })

  test('token value', () => {
    const className = css({ color: 'blue.300' })

    expect(className).toMatchInlineSnapshot(`"c_blue.300"`)
  })

  test('utility prop', () => {
    const className = css({ srOnly: true })

    expect(className).toMatchInlineSnapshot('"sr_true"')
  })

  test('shorthand prop', () => {
    const className = css({ bg: 'red' })

    expect(className).toMatchInlineSnapshot('"bg_red"')
  })

  test('object condition prop', () => {
    const className = css({ bg: { _hover: 'yellow.100' } })

    expect(className).toMatchInlineSnapshot('"hover:bg_yellow.100"')
  })

  test('condition prop', () => {
    const className = css({ _hover: { bg: 'yellow.200' } })

    expect(className).toMatchInlineSnapshot('"hover:bg_yellow.200"')
  })

  test('nested condition prop', () => {
    const className = css({ _hover: { _dark: { bg: 'pink' } } })

    expect(className).toMatchInlineSnapshot('"hover:dark:bg_pink"')
  })

  test('arbitrary value', () => {
    const className = css({ color: '#fff' })

    expect(className).toMatchInlineSnapshot(`"c_#fff"`)
  })

  test('arbitrary selector', () => {
    const className = css({ ['&:data-panda']: { display: 'flex' } })

    expect(className).toMatchInlineSnapshot('"[&:data-panda]:d_flex"')
  })

  test('responsive condition', () => {
    const className = css({ sm: { bg: 'purple' } })

    expect(className).toMatchInlineSnapshot('"sm:bg_purple"')
  })

  test('responsive array syntax prop', () => {
    const className = css({ bg: ['cyan.100', 'cyan.200', null, undefined, 'cyan.300'] })

    expect(className).toMatchInlineSnapshot('"bg_cyan.100 sm:bg_cyan.200 xl:bg_cyan.300"')
  })

  test('using inline token helper - in value', () => {
    const className = css({ border: '1px solid token(colors.blue.400)' })

    expect(className).toMatchInlineSnapshot(`"bd_1px_solid_token(colors.blue.400)"`)
  })

  test('using inline token helper - in condition', () => {
    const className = css({ '@media screen and (min-width: token(sizes.4xl))': { bg: 'blue.500' } })

    expect(className).toMatchInlineSnapshot('"[@media_screen_and_(min-width:_token(sizes.4xl))]:bg_blue.500"')
  })

  test('nested condition prop with array syntax', () => {
    const className = css({ _hover: { _dark: { bg: ['pink.100', 'pink.200'] } } })

    expect(className).toMatchInlineSnapshot('"hover:dark:bg_pink.100 hover:dark:sm:bg_pink.200"')
  })

  test('longhand written after its shorthand wins', () => {
    const className = css({ bgColor: 'red.100', backgroundColor: 'red.200' })

    expect(className).toMatchInlineSnapshot(`"bg-c_red.200"`)
  })

  test('shorthand written after its longhand wins', () => {
    const className = css({ backgroundColor: 'red.300', bgColor: 'red.400' })

    expect(className).toMatchInlineSnapshot(`"bg-c_red.400"`)
  })

  test('merging styles', () => {
    const className = css({ fontSize: 'sm', bgColor: 'red.500' }, { backgroundColor: 'red.600' })

    expect(className).toMatchInlineSnapshot(`"fs_sm bg-c_red.600"`)
  })

  test('merging styles with nested conditions', () => {
    const className = css({ fontSize: 'sm', _hover: { color: 'green.100' } }, { _hover: { color: 'green.200' } })

    expect(className).toMatchInlineSnapshot(`"fs_sm hover:c_green.200"`)
  })

  test('merging styles with object condition prop', () => {
    const className = css({ fontSize: 'md' }, { fontSize: { base: 'lg', sm: 'xs' } })

    expect(className).toMatchInlineSnapshot('"fs_lg sm:fs_xs"')
  })

  test('merging styles with array item', () => {
    const className = css({ fontSize: 'sm', bgColor: 'red.500' }, [
      { backgroundColor: 'red.600' },
      { fontSize: '12px' },
    ])

    expect(className).toMatchInlineSnapshot(`"fs_12px bg-c_red.600"`)
  })

  test('important value', () => {
    // must match the emitted `.p_0\!` rule, or the !important declaration never applies
    const className = css({ padding: '0 !important' })

    expect(className).toMatchInlineSnapshot('"p_0!"')
  })

  test('important value with token and condition', () => {
    const className = css({ zIndex: '1002 !important', _hover: { color: 'red.500 !important' } })

    expect(className).toMatchInlineSnapshot('"z_1002! hover:c_red.500!"')
  })

  test('multiline string value', () => {
    const className = css({
      margin: `
        1rem
        2rem
      `,
    })

    expect(className).toMatchInlineSnapshot('"m_1rem_2rem"')
  })
})

describe('css.raw', () => {
  test('native CSS prop and value', () => {
    const styles = css.raw({ display: 'flex' })

    expect(styles).toMatchInlineSnapshot(`
      {
        "display": "flex",
      }
    `)
  })

  test('token value', () => {
    const styles = css.raw({ color: 'blue.300' })

    expect(styles).toMatchInlineSnapshot(`
      {
        "color": "blue.300",
      }
    `)
  })

  test('utility prop', () => {
    const styles = css.raw({ srOnly: true })

    expect(styles).toMatchInlineSnapshot(`
      {
        "srOnly": true,
      }
    `)
  })

  test('shorthand prop', () => {
    const styles = css.raw({ bg: 'red' })

    expect(styles).toMatchInlineSnapshot(`
      {
        "bg": "red",
      }
    `)
  })

  test('object condition prop', () => {
    const styles = css.raw({ bg: { _hover: 'yellow.100' } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "bg": {
          "_hover": "yellow.100",
        },
      }
    `)
  })

  test('condition prop', () => {
    const styles = css.raw({ _hover: { bg: 'yellow.200' } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "_hover": {
          "bg": "yellow.200",
        },
      }
    `)
  })

  test('nested condition prop', () => {
    const styles = css.raw({ _hover: { _dark: { bg: 'pink' } } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "_hover": {
          "_dark": {
            "bg": "pink",
          },
        },
      }
    `)
  })

  test('arbitrary value', () => {
    const styles = css.raw({ color: '#fff' })

    expect(styles).toMatchInlineSnapshot(`
      {
        "color": "#fff",
      }
    `)
  })

  test('arbitrary selector', () => {
    const styles = css.raw({ ['&:data-panda']: { display: 'flex' } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "&:data-panda": {
          "display": "flex",
        },
      }
    `)
  })

  test('responsive condition', () => {
    const styles = css.raw({ sm: { bg: 'purple' } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "sm": {
          "bg": "purple",
        },
      }
    `)
  })

  test('responsive array syntax prop', () => {
    const styles = css.raw({ bg: ['cyan.100', 'cyan.200', null, undefined, 'cyan.300'] })

    expect(styles).toMatchInlineSnapshot(`
      {
        "bg": [
          "cyan.100",
          "cyan.200",
          null,
          undefined,
          "cyan.300",
        ],
      }
    `)
  })

  test('using inline token helper - in value', () => {
    const styles = css.raw({ border: '1px solid token(colors.blue.400)' })

    expect(styles).toMatchInlineSnapshot(`
      {
        "border": "1px solid token(colors.blue.400)",
      }
    `)
  })

  test('using inline token helper - in condition', () => {
    const styles = css.raw({ '@media screen and (min-width: token(sizes.4xl))': { bg: 'blue.500' } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "@media screen and (min-width: token(sizes.4xl))": {
          "bg": "blue.500",
        },
      }
    `)
  })

  test('nested condition prop with array syntax', () => {
    const styles = css.raw({ _hover: { _dark: { bg: ['pink.100', 'pink.200'] } } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "_hover": {
          "_dark": {
            "bg": [
              "pink.100",
              "pink.200",
            ],
          },
        },
      }
    `)
  })

  test('keeps both shorthand and longhand when the longhand comes last', () => {
    const styles = css.raw({ bgColor: 'red.100', backgroundColor: 'red.200' })

    expect(styles).toMatchInlineSnapshot(`
      {
        "backgroundColor": "red.200",
        "bgColor": "red.100",
      }
    `)
  })

  test('keeps both shorthand and longhand when the shorthand comes last', () => {
    const styles = css.raw({ backgroundColor: 'red.300', bgColor: 'red.400' })

    expect(styles).toMatchInlineSnapshot(`
      {
        "backgroundColor": "red.300",
        "bgColor": "red.400",
      }
    `)
  })

  test('merging styles', () => {
    const styles = css.raw({ fontSize: 'sm', bgColor: 'red.500' }, { backgroundColor: 'red.600' })

    expect(styles).toMatchInlineSnapshot(`
      {
        "backgroundColor": "red.600",
        "fontSize": "sm",
      }
    `)
  })

  test('merging styles with nested conditions', () => {
    const styles = css.raw({ fontSize: 'sm', _hover: { color: 'green.100' } }, { _hover: { color: 'green.200' } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "_hover": {
          "color": "green.200",
        },
        "fontSize": "sm",
      }
    `)
  })

  test('merging styles with object condition prop', () => {
    const styles = css.raw({ fontSize: 'md' }, { fontSize: { base: 'lg', sm: 'xs' } })

    expect(styles).toMatchInlineSnapshot(`
      {
        "fontSize": {
          "base": "lg",
          "sm": "xs",
        },
      }
    `)
  })

  test('merging styles with array item', () => {
    const styles = css.raw({ fontSize: 'sm', bgColor: 'red.500' }, [
      { backgroundColor: 'red.600' },
      { fontSize: '12px' },
    ])

    expect(styles).toMatchInlineSnapshot(`
      {
        "backgroundColor": "red.600",
        "fontSize": "12px",
      }
    `)
  })
})

describe('composed style arguments', () => {
  // A wrapper chain forwards its styles in arrays rebuilt on every render, so the
  // same composition arrives as a new tree each time. It has to resolve to one
  // stable class string.
  const base = { display: 'flex', color: 'red' }
  const middle = { paddingLeft: '2px' }
  const leaf = { paddingLeft: '4px' }

  test('merges styles nested in arrays, later entries winning', () => {
    expect(css(base, [middle, [leaf, undefined]])).toMatchInlineSnapshot('"d_flex c_red pl_4px"')
  })

  test('returns the same class string when the arrays are rebuilt', () => {
    const first = css(base, [middle, [leaf, undefined]])
    for (let i = 0; i < 5; i++) {
      expect(css(base, [middle, [leaf, undefined]])).toBe(first)
    }
  })

  test('distinguishes compositions that differ only deep in the tree', () => {
    const a = css(base, [middle, [leaf, undefined]])
    const b = css(base, [middle, [{ paddingLeft: '8px' }, undefined]])
    expect(a).not.toBe(b)
    expect(b).toContain('pl_8px')
  })

  test('reflects a changed value in a rebuilt object', () => {
    expect(css(base, [{ color: 'blue' }])).toContain('c_blue')
    expect(css(base, [{ color: 'green' }])).toContain('c_green')
  })
})

describe('firstThatWorks', () => {
  test('builds the ordered value form, most-preferred first', () => {
    expect(firstThatWorks('min(60rem, 100%)', '75%')).toMatchInlineSnapshot(`"firstThatWorks(min(60rem, 100%), 75%)"`)
  })

  test('class name matches the equivalent written string', () => {
    expect(css({ width: firstThatWorks('min(60rem, 100%)', '75%') })).toBe(
      css({ width: 'firstThatWorks(min(60rem, 100%), 75%)' }),
    )
  })

  test('accepts three or more members', () => {
    expect(firstThatWorks('oklch(60% 0.2 30)', 'color(display-p3 1 0 0)', 'red')).toMatchInlineSnapshot(
      `"firstThatWorks(oklch(60% 0.2 30), color(display-p3 1 0 0), red)"`,
    )
  })

  test('members may mix numbers and strings', () => {
    expect(css({ padding: firstThatWorks('1rem', 4) })).toMatchInlineSnapshot(`"p_firstThatWorks(1rem,_4)"`)
  })

  test('swapping members changes the class', () => {
    expect(css({ color: firstThatWorks('red', 'blue') })).not.toBe(css({ color: firstThatWorks('blue', 'red') }))
  })
})
