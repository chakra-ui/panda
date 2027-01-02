import type {
  CompileOutput,
  CompilerOptions,
  ConfigSnapshot,
  DesignSystemBinding,
  SourceFileInput,
  ProjectCallbacks,
  ProjectHooks,
  SerializedConfig,
} from '@pandacss/compiler-shared'
import {
  assertProjectHooks,
  assertProjectCallbacks,
  BuildInfo,
  DesignSystem,
  inspectFile,
  inspectFiles,
  mergeCallbacks,
  mergeHooks,
  prepareCompilerConfig,
} from '@pandacss/compiler-shared'
import { registerCallbacks } from './callbacks'
import { fallback } from './fallback'
import { loadNativeBinding } from './load-binary'
import type { CompileInput, NativeCompilerOptions, NativeCompiler, RawCompiler, TraceOptions } from './types'

export type * from '@pandacss/compiler-shared'
export type * from './types'

export { analyzeSources, createUsageReport } from '@pandacss/compiler-shared'
export { NodeDriver, createNodeDriver } from './driver'
export { resolveWatchPath } from './watch-path'
export type { NodeDriverOptions, WriteDesignSystemLibOptions, WriteDesignSystemLibResult } from './driver'

const binding = loadNativeBinding() ?? fallback

// Nothing else stops env-started tracing; finish the trace on exit.
if (process.env.PANDA_TRACE?.trim()) {
  process.once('exit', () => {
    binding.flushTracing?.()
    binding.shutdownTracing?.()
  })
}
const nativeCompilerFromConfig =
  'fromConfig' in binding.Compiler && typeof binding.Compiler.fromConfig === 'function'
    ? binding.Compiler.fromConfig.bind(binding.Compiler)
    : undefined

/**
 * One-shot stateless compile: build a compiler from `config`, parse every
 * input file, and emit the stylesheet. Callback-bearing configs
 * (`utilities.*.transform`, `patterns.*.transform`) are *not* supported here -
 * use [`createCompiler`] + `options.callbacks` for those.
 */
export function compile(input?: CompileInput): CompileOutput {
  return binding.compile(input)
}

export function startTracing(options?: TraceOptions): boolean {
  return binding.startTracing?.(options) ?? false
}

export function flushTracing(): void {
  binding.flushTracing?.()
}

/** Renders `timings.json` from spans collected so far. Call before `shutdownTracing`. */
export function takeTimingsJson(): string | undefined {
  return binding.takeTimingsJson?.() ?? undefined
}

export function shutdownTracing(): boolean {
  return binding.shutdownTracing?.() ?? false
}

export function createCompiler(config: SerializedConfig, options?: CompilerOptions): NativeCompiler {
  return build(config, options?.callbacks ?? {}, options)
}

/**
 * Like {@link createCompiler}, but takes a snapshot; its callbacks merge under
 * any in `options.callbacks`.
 */
export function createCompilerFromSnapshot(snapshot: ConfigSnapshot, options?: CompilerOptions): NativeCompiler {
  const callbacks = mergeCallbacks(snapshot.callbacks, options?.callbacks)
  const hooks = mergeHooks(snapshot.hooks, options?.hooks)
  return build(snapshot.config, callbacks, { ...options, hooks })
}

export function getBindingInfo() {
  return {
    native: binding !== fallback,
  }
}

/** The fallback implements no `register*` methods, so callback configs would
 *  otherwise fail as if the native build lacked support for them. */
function assertNativeBinding(callbacks: ProjectCallbacks, hooks: ProjectHooks | undefined) {
  if (binding !== fallback) return

  const needed: string[] = (['pattern.transform', 'utility.transform'] as const).filter(
    (key) => Object.keys(callbacks[key] ?? {}).length > 0,
  )
  if (hooks?.['parser:before']?.length) needed.push('parser:before')
  if (needed.length === 0) return

  throw new Error(
    `Could not load the native @pandacss/compiler binding for ${process.platform}-${process.arch}, which ${needed.join(', ')} callbacks require. ` +
      `Reinstall your dependencies to fetch the platform package, or open an issue if your platform is unsupported.`,
  )
}

