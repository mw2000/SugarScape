# sugarscape-web

A page that runs the engine in the browser, compiled to WebAssembly. Nothing is
installed and nothing leaves the page. People watch a world move, pause and step
it, change its settings, and see population, inequality, and prices respond. The
map is a `Frame` from [`sugarscape-view`](../view), and every number on the page
is the engine's own `Metrics`, as a study would record them.

A researcher can open an experiment file and follow one arm and seed: the page
founds the world as `sugarscape run` does and steps it with `Arm::step`, which a
study uses too, so its fingerprint matches the study's manifest at every
checkpoint. A snapshot from a study continues where the run ended. Changes made
on the page are `Intervention`s, so a changed world is still one the engine could
have reached, and the page lists every change it made.

Build it and serve the `www` directory:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131   # the version in Cargo.lock
cargo build --release -p sugarscape-web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir crates/web/www/pkg \
  target/wasm32-unknown-unknown/release/sugarscape_web.wasm
python3 -m http.server -d crates/web/www 8000
```

Every push to `main` publishes the page on GitHub Pages through `.github/workflows/pages.yml`.

A link can carry the settings after `#`, as the page's own address does, so a link
opens the same world for whoever follows it.
