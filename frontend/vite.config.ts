import fs from 'node:fs';
import path from 'node:path';
import { brotliCompressSync, constants as zlibConstants, gzipSync } from 'node:zlib';
import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';
import type { Plugin } from 'vite';

// One id per build: the running app compares it with /version.json to offer "update now",
// and dist/sw.js stamps the same id into its shell CacheStorage key.
const BUILD_ID = (process.env.GITHUB_SHA ?? '').slice(0, 12) || Date.now().toString(36);
const SW_PLACEHOLDER = '__GR_SW_BUILD_ID__';
const SW_ASSETS_PLACEHOLDER = 'const BUILD_ASSETS = [];';

function versionManifest(): Plugin {
  return {
    name: 'grace-ride-version-json',
    apply: 'build',
    generateBundle() {
      this.emitFile({
        type: 'asset',
        fileName: 'version.json',
        source: JSON.stringify({ build: BUILD_ID }),
      });
    },
    writeBundle(options) {
      const outDir = options.dir ? path.resolve(options.dir) : path.resolve('dist');
      const swPath = path.join(outDir, 'sw.js');
      if (!fs.existsSync(swPath)) return;
      const src = fs.readFileSync(swPath, 'utf-8');
      if (!src.includes(SW_PLACEHOLDER)) {
        throw new Error(`Expected ${SW_PLACEHOLDER} placeholder in ${swPath}`);
      }
      const assetsDir = path.join(outDir, 'assets');
      const assetFiles = fs.existsSync(assetsDir)
        ? fs.readdirSync(assetsDir).filter((name) => !name.endsWith('.br') && !name.endsWith('.gz'))
        : [];
      const compressibleExts = new Set(['.js', '.css', '.svg', '.json', '.txt', '.wasm']);
      for (const name of assetFiles) {
        if (!compressibleExts.has(path.extname(name))) continue;
        const full = path.join(assetsDir, name);
        const raw = fs.readFileSync(full);
        if (raw.length < 1024) continue;
        const br = brotliCompressSync(raw, {
          params: { [zlibConstants.BROTLI_PARAM_QUALITY]: 11 },
        });
        if (br.length < raw.length) {
          fs.writeFileSync(`${full}.br`, br);
        }
        const gz = gzipSync(raw, { level: 9 });
        if (gz.length < raw.length) {
          fs.writeFileSync(`${full}.gz`, gz);
        }
      }
      const indexPath = path.join(outDir, 'index.html');
      const indexHtml = fs.existsSync(indexPath) ? fs.readFileSync(indexPath, 'utf-8') : '';
      const bootAssets = new Set<string>();
      for (const m of indexHtml.matchAll(/(?:src|href)="(\/assets\/[^"]+)"/g)) {
        bootAssets.add(m[1]);
      }
      for (const name of assetFiles) {
        if (name.endsWith('.woff2')) {
          bootAssets.add(`/assets/${name}`);
        }
      }
      const assets = [...bootAssets];
      if (!src.includes(SW_ASSETS_PLACEHOLDER)) {
        throw new Error(`Expected ${SW_ASSETS_PLACEHOLDER} in ${swPath}`);
      }
      fs.writeFileSync(
        swPath,
        src.replaceAll(SW_PLACEHOLDER, BUILD_ID)
          .replace(SW_ASSETS_PLACEHOLDER, `const BUILD_ASSETS = ${JSON.stringify(assets)};`),
        'utf-8',
      );
    },
  };
}

export default defineConfig({
  plugins: [react(), versionManifest()],
  define: { __APP_BUILD_ID__: JSON.stringify(BUILD_ID) },
  worker: {
    format: 'es',
  },
  server: {
    port: 5173,
    proxy: { '/api': 'http://127.0.0.1:8080' },
  },
  build: {
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (
            id.includes('node_modules/react-dom') ||
            id.includes('node_modules/react/') ||
            id.includes('node_modules/react-router')
          ) {
            return 'vendor-react';
          }
          if (
            id.includes('node_modules/i18next') ||
            id.includes('node_modules/react-i18next')
          ) {
            return 'vendor-i18n';
          }
        },
      },
    },
  },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: './src/test/setup.ts',
    css: false,
    exclude: ['**/node_modules/**', '**/e2e/**', '**/dist/**'],
  },
});
