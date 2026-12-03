<img src="assets/icon.svg" width="64" height="64" alt="">

# next.rs

Created in [T3 Code](https://t3.codes).

## Try it

next.rs isn't on crates.io yet, so point a new app at a local checkout:

```sh
cargo install --path crates/cargo-next
cargo next new hello --next-path /path/to/next-rs
cd hello
cargo test        # the app's next-test test
cargo next dev    # http://localhost:3000
```

This is milestone 1, the walking skeleton ([#42](https://github.com/asvirts/next-rs/issues/42)): one root layout and one page, server-rendered on the self-host (hyper) Adapter. The design lives in the [v0.1 map](https://github.com/asvirts/next-rs/issues/2), [`docs/adr/`](docs/adr) and [`GLOSSARY.md`](GLOSSARY.md).
