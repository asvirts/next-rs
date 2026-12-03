#!/bin/sh
# Writes .vercel/output (Build Output API v3) for the probe.
# Usage: BYPASS_TOKEN=... ./build.sh
set -eu
cd "$(dirname "$0")"
: "${BYPASS_TOKEN:?set BYPASS_TOKEN (>= 32 chars)}"
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
  cargo build --release --target x86_64-unknown-linux-musl
O=.vercel/output
rm -rf "$O"; mkdir -p "$O/static" "$O/functions/index.func"
cp target/x86_64-unknown-linux-musl/release/isr-probe "$O/functions/index.func/executable"
# Same shape `vercel build` writes for @vercel/rust.
cat > "$O/functions/index.func/.vc-config.json" <<J
{"runtime":"executable","handler":"executable","runtimeLanguage":"rust","supportsResponseStreaming":true,"architecture":"x86_64","maxDuration":30}
J
prerender() { # name expiration
  ln -s index.func "$O/functions/$1.func"
  printf '{"expiration":%s,"bypassToken":"%s"}\n' "$2" "$BYPASS_TOKEN" > "$O/functions/$1.prerender-config.json"
}
prerender isr-time 30
prerender isr-demand false
prerender isr-tag false
prerender isr-stream 60
cat > "$O/config.json" <<J
{"version":3,"routes":[{"handle":"filesystem"},{"src":"/(.*)","dest":"/index"}]}
J
find "$O" | sort
