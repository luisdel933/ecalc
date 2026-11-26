# eCalc

Editor y analizador de circuitos eléctricos en **Rust** (egui/eframe).
Funciona en **Windows, Linux y web (WebAssembly)** con el mismo código.

## Estructura
- `src/model.rs`     componentes, cables, geometría
- `src/analysis.rs`  nodos (netlist) + análisis nodal modificado DC/AC + informe
- `src/complex.rs`   complejos y solver
- `src/units.rs`     sufijos k, m(=1e6), u, n, p
- `src/calc.rs`      calculadora   · `src/tools.rs` tabla AWG
- `src/symbols.rs`   símbolos eléctricos · `src/io.rs` archivos (nativo / web)
- `src/app.rs`       interfaz, menús, lienzo
- `MANUAL.md`        manual (también se muestra en Ayuda)
- `ejemplos/`        circuitos de ejemplo (.ecalc)

## Compilar
Requiere Rust estable (https://rustup.rs).

**Windows**: `cargo run --release`

**Linux**: instalar dependencias (Debian/Ubuntu):
`sudo apt install build-essential libgtk-3-dev libxkbcommon-dev libwayland-dev libx11-dev`
y luego `cargo run --release`

**Web**:
```
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve            # desarrollo en http://127.0.0.1:8080
trunk build --release  # genera ./dist para publicar
```

**Pruebas**: `cargo test` (valores, calculadora, AWG y circuitos serie/paralelo/AC).

## Nota
Este código se escribió sin acceso a un compilador. Si `cargo build` muestra algún error
de API (versiones de eframe/web-sys), son ajustes menores.
