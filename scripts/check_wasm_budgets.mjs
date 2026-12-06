#!/usr/bin/env bun
/**
 * Enforces Brotli-11 compressed size budgets for each Grace Ride WASM module
 * under frontend/src/wasm/pkg/.
 *
 * Exits non-zero if any expected .wasm binary is missing or exceeds its cap.
 */
import { brotliCompressSync, constants as zlibConstants } from 'node:zlib';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('.', import.meta.url)), '..');
const PKG_ROOT = join(ROOT, 'frontend', 'src', 'wasm', 'pkg');

/** Maximum allowed Brotli-11 compressed bytes (KiB -> bytes). */
const BUDGETS_KIB = {
  qr: 105,
  admin: 195,
  member: 45,
};

let failed = false;
console.log('Checking WASM Brotli-11 size budgets:');

for (const [pkg, maxKiB] of Object.entries(BUDGETS_KIB)) {
  const pkgDir = join(PKG_ROOT, pkg);
  let wasmFile;
  try {
    wasmFile = readdirSync(pkgDir).find((name) => name.endsWith('.wasm'));
  } catch (err) {
    console.error(`  [FAIL] ${pkg}: cannot read ${pkgDir} (${err.message})`);
    failed = true;
    continue;
  }

  if (!wasmFile) {
    console.error(`  [FAIL] ${pkg}: no .wasm binary found in ${pkgDir}`);
    failed = true;
    continue;
  }

  const wasmPath = join(pkgDir, wasmFile);
  const raw = readFileSync(wasmPath);
  try {
    const jsEntry = join(pkgDir, wasmFile.replace(/_bg\.wasm$/, '.js'));
    const mod = await import(pathToFileURL(jsEntry).href);
    mod.initSync({ module: raw });
  } catch (err) {
    console.error(`  [FAIL] ${pkg} (${wasmFile}): WASM initSync smoke check failed (${err?.message ?? err})`);
    failed = true;
    continue;
  }
  const rawKiB = statSync(wasmPath).size / 1024;
  const compressed = brotliCompressSync(raw, {
    params: {
      [zlibConstants.BROTLI_PARAM_QUALITY]: 11,
      [zlibConstants.BROTLI_PARAM_SIZE_HINT]: raw.length,
    },
  });
  const brKiB = compressed.length / 1024;
  const ok = brKiB <= maxKiB;
  const tag = ok ? 'OK' : 'FAIL';
  console.log(
    `  [${tag}] ${pkg} (${wasmFile}): ${brKiB.toFixed(2)} KiB brotli-11 (cap ${maxKiB} KiB, raw ${rawKiB.toFixed(2)} KiB)`,
  );
  if (!ok) {
    failed = true;
  }
}

if (failed) {
  console.error('WASM budget check FAILED.');
  process.exit(1);
}

console.log('All WASM Brotli-11 budgets passed.');
