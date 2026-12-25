//! Préstamo con cuentas de contrato (direcciones C), como las cuentas con
//! passkey de los clientes. A diferencia del resto de las pruebas, aquí no se
//! simulan las firmas: cada operación lleva su autorización y la cuenta la
//! aprueba o la rechaza en su propio `__check_auth`.
extern crate std;

use super::*;
use soroban_sdk::{
    auth::{Context, CustomAccountInterface},
    contracterror,
    crypto::Hash,
    testutils::{MockAuth, MockAuthInvoke},
    xdr::{ScBytes, ScVal, SorobanAuthorizationEntry, SorobanCredentials},
    BytesN,
};

#[contracterror]
#[derive(Copy, Clone, Debug, PartialEq)]
#[repr(u32)]
enum ErrorCuenta {
    FirmaInvalida = 1,
}

#[contracttype]
#[derive(Clone)]
enum ClaveCuenta {
    Llave,
    Aprobadas,
}

/// Cuenta mínima: aprueba si la firma es su llave y anota qué funciones
/// aprobó. La cuenta real verifica una firma WebAuthn; aquí basta con saber
/// que el contrato pide la autorización de la cuenta y respeta su respuesta.
#[contract]
struct CuentaDePrueba;

#[contractimpl]
impl CuentaDePrueba {
    pub fn __constructor(env: Env, llave: BytesN<32>) {
        env.storage().instance().set(&ClaveCuenta::Llave, &llave);
    }

    pub fn aprobadas(env: Env) -> Vec<Symbol> {
        env.storage()
            .instance()
            .get(&ClaveCuenta::Aprobadas)
            .unwrap_or(Vec::new(&env))
    }
}

#[contractimpl]
impl CustomAccountInterface for CuentaDePrueba {
    type Signature = BytesN<32>;
    type Error = ErrorCuenta;

    #[allow(non_snake_case)]
    fn __check_auth(
        env: Env,
        _carga: Hash<32>,
        firma: BytesN<32>,
        contextos: Vec<Context>,
    ) -> Result<(), ErrorCuenta> {
        let llave: BytesN<32> = env.storage().instance().get(&ClaveCuenta::Llave).unwrap();
        if firma != llave {
            return Err(ErrorCuenta::FirmaInvalida);
        }
        let mut aprobadas = Self::aprobadas(env.clone());
        for contexto in contextos.iter() {
            if let Context::Contract(c) = contexto {
                aprobadas.push_back(c.fn_name);
            }
        }
        env.storage()
            .instance()
            .set(&ClaveCuenta::Aprobadas, &aprobadas);
        Ok(())
    }
}

fn llave(env: &Env, n: u8) -> BytesN<32> {
    BytesN::from_array(env, &[n; 32])
}

fn cuenta_de_contrato(env: &Env, n: u8) -> Address {
    env.register(CuentaDePrueba, (llave(env, n),))
}

/// Autorización de `cuenta` para `invocacion`, firmada con `firma`.
fn autorizacion(
    cuenta: &Address,
    invocacion: &MockAuthInvoke,
    firma: &BytesN<32>,
) -> SorobanAuthorizationEntry {
    let mut entrada: SorobanAuthorizationEntry = (&MockAuth {
        address: cuenta,
        invoke: invocacion,
    })
        .into();
    if let SorobanCredentials::Address(ref mut c) = entrada.credentials {
        c.signature = ScVal::Bytes(ScBytes(firma.to_array().to_vec().try_into().unwrap()));
    }
    entrada
}

fn nombres(env: &Env, lista: &[&str]) -> Vec<Symbol> {
    let mut v = Vec::new(env);
    for n in lista {
        v.push_back(Symbol::new(env, n));
    }
    v
}

/// Escenario con el estudiante y el operator como cuentas de contrato.
struct Escenario<'a> {
    ctx: Ctx<'a>,
    estudiante: Address,
    operador: Address,
}

