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

Las carpetas `test_snapshots/` se versionan a propósito: muestran si cambió
el comportamiento de un contrato. Si lo cambias adrede, corre `cargo test`
y commitea los snapshots nuevos junto con el cambio.

## Quién firma

Los clientes no tienen una cuenta clásica (`G…`): tienen una cuenta de
contrato (`C…`) que se aprueba con passkey, la Smart Account de OpenZeppelin
(`stellar-accounts` v0.8). Estos contratos no la distinguen: piden
`require_auth` a la dirección y la red llama al `__check_auth` de la cuenta.

| Función | Firma de la cuenta del cliente |
| --- | --- |
| `deposit_collateral` | el depositante, con la transferencia de la garantía dentro |
| `open_loan` | el prestatario, además del operator |
| `repay` | quien paga, con la transferencia del pago dentro |
| `withdraw_unused`, `claim_collateral` | el depositante |

Cada firma cubre una llamada con sus montos exactos y tiene un nonce: no
sirve para otro monto ni se puede usar dos veces. Las pruebas de
[`contracts/loan/src/test/cuenta_contrato.rs`](contracts/loan/src/test/cuenta_contrato.rs)
lo verifican sin simular autorizaciones.

## Ramas

- `dev`: aquí se trabaja.
- `main`: lo que está listo. Solo recibe cambios por pull request desde `dev`,
  con las comprobaciones en verde.

## Relación con los demás repos

- [primerpaso-backend](https://github.com/PrimerPasoBank/primerpaso-backend):
  API, base de datos e indexador. Usa las direcciones de estos contratos y
  arma las firmas con passkey de cada operación.
- [primerpaso-frontend](https://github.com/PrimerPasoBank/primerpaso-frontend):
  la web de clientes y del equipo.
- [PrimerPaso](https://github.com/PrimerPasoBank/PrimerPaso): el repo original
  donde empezó el proyecto. Conserva el historial completo de estos contratos.
