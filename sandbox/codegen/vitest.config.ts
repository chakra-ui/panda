import { defineConfig } from 'vite'
import solid from 'vite-plugin-solid'
import Vue from '@vitejs/plugin-vue'
import preact from '@preact/preset-vite'
import vueJsx from '@vitejs/plugin-vue-jsx'
import { UserConfig } from 'vite'
import { UserConfig as TestUserConfig } from 'vitest'

import { createRequire } from 'module'
import { fileURLToPath } from 'url'

const typecheck = Boolean(process.env.TYPECHECK)

const generateCjsAlias = (cjsPackages: Array<string>) => {
  const require = createRequire(import.meta.url)

  return cjsPackages.map((p) => ({
    find: p,
    replacement: require.resolve(p),
  }))
}

const options: TestUserConfig = {
  react: {
    test: {
      include: ['**/__tests__/*.{test,spec}.{j,t}s?(x)', '**/__tests__/**/frameworks/react.*.{test,spec}.{j,t}s?(x)'],
      environment: 'happy-dom',
      typecheck: {
        enabled: typecheck,
        include: ['**/__tests__/*.{test,spec}.{j,t}s?(x)', '**/__tests__/**/frameworks/react.*.{test,spec}.{j,t}s?(x)'],
      },
    },
  },
  'strict-tokens': {
    test: {
      include: ['**/__tests__/scenarios/strict-tokens.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/scenarios/strict-tokens.{test,spec}.{j,t}s?(x)'] },
    },
  },
  'strict-property-values': {
    test: {
      include: ['**/__tests__/scenarios/strict-property-values.{test,spec}.{j,t}s?(x)'],
      typecheck: {
        enabled: typecheck,
        include: ['**/__tests__/scenarios/strict-property-values.{test,spec}.{j,t}s?(x)'],
      },
    },
  },
  strict: {
    test: {
      include: ['**/__tests__/scenarios/strict.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/scenarios/strict.{test,spec}.{j,t}s?(x)'] },
    },
  },
  'jsx-minimal': {
    test: {
      environment: 'happy-dom',
      include: ['**/__tests__/scenarios/jsx-minimal.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/scenarios/jsx-minimal.{test,spec}.{j,t}s?(x)'] },
    },
  },
  'jsx-none': {
    test: {
      environment: 'happy-dom',
      include: ['**/__tests__/scenarios/jsx-none.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/scenarios/jsx-none.{test,spec}.{j,t}s?(x)'] },
    },
  },
  'format-names': {
    test: {
      environment: 'happy-dom',
      include: ['**/__tests__/scenarios/format-names.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/scenarios/format-names.{test,spec}.{j,t}s?(x)'] },
    },
  },
  hash: {
    test: {
      include: ['**/__tests__/scenarios/hash.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/scenarios/hash.{test,spec}.{j,t}s?(x)'] },
    },
  },
  //
  preact: {
    plugins: [preact()],
    resolve: {
      // https://github.com/vitest-dev/vitest/issues/1652#issuecomment-1195323396
      alias: [...generateCjsAlias(['preact/hooks', '@testing-library/preact'])],
    },
    test: {
      include: ['**/__tests__/**/frameworks/preact.*.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/**/frameworks/preact.*.{test,spec}.{j,t}s?(x)'] },
      environment: 'jsdom',
    },
  },
  vue: {
    plugins: [Vue(), vueJsx()],
    test: {
      include: ['**/__tests__/**/frameworks/vue.*.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/**/frameworks/vue.*.{test,spec}.{j,t}s?(x)'] },
      environment: 'happy-dom',
    },
  },
  solid: {
    plugins: [solid()],
    resolve: {
      conditions: ['development', 'browser'],
    },
    test: {
      include: ['**/__tests__/**/frameworks/solid.*.{test,spec}.{j,t}s?(x)'],
      typecheck: { enabled: typecheck, include: ['**/__tests__/**/frameworks/solid.*.{test,spec}.{j,t}s?(x)'] },
      environment: 'jsdom',
      setupFiles: ['node_modules/@testing-library/jest-dom/vitest'],
      isolate: false,
      globals: true,
    },
  },
  // Solid 2 is installed as `solid-js-v2` next to Solid 1.9, so `solid-js` is aliased here
  // and `@solidjs/web` is inlined to pick the alias up.
  'solid-v2': {
    resolve: {
      alias: [
        {
          find: /^solid-js(\/.*)?$/,
          replacement: 'solid-js-v2$1',
          customResolver(source) {
            return this.resolve(source, fileURLToPath(import.meta.url), { skipSelf: true })
          },
        },
      ],
      conditions: ['development', 'browser'],
    },
    test: {
      include: ['**/__tests__/frameworks/solid-v2/*.{test,spec}.ts'],
      environment: 'jsdom',
      server: { deps: { inline: ['@solidjs/web'] } },
    },
  },
} as Record<string, UserConfig>

const mode = process.env.MODE ?? 'react'
console.log({ mode })
const config = options[mode]

export default defineConfig({
  ...config,
  test: { ...config.test, typecheck: { ...config.test?.typecheck, checker: 'tsgo' } },
})
