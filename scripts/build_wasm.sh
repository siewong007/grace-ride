#!/usr/bin/env bash
# Builds all split Grace Ride WebAssembly bundles into frontend/src/wasm/pkg/
# and extracts third-party Rust crate licence notices into wasm-licenses.json.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

RUN_PREFIX=()
if [[ -x "$ROOT/dev-env.sh" ]]; then
  RUN_PREFIX=("$ROOT/dev-env.sh")
fi

run() {
  if [[ ${#RUN_PREFIX[@]} -gt 0 ]]; then
    "${RUN_PREFIX[@]}" "$@"
  else
    "$@"
  fi
}

if command -v wasm-opt >/dev/null 2>&1; then
  WASM_OPT_VER="$(wasm-opt --version | grep -oE '[0-9]+' | head -n1 || true)"
  if [[ -n "$WASM_OPT_VER" ]] && (( WASM_OPT_VER < 117 )); then
    echo "ERROR: wasm-opt version $WASM_OPT_VER is too old (< 117); Binaryen < 117 corrupts __wbindgen_externrefs table exports. Upgrade to Binaryen version_134.a+." >&2
    exit 1
  fi
fi

PKG_ROOT="$ROOT/frontend/src/wasm/pkg"
mkdir -p "$PKG_ROOT"

build_pkg() {
  local crate_dir="$1"
  local out_name="$2"
  local pkg_dir="$3"
  local out_dir="$PKG_ROOT/$pkg_dir"

  rm -rf "$out_dir"
  mkdir -p "$out_dir"

  CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=true run wasm-pack build "$ROOT/$crate_dir" \
    --target web \
    --release \
    --out-dir "$out_dir" \
    --out-name "$out_name" \
    -- --locked

  rm -f "$out_dir/.gitignore" "$out_dir/package.json" "$out_dir/README.md"
}

build_pkg "crates/graceride-wasm-qr" "graceride_wasm_qr" "qr"
build_pkg "crates/graceride-wasm-admin" "graceride_wasm_admin" "admin"
build_pkg "crates/graceride-wasm-member" "graceride_wasm_member" "member"

# Collect third-party Rust crate licence texts for the shipped WASM dependency graphs.
META_JSON="$(run cargo metadata --format-version 1 --locked)"
bun -e '
const fs = require("node:fs");
const path = require("node:path");
const meta = JSON.parse(fs.readFileSync(0, "utf8"));
const pkgById = new Map(meta.packages.map((p) => [p.id, p]));
const resolveNodes = new Map((meta.resolve?.nodes || []).map((n) => [n.id, n]));
const targets = new Set(["graceride-wasm-qr", "graceride-wasm-admin", "graceride-wasm-member"]);
const visited = new Set();
const queue = [];

for (const p of meta.packages) {
  if (targets.has(p.name)) queue.push(p.id);
}
while (queue.length > 0) {
  const id = queue.shift();
  if (visited.has(id)) continue;
  visited.add(id);
  const node = resolveNodes.get(id);
  if (!node) continue;
  for (const dep of node.deps || []) {
    const isNormal = (dep.dep_kinds || []).some((k) => !k.kind || k.kind === "normal");
    if (isNormal) queue.push(dep.pkg);
  }
}

const out = [];
for (const id of visited) {
  const p = pkgById.get(id);
  if (!p || !p.source) continue; // skip workspace path crates
  const dir = path.dirname(p.manifest_path);
  let text = "";
  if (fs.existsSync(dir)) {
    const files = fs
      .readdirSync(dir)
      .filter((f) => /^(licen[cs]e|copying|notice)([-._].*)?$/i.test(f))
      .filter((f) => fs.statSync(path.join(dir, f)).isFile())
      .sort();
    const unique = [...new Set(files.map((f) => fs.readFileSync(path.join(dir, f), "utf8").trim()))];
    text = unique.join("\n\n");
  }
  const license = p.license || "UNKNOWN";
  if (!text) text = `(no licence file shipped; crate declares ${license})`;
  out.push({ name: p.name, version: p.version, license, text });
}

out.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
fs.writeFileSync(process.argv[1], `${JSON.stringify(out, null, 2)}\n`);
console.log(`wasm-licenses.json: ${out.length} Rust crates`);
' "$PKG_ROOT/wasm-licenses.json" <<<"$META_JSON"

bun "$ROOT/scripts/check_wasm_budgets.mjs"
