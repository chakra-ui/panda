import { createPandaRuleTester, withCss } from './panda-rule-tester'

const ruleTester = await createPandaRuleTester(`export default {
  outdir: 'styled-system',
  jsxFramework: 'react',
  importMap: { css: ['@panda/css'], jsx: ['@panda/jsx'], patterns: ['@panda/patterns'] },
  conditions: { hover: '&:hover', focus: '&:focus', dark: '.dark &' },
  theme: { breakpoints: { md: '768px' } },
  utilities: {
    display: { className: 'd', group: 'Display' },
    position: { className: 'pos', group: 'Position' },
    top: { className: 'top', group: 'Position' },
    margin: { className: 'm', shorthand: 'm', group: 'Margin' },
    padding: { className: 'p', shorthand: 'p', group: 'Padding' },
    gap: { className: 'gap', group: 'Flex Layout' },
    alignItems: { className: 'ai', group: 'Flex Layout' },
    color: { className: 'c', group: 'Color' },
    background: { className: 'bg', shorthand: 'bg', group: 'Background' },
  },
  patterns: {
    stack: { properties: { gap: { type: 'property', value: 'gap' }, align: { type: 'property', value: 'alignItems' } }, transform: (props) => ({ display: 'flex', ...props }) },
  },
}`)

const jsx = (code: string) => ["import { Box, Stack } from '@panda/jsx'", code].join('\n')

