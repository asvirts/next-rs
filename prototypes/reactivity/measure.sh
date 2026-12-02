#!/usr/bin/env bash
# PROTOTYPE: measure the hydrate bundle of each model, both "minimal" (Counter only)
# and "all four islands". Pipeline: cargo (opt-level=z, LTO, panic=abort) -> wasm-bindgen
# -> wasm-opt -Oz -> gzip -9 / brotli -q 11. Stable Rust only (no build-std).
set -euo pipefail
cd "$(dirname "$0")"
out=target/measure; rm -rf "$out"; mkdir -p "$out"
printf '%-16s %-8s %10s %10s %10s %10s\n' model build raw_wasm opt_wasm gzip brotli
for crate in yew-hooks-vdom leptos-signals dioxus-hybrid; do
  lib=${crate//-/_}
  for build in minimal all; do
    feats=hydrate; [ "$build" = minimal ] && feats="hydrate,minimal"
    cargo build -q -p "$crate" --target wasm32-unknown-unknown --profile wasm \
      --no-default-features --features "$feats"
    d="$out/$crate-$build"; mkdir -p "$d"
    wasm-bindgen --target web --no-typescript --out-dir "$d" "target/wasm32-unknown-unknown/wasm/$lib.wasm"
    raw=$(stat -f%z "$d/${lib}_bg.wasm")
    wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types \
      "$d/${lib}_bg.wasm" -o "$d/opt.wasm"
    opt=$(stat -f%z "$d/opt.wasm")
    gz=$(gzip -9c "$d/opt.wasm" | wc -c | tr -d ' ')
    br=$(brotli -q 11 -c "$d/opt.wasm" | wc -c | tr -d ' ')
    js=$(cat "$d"/*.js | brotli -q 11 -c | wc -c | tr -d ' ')
    printf '%-16s %-8s %10s %10s %10s %10s   (+%s B brotli JS glue)\n' "$crate" "$build" "$raw" "$opt" "$gz" "$br" "$js"
  done
done