fn escenario() -> Escenario<'static> {
    let ctx = setup();
    let estudiante = cuenta_de_contrato(&ctx.env, 1);
    let operador = cuenta_de_contrato(&ctx.env, 2);
    ctx.token_admin.mint(&estudiante, &usdc(1_400));
    ctx.loan.set_operator(&operador, &true);
    Escenario {
        ctx,
        estudiante,
        operador,
    }
}

impl Escenario<'_> {
    fn depositar(&self, monto: i128, firma: &BytesN<32>) -> Result<u64, ()> {
        let ctx = &self.ctx;
        let transfer = MockAuthInvoke {
            contract: &ctx.token.address,
            fn_name: "transfer",
            args: (&self.estudiante, &ctx.loan_addr, monto).into_val(&ctx.env),
            sub_invokes: &[],
        };
        let deposito = MockAuthInvoke {
            contract: &ctx.loan_addr,
            fn_name: "deposit_collateral",
            args: (&self.estudiante, &self.estudiante, monto).into_val(&ctx.env),
            sub_invokes: &[transfer],
        };
        ctx.env
            .set_auths(&[autorizacion(&self.estudiante, &deposito, firma)]);
        match ctx
            .loan
            .try_deposit_collateral(&self.estudiante, &self.estudiante, &monto)
        {
            Ok(Ok(id)) => Ok(id),
            _ => Err(()),
        }
    }

    fn abrir(
        &self,
        posicion: u64,
        capital: i128,
        cuotas: u32,
        firma: &BytesN<32>,
    ) -> Result<u64, ()> {
        let ctx = &self.ctx;
        let args: Vec<Val> =
            (&self.operador, posicion, capital, cuotas, T0 + MES, MES).into_val(&ctx.env);
        let apertura = MockAuthInvoke {
            contract: &ctx.loan_addr,
            fn_name: "open_loan",
            args,
            sub_invokes: &[],
        };
        ctx.env.set_auths(&[
            autorizacion(&self.operador, &apertura, &llave(&ctx.env, 2)),
            autorizacion(&self.estudiante, &apertura, firma),
        ]);
        match ctx.loan.try_open_loan(
            &self.operador,
            &posicion,
            &capital,
            &cuotas,
            &(T0 + MES),
            &MES,
        ) {
            Ok(Ok(id)) => Ok(id),
            _ => Err(()),
        }
    }

    fn autorizacion_de_pago(
        &self,
        id: u64,
        capital: i128,
        interes: i128,
    ) -> SorobanAuthorizationEntry {
        let ctx = &self.ctx;
        let transfer = MockAuthInvoke {
            contract: &ctx.token.address,
            fn_name: "transfer",
            args: (&self.estudiante, &ctx.treasury, capital + interes).into_val(&ctx.env),
            sub_invokes: &[],
        };
        let pago = MockAuthInvoke {
            contract: &ctx.loan_addr,
            fn_name: "repay",
            args: (&self.estudiante, id, capital, interes).into_val(&ctx.env),
            sub_invokes: &[transfer],
        };
        autorizacion(&self.estudiante, &pago, &llave(&ctx.env, 1))
    }
}

#[test]
fn una_cuenta_de_contrato_deposita_pide_y_paga_aprobando_cada_firma() {
    let e = escenario();
    let ctx = &e.ctx;
    let firma = llave(&ctx.env, 1);

    let pos = e.depositar(usdc(1_250), &firma).unwrap();
    let id = e.abrir(pos, usdc(1_000), 10, &firma).unwrap();
    assert_eq!(ctx.token.balance(&e.estudiante), usdc(150) + usdc(990));

    for k in 0..10u64 {
        ctx.ir_a(T0 + k * MES + 1);
        let q = ctx.loan.quote_next_payment(&id);
        ctx.env.set_auths(&[e.autorizacion_de_pago(
            id,
            q.next_installment_principal,
            q.interest_due,
        )]);
        ctx.loan.repay(
            &e.estudiante,
            &id,
            &q.next_installment_principal,
            &q.interest_due,
        );
    }

    assert_eq!(ctx.loan.get_loan(&id).unwrap().status, LoanStatus::Repaid);
    // Recuperó toda la garantía y el historial quedó a nombre de la cuenta C.
    assert_eq!(ctx.token.balance(&ctx.loan_addr), 0);
    let r = ctx.history.get_record(&e.estudiante);
    assert_eq!((r.on_time, r.late), (10, 0));

    // La cuenta aprobó, en este orden, el depósito con su transferencia, la
    // apertura y cada pago con su transferencia.
    let mut esperadas = nombres(&ctx.env, &["deposit_collateral", "transfer", "open_loan"]);
    for _ in 0..10 {
        esperadas.append(&nombres(&ctx.env, &["repay", "transfer"]));
    }
    assert_eq!(
        CuentaDePruebaClient::new(&ctx.env, &e.estudiante).aprobadas(),
        esperadas
    );
}