ruleTester.run('sort-properties', {
  valid: [
    {
      filename: 'app.tsx',
      code: withCss(['css({', "  color: 'red',", '', '  // layout', "  display: 'flex',", '})'].join('\n')),
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ display: 'flex', color: { base: 'red', md: 'blue', _hover: 'green' } })"),
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: pickColor(), display: pickDisplay(), margin: '4' })"),
    },
    { filename: 'app.tsx', code: withCss("css({ display: 'flex', margin: '4', color: 'red' })") },
    {
      filename: 'app.tsx',
      code: withCss("css({ position: 'relative', top: '0', color: 'red', _hover: { color: 'blue' } })"),
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ all: 'unset', display: 'block' })"),
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: 'red', ...styles, display: 'flex' })"),
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ _hover: { color: 'red' }, _focus: { color: 'blue' } })"),
    },
    {
      filename: 'app.tsx',
      code: jsx('const A = () => <Box display="flex" onClick={handle} color="red" />'),
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: 'red', display: 'flex' })"),
      options: [{ groupOrder: ['Color', 'Display'] }],
    },
  ],
  invalid: [
    {
      filename: 'app.tsx',
      code: withCss(
        "css({ color: 'red', _hover: { color: 'blue', _dark: { color: 'white', display: 'grid' }, display: 'block' }, display: 'flex' })",
      ),
      output: withCss(
        "css({ display: 'flex', color: 'red', _hover: { display: 'block', color: 'blue', _dark: { display: 'grid', color: 'white' } } })",
      ),
      errors: [
        { message: 'Expected "display" before "color".' },
        { message: 'Expected "display" before "color".' },
        { message: 'Expected "display" before "color".' },
      ],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ margin: { base: '2', md: '4' }, display: { base: 'block', md: 'flex' } })"),
      output: withCss("css({ display: { base: 'block', md: 'flex' }, margin: { base: '2', md: '4' } })"),
      errors: [{ message: 'Expected "display" before "margin".' }],
    },
    {
      filename: 'app.tsx',
      code: [
        "import { sva } from '@panda/css'",
        "sva({ slots: ['root', 'label'], base: { root: { color: 'red', display: 'flex' }, label: { margin: '2', display: 'block' } } })",
      ].join('\n'),
      output: [
        "import { sva } from '@panda/css'",
        "sva({ slots: ['root', 'label'], base: { root: { display: 'flex', color: 'red' }, label: { display: 'block', margin: '2' } } })",
      ].join('\n'),
      errors: [{ message: 'Expected "display" before "color".' }, { message: 'Expected "display" before "margin".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: 'red', _hover: { color: 'blue', display: 'block' }, display: 'flex' })"),
      output: withCss("css({ display: 'flex', color: 'red', _hover: { display: 'block', color: 'blue' } })"),
      errors: [{ message: 'Expected "display" before "color".' }, { message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss(
        [
          'css({',
          "  color: 'red', // brand",
          "  _hover: { color: 'blue', display: 'block' },",
          "  display: 'flex',",
          '})',
        ].join('\n'),
      ),
      output: withCss(
        [
          'css({',
          "  color: 'red', // brand",
          "  _hover: { display: 'block', color: 'blue' },",
          "  display: 'flex',",
          '})',
        ].join('\n'),
      ),
      errors: [{ message: 'Expected "display" before "color".' }, { message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: [
        "import { cva } from '@panda/css'",
        "cva({ variants: { size: { sm: { color: 'red', padding: '2' } } }, base: { color: 'red', display: 'flex' } })",
      ].join('\n'),
      output: [
        "import { cva } from '@panda/css'",
        "cva({ variants: { size: { sm: { padding: '2', color: 'red' } } }, base: { display: 'flex', color: 'red' } })",
      ].join('\n'),
      errors: [{ message: 'Expected "padding" before "color".' }, { message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("const label = '🐼 ünïcode'\ncss({ color: 'red', display: 'flex' })"),
      output: withCss("const label = '🐼 ünïcode'\ncss({ display: 'flex', color: 'red' })"),
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss(['css({', "  color: 'red',", '', "  display: 'flex',", "  margin: '4'", '})'].join('\n')),
      output: withCss(['css({', "  display: 'flex',", '', "  margin: '4',", "  color: 'red'", '})'].join('\n')),
      options: [{ allowLineSeparatedGroups: false }],
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss(
        ['css({', "  color: 'red',", "  display: 'flex',", '', "  bg: 'red',", "  p: '4'", '})'].join('\n'),
      ),
      output: withCss(
        ['css({', "  display: 'flex',", "  color: 'red',", '', "  p: '4',", "  bg: 'red'", '})'].join('\n'),
      ),
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: 'red', display: 'flex' }, { bg: 'red', p: '4' })"),
      output: withCss("css({ display: 'flex', color: 'red' }, { p: '4', bg: 'red' })"),
      errors: [{ message: 'Expected "display" before "color".' }, { message: 'Expected "p" before "bg".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: 'red', margin: '4', display: 'flex' })"),
      output: withCss("css({ display: 'flex', margin: '4', color: 'red' })"),
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ bg: 'red', p: '4' })"),
      output: withCss("css({ p: '4', bg: 'red' })"),
      errors: [{ message: 'Expected "p" before "bg".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ display: 'block', all: 'unset' })"),
      output: withCss("css({ all: 'unset', display: 'block' })"),
      errors: [{ message: 'Expected "all" before "display".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ _hover: { color: 'red' }, color: 'blue', _focus: { color: 'green' }, display: 'flex' })"),
      output: withCss("css({ display: 'flex', color: 'blue', _hover: { color: 'red' }, _focus: { color: 'green' } })"),
      errors: [{ message: 'Expected "display" before "_hover".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: 'red', display: 'flex', ...styles, color: 'blue', margin: '4' })"),
      output: withCss("css({ display: 'flex', color: 'red', ...styles, margin: '4', color: 'blue' })"),
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ _hover: { color: 'red', display: 'flex' } })"),
      output: withCss("css({ _hover: { display: 'flex', color: 'red' } })"),
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss(['css({', "  color: 'red',", '  // keep it in flow', "  display: 'flex',", '})'].join('\n')),
      output: withCss(['css({', '  // keep it in flow', "  display: 'flex',", "  color: 'red',", '})'].join('\n')),
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss(['css({', "  color: 'red', // brand", "  display: 'flex',", '})'].join('\n')),
      output: null,
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: jsx('const A = () => <Box color="red" onClick={handle} display="flex" />'),
      output: jsx('const A = () => <Box display="flex" onClick={handle} color="red" />'),
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: jsx('const A = () => <Box css={{ color: "red", display: "flex" }} />'),
      output: jsx('const A = () => <Box css={{ display: "flex", color: "red" }} />'),
      errors: [{ message: 'Expected "display" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: jsx('const A = () => <Stack color="red" gap="4" />'),
      output: jsx('const A = () => <Stack gap="4" color="red" />'),
      errors: [{ message: 'Expected "gap" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: jsx('const A = () => <Stack color="red" align="center" />'),
      output: jsx('const A = () => <Stack align="center" color="red" />'),
      errors: [{ message: 'Expected "align" before "color".' }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ display: 'flex', color: 'red' })"),
      output: withCss("css({ color: 'red', display: 'flex' })"),
      options: [{ groupOrder: ['Color', 'Display'] }],
      errors: [{ message: 'Expected "color" before "display".' }],
    },
  ],
})
