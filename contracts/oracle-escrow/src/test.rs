#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::{
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    vec, Address, Env, IntoVal, Symbol,
};

const AMOUNT: i128 = 2_500_000; // 0.25 USDC at 7 decimals

struct Setup<'a> {
    env: Env,
    client: OracleEscrowClient<'a>,
    token: TokenClient<'a>,
    contract: Address,
    admin: Address,
    platform: Address,
    payer: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let platform = Address::generate(&env);
    let payer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
    StellarAssetClient::new(&env, &sac.address()).mint(&payer, &(AMOUNT * 10));
    let contract = env.register(OracleEscrow, (&admin, &sac.address(), &platform));
    let client = OracleEscrowClient::new(&env, &contract);
    let token = TokenClient::new(&env, &sac.address());
    Setup { env, client, token, contract, admin, platform, payer }
}

#[test]
fn submit_locks_funds() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    assert_eq!(s.token.balance(&s.contract), AMOUNT);
    assert_eq!(s.token.balance(&s.payer), AMOUNT * 9);
    let q = s.client.get_question(&s.payer, &1);
    assert_eq!(q.status, Status::Pending);
    assert_eq!(q.amount, AMOUNT);
    assert_eq!(q.payer, s.payer);
}

#[test]
fn duplicate_submit_fails() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    assert_eq!(
        s.client.try_submit(&s.payer, &1, &AMOUNT),
        Err(Ok(ContractError::QuestionAlreadyExists))
    );
}

#[test]
fn invalid_amount_fails() {
    let s = setup();
    assert_eq!(s.client.try_submit(&s.payer, &1, &0), Err(Ok(ContractError::InvalidAmount)));
}

#[test]
fn resolve_splits_pool_and_pays_fee() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    let w1 = Address::generate(&s.env);
    let w2 = Address::generate(&s.env);
    s.client.resolve(&s.payer, &1, &vec![&s.env, w1.clone(), w2.clone()]);
    assert_eq!(s.token.balance(&s.platform), 500_000);
    assert_eq!(s.token.balance(&w1), 1_000_000);
    assert_eq!(s.token.balance(&w2), 1_000_000);
    assert_eq!(s.token.balance(&s.contract), 0);
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Resolved);
}

#[test]
fn resolve_dust_goes_to_platform() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    let ws = vec![
        &s.env,
        Address::generate(&s.env),
        Address::generate(&s.env),
        Address::generate(&s.env),
    ];
    s.client.resolve(&s.payer, &1, &ws);
    for w in ws.iter() {
        assert_eq!(s.token.balance(&w), 666_666);
    }
    assert_eq!(s.token.balance(&s.platform), 500_002);
    assert_eq!(s.token.balance(&s.contract), 0);
}

#[test]
fn resolve_zero_workers_fails() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    assert_eq!(
        s.client.try_resolve(&s.payer, &1, &Vec::new(&s.env)),
        Err(Ok(ContractError::NoWorkers))
    );
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Pending);
}

#[test]
fn resolve_twice_fails() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    let ws = vec![&s.env, Address::generate(&s.env)];
    s.client.resolve(&s.payer, &1, &ws);
    assert_eq!(s.client.try_resolve(&s.payer, &1, &ws), Err(Ok(ContractError::QuestionNotPending)));
}

#[test]
fn refund_returns_full_amount() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    s.client.refund(&s.payer, &1);
    assert_eq!(s.token.balance(&s.payer), AMOUNT * 10);
    assert_eq!(s.token.balance(&s.contract), 0);
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Refunded);
}

#[test]
fn refund_after_resolve_rejected() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    s.client.resolve(&s.payer, &1, &vec![&s.env, Address::generate(&s.env)]);
    assert_eq!(s.client.try_refund(&s.payer, &1), Err(Ok(ContractError::QuestionNotPending)));
}

#[test]
fn unknown_question_fails() {
    let s = setup();
    let ws = vec![&s.env, Address::generate(&s.env)];
    assert_eq!(s.client.try_resolve(&s.payer, &9, &ws), Err(Ok(ContractError::QuestionNotFound)));
    assert_eq!(s.client.try_refund(&s.payer, &9), Err(Ok(ContractError::QuestionNotFound)));
    assert_eq!(s.client.try_get_question(&s.payer, &9), Err(Ok(ContractError::QuestionNotFound)));
}

#[test]
fn constructor_stores_config_and_cannot_be_called_again() {
    let s = setup();
    s.env.as_contract(&s.contract, || {
        assert_eq!(config(&s.env, DataKey::Admin), s.admin);
        assert_eq!(config(&s.env, DataKey::Token), s.token.address);
        assert_eq!(config(&s.env, DataKey::Platform), s.platform);
    });
    // Replaces v0.1's double-initialize test: neither entry point is callable.
    let args = (&s.payer, &s.token.address, &s.payer).into_val(&s.env);
    for f in ["__constructor", "initialize"] {
        let r = s.env.try_invoke_contract::<(), soroban_sdk::Error>(
            &s.contract,
            &Symbol::new(&s.env, f),
            Vec::clone(&args),
        );
        assert!(r.is_err(), "{f} must not be callable");
    }
    s.env.as_contract(&s.contract, || assert_eq!(config(&s.env, DataKey::Admin), s.admin));
}

#[test]
fn settlement_requires_admin_auth() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    s.env.set_auths(&[]); // drop mocked auths: non-admin call must fail
    assert!(s.client.try_refund(&s.payer, &1).is_err());
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Pending);
}
