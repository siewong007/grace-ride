# syntax=docker/dockerfile:1.7
# 恩典同行 Grace Ride — single image: Rust API + built React app + split WebAssembly modules.

# ---------- WebAssembly ----------
FROM rust:1-bookworm AS wasm
RUN apt-get update \
  && apt-get install -y --no-install-recommends curl ca-certificates python3 \
  && rm -rf /var/lib/apt/lists/* \
  && arch="$(uname -m)" \
  && case "$arch" in \
       x86_64) bin_arch="x86_64-linux"; bin_sha="1d36402f83ccef82f7d53ed5cc4a1f55b73b4e9e141e469397cdcdc33d46f6dd" ;; \
       aarch64) bin_arch="aarch64-linux"; bin_sha="9dee1c7735f4aaff2a18bd62b6087147f49dff66e709de436ffa7560a208c4df" ;; \
       *) echo "Unsupported architecture: $arch" >&2; exit 1 ;; \
     esac \
  && curl -fsSL "https://github.com/WebAssembly/binaryen/releases/download/version_134.a/binaryen-version_134.a-${bin_arch}.tar.gz" -o /tmp/binaryen.tar.gz \
  && echo "${bin_sha}  /tmp/binaryen.tar.gz" | sha256sum -c - \
  && tar -xzf /tmp/binaryen.tar.gz -C /usr/local --strip-components=1 \
  && rm -f /tmp/binaryen.tar.gz \
  && ldconfig
WORKDIR /src
COPY rust-toolchain.toml ./
RUN rustup target add wasm32-unknown-unknown
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
  --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
  cargo install --locked wasm-bindgen-cli --version 0.2.130 --root /usr/local
COPY LICENSE Cargo.toml Cargo.lock ./
COPY crates/ ./crates/
COPY backend/Cargo.toml backend/rust-toolchain.toml ./backend/
RUN mkdir -p backend/src && echo 'fn main() {}' > backend/src/main.rs && echo '' > backend/src/lib.rs
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
  --mount=type=cache,target=/usr/local/cargo/git,sharing=locked <<'EOF'
set -eu
cargo build --profile wasm-release --locked --target wasm32-unknown-unknown \
  -p graceride-wasm-qr -p graceride-wasm-admin -p graceride-wasm-member
mkdir -p /wasm/pkg/qr /wasm/pkg/admin /wasm/pkg/member
for pair in "graceride_wasm_qr:qr" "graceride_wasm_admin:admin" "graceride_wasm_member:member"; do
  crate="${pair%%:*}"
  dir="${pair##*:}"
  wasm-bindgen --target web --out-dir "/wasm/pkg/$dir" --out-name "$crate" "target/wasm32-unknown-unknown/wasm-release/$crate.wasm"
  wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types \
    -o "/wasm/pkg/$dir/${crate}_bg.wasm" "/wasm/pkg/$dir/${crate}_bg.wasm"
done
cargo metadata --format-version 1 --locked > /tmp/meta.json
python3 - <<'PY'
import json, os, re
with open("/tmp/meta.json", "r", encoding="utf-8") as fh:
    meta = json.load(fh)
os.remove("/tmp/meta.json")
pkgs = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta.get("resolve", {}).get("nodes", [])}
targets = {"graceride-wasm-qr", "graceride-wasm-admin", "graceride-wasm-member"}
visited, queue = set(), [p["id"] for p in meta["packages"] if p["name"] in targets]
while queue:
    i = queue.pop(0)
    if i in visited:
        continue
    visited.add(i)
    for d in nodes.get(i, {}).get("deps", []):
        if any((not k.get("kind")) or k.get("kind") == "normal" for k in d.get("dep_kinds", [])):
            queue.append(d["pkg"])
out = []
pat = re.compile(r"^(licen[cs]e|copying|notice)([-._].*)?$", re.I)
for i in visited:
    p = pkgs.get(i)
    if not p or not p.get("source"):
        continue
    d = os.path.dirname(p["manifest_path"])
    texts = []
    if os.path.isdir(d):
        for f in sorted(os.listdir(d)):
            fp = os.path.join(d, f)
            if pat.match(f) and os.path.isfile(fp):
                t = open(fp, "r", encoding="utf-8", errors="replace").read().strip()
                if t and t not in texts:
                    texts.append(t)
    lic = p.get("license") or "UNKNOWN"
    out.append({"name": p["name"], "version": p["version"], "license": lic, "text": "\n\n".join(texts) or f"(no licence file shipped; crate declares {lic})"})
out.sort(key=lambda x: (x["name"], x["version"]))
open("/wasm/pkg/wasm-licenses.json", "w", encoding="utf-8").write(json.dumps(out, indent=2) + "\n")
PY
EOF

# ---------- Frontend ----------
FROM oven/bun:1-alpine AS web
WORKDIR /web
COPY frontend/package.json frontend/bun.lock ./
RUN --mount=type=cache,target=/root/.bun/install/cache bun install --frozen-lockfile --ignore-scripts
COPY frontend/ ./
COPY --from=wasm /wasm/pkg ./src/wasm/pkg
RUN bun run build

# ---------- Backend ----------
FROM rust:1-bookworm AS api
# rustls' crypto backend (aws-lc-sys, pulled in by reqwest and sentry) compiles AWS-LC
# with CMake. The rust image ships a C toolchain but not cmake.
RUN apt-get update \
  && apt-get install -y --no-install-recommends cmake \
  && rm -rf /var/lib/apt/lists/*
WORKDIR /src
# Cache dependencies separately from application code. The toolchain pin comes first
# so both builds below use the same rustc.
COPY LICENSE Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates/ ./crates/
COPY backend/Cargo.toml backend/rust-toolchain.toml ./backend/
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
  --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
  mkdir -p backend/src && echo 'fn main() {}' > backend/src/main.rs && echo '' > backend/src/lib.rs \
  && cargo build --release --locked -p grace-ride \
  && rm -rf backend/src target/release/.fingerprint/grace-ride* target/release/deps/*grace_ride* target/release/grace-ride*
COPY backend/ ./backend/
# COPY keeps the checkout's mtimes, which are older than the stub build above, so
# cargo can treat the stub as fresh and ship `fn main() {}` (it did: the container
# exited silently and every deploy rolled back). Touch forces a real rebuild, and
# the size check fails the build if the stub binary ever slips through again.
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
  --mount=type=cache,target=/usr/local/cargo/git,sharing=locked \
  touch backend/src/main.rs backend/src/lib.rs \
  && CARGO_PROFILE_RELEASE_STRIP=true cargo build --release --locked -p grace-ride \
  && size=$(stat -c%s target/release/grace-ride) \
  && if [ "$size" -lt 5000000 ]; then echo "grace-ride binary is only $size bytes: stub build shipped" >&2; exit 1; fi

# ---------- Runtime ----------
FROM debian:bookworm-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates tzdata \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --system --uid 10001 --home /app --shell /usr/sbin/nologin grace \
  && mkdir -p /data/uploads && chown -R grace /data
WORKDIR /app
COPY --from=api /src/target/release/grace-ride /app/grace-ride
COPY --from=web /web/dist /app/web
ENV TZ=Asia/Kuala_Lumpur \
    BIND=0.0.0.0:8080 \
    UPLOAD_DIR=/data/uploads \
    STATIC_DIR=/app/web \
    DEV_MODE=false \
    TRUST_PROXY=false \
    LOG_FORMAT=json \
    RUST_LOG=grace_ride=info,tower_http=warn
USER grace
VOLUME ["/data"]
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 CMD ["/app/grace-ride", "healthcheck"]
ENTRYPOINT ["/app/grace-ride"]