function build(config: SerializedConfig, callbacks: ProjectCallbacks, options?: CompilerOptions): NativeCompiler {
  assertProjectCallbacks(config, callbacks)
  assertProjectHooks(options?.hooks, callbacks)

  if (!nativeCompilerFromConfig) {
    throw new Error('createCompiler is not available in this binding')
  }

  assertNativeBinding(callbacks, options?.hooks)

  const prepared = prepareCompilerConfig(config)
  const compiler = nativeCompilerFromConfig(
    JSON.stringify(prepared),
    toNativeOptions(options),
    createUtilityValuesCallbacks(callbacks),
  )
  registerCallbacks(compiler, prepared, callbacks, options?.hooks, compiler.tokenDictionary?.())
  attachFileSystem(compiler)
  attachPathSystem(compiler)
  attachBuildInfo(compiler)
  attachDesignSystem(compiler)
  attachInspection(compiler)

  return compiler
}

function attachFileSystem(compiler: RawCompiler): void {
  Object.defineProperty(compiler, 'fs', {
    value: {
      readFile: (path: string) => compiler.readFile(path),
      exists: (path: string) => compiler.exists(path),
    },
    enumerable: false,
    configurable: true,
  })
}

function attachPathSystem(compiler: RawCompiler): void {
  Object.defineProperty(compiler, 'path', {
    value: {
      realpath: (path: string) => compiler.realpath(path),
      resolve: (path: string, cwd?: string) => compiler.resolvePath(path, cwd),
      join: (parts: string[]) => compiler.joinPath(parts),
      dirname: (path: string) => compiler.dirname(path),
    },
    enumerable: false,
    configurable: true,
  })
}

/**
 * Wire the ergonomic `compiler.buildInfo` namespace over the native primitives.
 * Non-enumerable so it doesn't surface in snapshots of the native instance, and
 * lazy - the API is built on first access, then cached in place.
 */
function attachBuildInfo(compiler: ReturnType<NonNullable<typeof nativeCompilerFromConfig>>): void {
  Object.defineProperty(compiler, 'buildInfo', {
    enumerable: false,
    configurable: true,
    get() {
      const api = new BuildInfo(compiler)
      Object.defineProperty(compiler, 'buildInfo', {
        value: api,
        enumerable: false,
        configurable: true,
      })
      return api
    },
  })
}

/**
 * Wire `compiler.designSystem` over the native primitives; non-enumerable and
 * lazy, mirroring `buildInfo`. `designSystem.load` reuses the `buildInfo`
 * namespace (accessing it here triggers its own lazy build).
 */
function attachDesignSystem(compiler: ReturnType<NonNullable<typeof nativeCompilerFromConfig>>): void {
  Object.defineProperty(compiler, 'designSystem', {
    enumerable: false,
    configurable: true,
    get() {
      const api = new DesignSystem(toDesignSystemBinding(compiler), compiler.buildInfo)
      Object.defineProperty(compiler, 'designSystem', {
        value: api,
        enumerable: false,
        configurable: true,
      })
      return api
    },
  })
}

function attachInspection(compiler: ReturnType<NonNullable<typeof nativeCompilerFromConfig>>): void {
  Object.defineProperty(compiler, 'inspectFile', {
    enumerable: false,
    configurable: true,
    value: (input: SourceFileInput) => inspectFile(compiler, input),
  })
  Object.defineProperty(compiler, 'inspectFiles', {
    enumerable: false,
    configurable: true,
    value: (files: SourceFileInput[]) => inspectFiles(compiler, files),
  })
}

function toDesignSystemBinding(
  compiler: ReturnType<NonNullable<typeof nativeCompilerFromConfig>>,
): DesignSystemBinding {
  return {
    createManifest: (input) => compiler.createDesignSystemManifest(input),
    manifestSchemaVersion: () => compiler.designSystemManifestSchemaVersion(),
  }
}

function toNativeOptions(options: CompilerOptions | undefined): NativeCompilerOptions | undefined {
  if (!options) return undefined
  return { crossFile: options.crossFile, generatedDirs: options.generatedDirs }
}

function createUtilityValuesCallbacks(callbacks: ProjectCallbacks): ProjectCallbacks['utility.values'] | undefined {
  const utilityValues = callbacks['utility.values']
  if (!utilityValues || Object.keys(utilityValues).length === 0) return undefined
  // Native injects a Rust-backed `theme(category)` — pass author callbacks through as-is.
  return utilityValues
}
