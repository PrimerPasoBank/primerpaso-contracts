# PrimerPaso · Contratos

Contratos inteligentes Soroban de PrimerPaso sobre Stellar.

| Contrato | Qué hace |
| --- | --- |
| [`contracts/loan`](contracts/loan) | Garantía en USDC, desembolso, cuotas, pagos, mora, liquidación y reclamos de rendimiento |
| [`contracts/history`](contracts/history) | Historial crediticio, puntaje, credencial no transferible y mantenimiento con `bump` |

Direcciones del despliegue en testnet: [`deploy-testnet.json`](deploy-testnet.json).

## Requisitos

Rust estable, `rustfmt`, el target `wasm32v1-none` y Stellar CLI 28.

```sh
rustup target add wasm32v1-none
```

## Uso

```sh
cargo test --locked          # pruebas
cargo fmt --all -- --check   # formato
stellar contract build       # WASM en target/wasm32v1-none/release/
```

Compilar un WASM no actualiza el contrato ya desplegado. Para desplegar o
actualizar, ver la [guía de testnet](docs/despliegue-testnet.md).

## Relación con los demás repos

- [primerpaso-backend](https://github.com/PrimerPasoBank/primerpaso-backend):
  API, base de datos e indexador. Usa las direcciones de estos contratos.
- [PrimerPaso](https://github.com/PrimerPasoBank/PrimerPaso): el repo original
  donde empezó el proyecto. Conserva el historial completo de estos contratos.
