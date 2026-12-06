/**
 * Universal WebAssembly initializer supporting browser streaming instantiation
 * (`WebAssembly.instantiateStreaming`) and Node/Vitest synchronous/async loading via
 * `process.getBuiltinModule` without pulling Node built-ins into browser bundles.
 */

interface NodeFsLike {
  readFileSync(path: string): Uint8Array;
}

interface NodeUrlLike {
  fileURLToPath(url: URL | string): string;
}

type NodeProcessWithBuiltin = {
  versions?: { node?: string };
  getBuiltinModule?: (id: string) => unknown;
};

function getNodeProcess(): NodeProcessWithBuiltin | undefined {
  return (globalThis as { process?: NodeProcessWithBuiltin }).process;
}

function readNodeWasmBytes(pkgRelativeWasmPath: string): Uint8Array<ArrayBuffer> | null {
  const proc = getNodeProcess();
  if (!proc?.versions?.node || typeof proc.getBuiltinModule !== 'function') return null;
  const fsMod = proc.getBuiltinModule('node:fs') as NodeFsLike | undefined;
  const urlMod = proc.getBuiltinModule('node:url') as NodeUrlLike | undefined;
  if (!fsMod || !urlMod) return null;
  const filePath = urlMod.fileURLToPath(new URL(pkgRelativeWasmPath, import.meta.url));
  const raw = fsMod.readFileSync(filePath);
  const copy = new Uint8Array(raw.byteLength);
  copy.set(raw);
  return copy;
}

export function isNodeRuntime(): boolean {
  const proc = getNodeProcess();
  return Boolean(proc?.versions?.node && typeof proc.getBuiltinModule === 'function');
}

export function canUseBrowserWorker(): boolean {
  return typeof Worker !== 'undefined' && !isNodeRuntime();
}

export interface WasmLoaderHandle<TModule> {
  ensure(): Promise<TModule>;
  getSync(): TModule | null;
}

export function createWasmLoader<TModule>(
  getWasmUrl: () => string,
  pkgRelativeWasmPath: string,
  initAsync: (input: { module_or_path: string | URL | BufferSource }) => Promise<unknown>,
  initSync: (input: { module: BufferSource }) => unknown,
  exportsObj: TModule,
): WasmLoaderHandle<TModule> {
  let initialized = false;
  let pending: Promise<TModule> | null = null;

  const ensureSyncInNode = (): TModule | null => {
    if (initialized) return exportsObj;
    const bytes = readNodeWasmBytes(pkgRelativeWasmPath);
    if (!bytes) return null;
    initSync({ module: bytes });
    initialized = true;
    return exportsObj;
  };

  const ensure = (): Promise<TModule> => {
    if (initialized) return Promise.resolve(exportsObj);
    const nodeSync = ensureSyncInNode();
    if (nodeSync) return Promise.resolve(nodeSync);
    if (!pending) {
      pending = initAsync({ module_or_path: getWasmUrl() })
        .then(() => {
          initialized = true;
          return exportsObj;
        })
        .catch((err) => {
          pending = null;
          throw err;
        });
    }
    return pending;
  };

  const getSync = (): TModule | null => {
    if (initialized) return exportsObj;
    return ensureSyncInNode();
  };

  return { ensure, getSync };
}
