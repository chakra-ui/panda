#!/usr/bin/env node

import cac from 'cac'
import { spawn } from 'child_process'

const cli = cac('sct')
const scenarioList = [
  'preact',
  'react',
  'solid',
  'solid-v2',
  'vue',
  'strict-tokens',
  'strict-property-values',
  'strict',
  'jsx-minimal',
  'jsx-none',
  'format-names',
  'hash',
]

const isValidScenario = (scenario) => {
  if (!scenarioList.includes(scenario)) {
    console.log(`Unknown scenario: ${scenario}`)
    return false
  }
  return true
}

const runCommand = (command: string, envVars = {}) => {
  return new Promise((resolve, reject) => {
    const [cmd, ...args] = command.split(' ')
    const proc = spawn(cmd, args, {
      env: { ...process.env, ...envVars },
      stdio: 'inherit',
    })

    proc.on('close', (code) => {
      if (code !== 0) {
        console.error(`Command failed with exit code ${code}`)
        reject()
        return
      }
      resolve(0)
    })
  })
}

cli.command('').action(() => {
  return cli.outputHelp()
})

cli
  .command('test [scenario]', 'Run tests')
  .option('-u, --update', 'Update snapshots')
  .option('-w, --watch', 'Watch mode')
  .option('-t, --typecheck', 'Enable typecheck')
  .action(async (scenario, options) => {
    if (scenario && !isValidScenario(scenario)) return

    const commands = (scenario ? [scenario] : scenarioList).map((fw) => ({
      cmd: `pnpm vitest${options.update ? ' -u' : ''}${options.watch ? '' : ' run'}`,
      env: { MODE: fw, TYPECHECK: options.typecheck ? 1 : undefined },
    }))

    for (const command of commands) {
      try {
        await runCommand(command.cmd, command.env)
      } catch (error) {
        console.error('Some commands failed:')
        process.exit(1)
      }
    }

    console.log('All commands succeeded 🎉')
  })

cli.command('codegen [scenario]', 'Generate code').action(async (scenario) => {
  if (scenario && !isValidScenario(scenario)) return

  // the v2 CLI has no --clean; drop stale artifacts (e.g. old .d.ts files)
  // so they can't shadow freshly generated ones during typecheck
  const { rmSync } = await import('node:fs')
  for (const fw of scenario ? [scenario] : scenarioList) {
    rmSync(`styled-system-${fw}`, { recursive: true, force: true })
  }
  if (!scenario) rmSync('styled-system', { recursive: true, force: true })

  const commands = (scenario ? [scenario] : scenarioList).map(
    (fw) => `pnpm panda codegen --config panda.${fw}.config.ts`,
  )

  await Promise.all(commands.map(runCommand))
})

cli.help()
cli.parse(process.argv, { run: false })

try {
  await cli.runMatchedCommand()
} catch (error) {
  console.error(error.stack)
  process.exit(1)
}