#[test]
fn sin_la_firma_de_la_cuenta_no_se_deposita_ni_se_abre() {
    let e = escenario();
    let ctx = &e.ctx;
    let otra = llave(&ctx.env, 9);

    assert!(e.depositar(usdc(1_250), &otra).is_err());
    assert_eq!(ctx.token.balance(&e.estudiante), usdc(1_400));

    // Con el depósito aprobado, el operator solo no alcanza para abrir.
    let pos = e.depositar(usdc(1_250), &llave(&ctx.env, 1)).unwrap();
    assert!(e.abrir(pos, usdc(1_000), 10, &otra).is_err());
    assert_eq!(ctx.token.balance(&e.estudiante), usdc(150));
}

#[test]
fn una_autorizacion_de_pago_no_se_puede_usar_dos_veces() {
    let e = escenario();
    let ctx = &e.ctx;
    let firma = llave(&ctx.env, 1);
    let pos = e.depositar(usdc(1_250), &firma).unwrap();
    let id = e.abrir(pos, usdc(1_000), 10, &firma).unwrap();

    // Paga la mitad del interés: repetir ese pago sigue siendo válido para
    // el contrato, así que lo único que puede frenarlo es la autorización.
    ctx.ir_a(T0 + MES + 1);
    let mitad = ctx.loan.quote_next_payment(&id).interest_due / 2;
    let pago = e.autorizacion_de_pago(id, 0, mitad);
    ctx.env.set_auths(core::slice::from_ref(&pago));
    ctx.loan.repay(&e.estudiante, &id, &0, &mitad);

    // La misma autorización (mismo nonce) ya se consumió: no cobra otra vez.
    let saldo = ctx.token.balance(&e.estudiante);
    ctx.env.set_auths(&[pago]);
    let res = ctx.loan.try_repay(&e.estudiante, &id, &0, &mitad);
    assert!(res.is_err());
    assert_eq!(ctx.token.balance(&e.estudiante), saldo);

    // Con una autorización nueva, el mismo pago pasa.
    ctx.env.set_auths(&[e.autorizacion_de_pago(id, 0, mitad)]);
    ctx.loan.repay(&e.estudiante, &id, &0, &mitad);
    assert_eq!(ctx.token.balance(&e.estudiante), saldo - mitad);
}

#[test]
fn la_autorizacion_cubre_solo_el_monto_firmado() {
    let e = escenario();
    let ctx = &e.ctx;
    let firma = llave(&ctx.env, 1);
    let pos = e.depositar(usdc(1_250), &firma).unwrap();
    let id = e.abrir(pos, usdc(1_000), 10, &firma).unwrap();

    // Firmó pagar solo el interés; no sirve para pagar además capital.
    ctx.ir_a(T0 + MES + 1);
    let q = ctx.loan.quote_next_payment(&id);
    ctx.env
        .set_auths(&[e.autorizacion_de_pago(id, 0, q.interest_due)]);
    let res = ctx
        .loan
        .try_repay(&e.estudiante, &id, &usdc(100), &q.interest_due);
    assert!(res.is_err());
    assert_eq!(ctx.loan.get_loan(&id).unwrap().principal_paid, 0);
}
