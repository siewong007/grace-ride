// Writes public/third-party-licenses.txt: the licence text of every production
// dependency that ends up in the browser bundle. MIT, ISC, BSD, OFL (Jost font) and
// Hippocratic (react-leaflet) all require their notice to travel with copies of the code,
// and serving the bundle to members' phones is distribution. Runs as `bun run prebuild`.
// Also writes the same data as public/third-party-licenses.json, which the /licences page
// reads to show it as a styled list instead of a wall of text.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const out = path.join(root, 'public', 'third-party-licenses.txt');
const outJson = path.join(root, 'public', 'third-party-licenses.json');

// Walk production dependencies directly from package.json + node_modules so the script
// works uniformly across Bun (hoisted or isolated .bun store), pnpm, and npm without
// spawning any package manager CLI subprocess.
function resolvePackageDir(pkgName, fromDir) {
  let cur = fromDir;
  while (true) {
    const candidate = path.join(cur, 'node_modules', pkgName);
    if (fs.existsSync(path.join(candidate, 'package.json'))) {
      return fs.realpathSync(candidate);
    }
    const parent = path.dirname(cur);
    if (parent === cur) return null;
    cur = parent;
  }
}

const visitedDirs = new Set();
const dirs = [];
const rootPkg = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
const queue = Object.keys({
  ...rootPkg.dependencies,
  ...rootPkg.optionalDependencies,
}).map((dep) => ({ dep, fromDir: root }));

while (queue.length > 0) {
  const { dep, fromDir } = queue.shift();
  const resolvedDir = resolvePackageDir(dep, fromDir);
  if (!resolvedDir || visitedDirs.has(resolvedDir)) continue;
  visitedDirs.add(resolvedDir);
  dirs.push(resolvedDir);

  const pkg = JSON.parse(fs.readFileSync(path.join(resolvedDir, 'package.json'), 'utf8'));
  for (const childDep of Object.keys({ ...pkg.dependencies, ...pkg.optionalDependencies })) {
    queue.push({ dep: childDep, fromDir: resolvedDir });
  }
}

const seen = new Map();
for (const dir of dirs) {
  const pkgFile = path.join(dir, 'package.json');
  if (!fs.existsSync(pkgFile)) continue;
  const pkg = JSON.parse(fs.readFileSync(pkgFile, 'utf8'));
  const id = `${pkg.name}@${pkg.version}`;
  if (seen.has(id)) continue;
  const license = typeof pkg.license === 'string' ? pkg.license : pkg.license?.type ?? 'UNKNOWN';
  // Packages name the file many ways: LICENSE, LICENCE.md, LICENSE-MIT.txt, COPYING.LESSER,
  // NOTICE. Match the stem plus any suffix and read every variant, because a dual-licensed
  // package ships one file per licence.
  const licenseFiles = fs
    .readdirSync(dir)
    .filter((f) => /^(licen[cs]e|copying|notice)([-._].*)?$/i.test(f))
    .filter((f) => fs.statSync(path.join(dir, f)).isFile())
    .sort();
  const texts = [
    ...new Set(licenseFiles.map((f) => fs.readFileSync(path.join(dir, f), 'utf8').trim())),
  ];
  const text = texts.length ? texts.join('\n\n') : `(no licence file shipped; package declares ${license})`;
  seen.set(id, { name: pkg.name, version: pkg.version, license, text });
}

// Include Rust crates compiled into shipped WebAssembly bundles when present.
const wasmLicensesPath = path.join(root, 'src', 'wasm', 'pkg', 'wasm-licenses.json');
if (fs.existsSync(wasmLicensesPath)) {
  const wasmPackages = JSON.parse(fs.readFileSync(wasmLicensesPath, 'utf8'));
  for (const pkg of wasmPackages) {
    const name = `rust:${pkg.name}`;
    const id = `${name}@${pkg.version}`;
    if (!seen.has(id)) {
      seen.set(id, {
        name,
        version: pkg.version,
        license: pkg.license || 'UNKNOWN',
        text: pkg.text || `(no licence file shipped; crate declares ${pkg.license || 'UNKNOWN'})`,
      });
    }
  }
}

const header = `Grace Ride (恩典同行) — third-party software notices
Grace Ride itself is proprietary; see LICENSE in the source repository.
The web app includes the open-source packages below. Map data © OpenStreetMap contributors,
available under the Open Database License (https://www.openstreetmap.org/copyright).
`;
const body = [...seen]
  .sort(([a], [b]) => a.localeCompare(b))
  .map(([id, { license, text }]) => `${'='.repeat(78)}\n${id} — ${license}\n${'='.repeat(78)}\n${text}\n`)
  .join('\n');
fs.writeFileSync(out, `${header}\n${body}`);

const packages = [...seen]
  .sort(([a], [b]) => a.localeCompare(b))
  .map(([, { name, version, license, text }]) => ({ name, version, license, text }));
fs.writeFileSync(outJson, `${JSON.stringify(packages, null, 2)}\n`);

console.log(`third-party-licenses.txt / .json: ${packages.length} packages`);
