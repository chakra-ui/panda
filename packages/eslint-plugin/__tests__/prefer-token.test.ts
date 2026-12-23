import { createPandaRuleTester, withCss } from './panda-rule-tester'

const ruleTester = await createPandaRuleTester(`export default {
  outdir: 'styled-system',
  jsxFramework: 'react',
  importMap: { css: ['@panda/css'], jsx: ['@panda/jsx'], tokens: ['@panda/tokens'] },
  theme: {
    tokens: {
      colors: { red: { 500: { value: '#f00' } } },
      spacing: { 2: { value: '0.5rem' }, 4: { value: '1rem' } },
      borders: { 1: { value: '1px solid' } },
    },
    semanticTokens: {
      colors: { fg: { error: { value: '{colors.red.500}' } } },
    },
  },
  utilities: {
    color: { className: 'c', values: 'colors' },
    padding: { className: 'p', values: 'spacing', shorthand: 'p' },
    margin: { className: 'm', values: 'spacing', shorthand: 'm' },
    border: { className: 'bd', values: 'borders' },
    flex: { className: 'flex', values: { 1: '1 1 0%', auto: '1 1 auto' } },
  },
}`)

ruleTester.run('prefer-token', {
  valid: [
    {
      filename: 'app.tsx',
      code: withCss("css({ color: cond ? '#abc' : 'fg.error' })"),
      options: [{ allow: ['#abc'] }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: cond ? '#abc' : 'fg.error' })"),
      options: [{ categories: ['spacing'] }],
    },
    {
      filename: 'app.tsx',
      code: "import { styled } from '@panda/jsx'\nconst x = <styled.div color={cond ? 'red.500' : 'fg.error'} />",
    },

    { filename: 'app.tsx', code: withCss("css({ color: cond ? 'red.500' : 'fg.error' })") },
    { filename: 'app.tsx', code: withCss("css({ padding: cond ? '2' : '4' })") },
    { filename: 'app.tsx', code: withCss("css({ border: cond ? '1' : 'none' })") },
    { filename: 'app.tsx', code: withCss("css({ color: { base: cond ? 'red.500' : 'fg.error' } })") },
    { filename: 'app.tsx', code: withCss("css({ color: [cond ? 'red.500' : 'fg.error'] })") },
    { filename: 'app.tsx', code: withCss("css({ color: cond ? 'red.500' : dynamic })") },
    { filename: 'app.tsx', code: withCss("css({ flex: '1' })"), options: [{ categories: ['borders'] }] },

    { filename: 'app.tsx', code: withCss("css({ color: 'red.500', padding: '4' })") },
    {
      filename: 'app.tsx',
      code: withCss("import { token } from '@panda/tokens'", "css({ color: token('colors.red.500') })"),
    },
    { filename: 'app.tsx', code: withCss("css({ margin: 'auto' })") },
    { filename: 'app.tsx', code: withCss("css({ color: 'red.500/40' })") },
    { filename: 'app.tsx', code: withCss("css({ margin: '-2' })"), options: [{ categories: ['spacing'] }] },
    { filename: 'app.tsx', code: withCss("css({ color: '#fff' })"), options: [{ allow: ['#fff'] }] },
    // `categories` narrows scope: a hardcoded color is ignored when only spacing is enforced.
    { filename: 'app.tsx', code: withCss("css({ color: '#fff' })"), options: [{ categories: ['spacing'] }] },
  ],
  invalid: [
    {
      filename: 'app.tsx',
      code: withCss("import { token } from '@panda/tokens'", "css({ color: [token('colors.red.500'), '#abc'] })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "#abc".', suggestions: [] }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ margin: '[calc(2px * -1)]' })"),
      options: [{ categories: ['spacing'] }],
      errors: [{ message: 'Use a spacing token instead of the hardcoded value "[calc(2px * -1)]".', suggestions: [] }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: 'conditional' })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "conditional".', suggestions: [] }],
    },

    {
      filename: 'app.tsx',
      code: withCss("css({ color: cond ? 'fg.error' : 'fg.missing' })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "fg.missing".', suggestions: [] }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: cond ? '#f00' : 'fg.error' })"),
      errors: [{ message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.', suggestions: [] }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: { base: cond ? 'fg.error' : '#abc' } })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "#abc".', suggestions: [] }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: [cond ? 'fg.error' : '#abc'] })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "#abc".', suggestions: [] }],
    },

    {
      filename: 'app.tsx',
      code: withCss("css({ color: cond ? 'fg.error' : '#abc' })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "#abc".', suggestions: [] }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: cond ? '#abc' : 'red.500' })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "#abc".', suggestions: [] }],
    },
    {
      filename: 'app.tsx',
      code: withCss("css({ color: cond ? 'red.500' : (other ? 'fg.error' : '#abc') })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "#abc".', suggestions: [] }],
    },

    // Lists matching tokens (semantic first) and offers each as a quick-fix.
    {
      filename: 'app.tsx',
      code: withCss("css({ color: '#f00' })"),
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            { desc: 'Use the token "fg.error"', output: withCss("css({ color: 'fg.error' })") },
            { desc: 'Use the token "red.500"', output: withCss("css({ color: 'red.500' })") },
          ],
        },
      ],
    },
    // The quick-fix keeps the quote style of the literal it replaces.
    {
      filename: 'app.tsx',
      code: withCss('css({ color: "#f00" })'),
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            { desc: 'Use the token "fg.error"', output: withCss('css({ color: "fg.error" })') },
            { desc: 'Use the token "red.500"', output: withCss('css({ color: "red.500" })') },
          ],
        },
      ],
    },
    {
      filename: 'app.tsx',
      code: `import { styled } from '@panda/jsx'\nconst x = <styled.div color={"#f00"} />`,
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            {
              desc: 'Use the token "fg.error"',
              output: `import { styled } from '@panda/jsx'\nconst x = <styled.div color="fg.error" />`,
            },
            {
              desc: 'Use the token "red.500"',
              output: `import { styled } from '@panda/jsx'\nconst x = <styled.div color="red.500" />`,
            },
          ],
        },
      ],
    },
    // Dimension normalization (16px → 1rem → spacing.4) + a single quick-fix.
    {
      filename: 'app.tsx',
      code: withCss("css({ padding: '16px' })"),
      errors: [
        {
          message: 'Hardcoded spacing value "16px". Matching tokens: 4.',
          suggestions: [{ desc: 'Use the token "4"', output: withCss("css({ padding: '4' })") }],
        },
      ],
    },
    // No matching token: generic message, no quick-fix.
    {
      filename: 'app.tsx',
      code: withCss("css({ color: '#abc' })"),
      errors: [{ message: 'Use a colors token instead of the hardcoded value "#abc".', suggestions: [] }],
    },
    // A value nested in a per-prop condition is still fixable (leaf span).
    {
      filename: 'app.tsx',
      code: withCss("css({ color: { base: '#f00' } })"),
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            { desc: 'Use the token "fg.error"', output: withCss("css({ color: { base: 'fg.error' } })") },
            { desc: 'Use the token "red.500"', output: withCss("css({ color: { base: 'red.500' } })") },
          ],
        },
      ],
    },
    // `categories` scopes which categories are checked.
    {
      filename: 'app.tsx',
      code: withCss("css({ color: '#f00', padding: '16px' })"),
      options: [{ categories: ['spacing'] }],
      errors: [
        {
          message: 'Hardcoded spacing value "16px". Matching tokens: 4.',
          suggestions: [{ desc: 'Use the token "4"', output: withCss("css({ color: '#f00', padding: '4' })") }],
        },
      ],
    },
    // A value nested in a responsive array is fixable (per-element leaf span).
    {
      filename: 'app.tsx',
      code: withCss("css({ color: ['#f00', 'red.500'] })"),
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            { desc: 'Use the token "fg.error"', output: withCss("css({ color: ['fg.error', 'red.500'] })") },
            { desc: 'Use the token "red.500"', output: withCss("css({ color: ['red.500', 'red.500'] })") },
          ],
        },
      ],
    },
    // JSX `css` prop with an array of style objects (`css={[{...}, {...}]}`).
    {
      filename: 'app.tsx',
      code: [
        "import { styled } from '@panda/jsx'",
        "const A = () => <styled.div css={[{ color: '#f00' }, { padding: '4' }]} />",
      ].join('\n'),
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            {
              desc: 'Use the token "fg.error"',
              output: [
                "import { styled } from '@panda/jsx'",
                "const A = () => <styled.div css={[{ color: 'fg.error' }, { padding: '4' }]} />",
              ].join('\n'),
            },
            {
              desc: 'Use the token "red.500"',
              output: [
                "import { styled } from '@panda/jsx'",
                "const A = () => <styled.div css={[{ color: 'red.500' }, { padding: '4' }]} />",
              ].join('\n'),
            },
          ],
        },
      ],
    },
    // `css(a, b)` multi-argument merge — every object argument is inspected.
    {
      filename: 'app.tsx',
      code: withCss("css({ padding: '4' }, { color: '#f00' })"),
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            { desc: 'Use the token "fg.error"', output: withCss("css({ padding: '4' }, { color: 'fg.error' })") },
            { desc: 'Use the token "red.500"', output: withCss("css({ padding: '4' }, { color: 'red.500' })") },
          ],
        },
      ],
    },
    // `cva` recipe styles (base / variants / compoundVariants) are covered.
    {
      filename: 'app.tsx',
      code: ["import { cva } from '@panda/css'", "cva({ base: { color: '#f00' } })"].join('\n'),
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            {
              desc: 'Use the token "fg.error"',
              output: ["import { cva } from '@panda/css'", "cva({ base: { color: 'fg.error' } })"].join('\n'),
            },
            {
              desc: 'Use the token "red.500"',
              output: ["import { cva } from '@panda/css'", "cva({ base: { color: 'red.500' } })"].join('\n'),
            },
          ],
        },
      ],
    },
    // `styled('div', { ... })` factory recipe config is covered.
    {
      filename: 'app.tsx',
      code: ["import { styled } from '@panda/jsx'", "styled('div', { base: { color: '#f00' } })"].join('\n'),
      errors: [
        {
          message: 'Hardcoded colors value "#f00". Matching tokens: fg.error, red.500.',
          suggestions: [
            {
              desc: 'Use the token "fg.error"',
              output: ["import { styled } from '@panda/jsx'", "styled('div', { base: { color: 'fg.error' } })"].join(
                '\n',
              ),
            },
            {
              desc: 'Use the token "red.500"',
              output: ["import { styled } from '@panda/jsx'", "styled('div', { base: { color: 'red.500' } })"].join(
                '\n',
              ),
            },
          ],
        },
      ],
    },
  ],
})
