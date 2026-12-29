#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::{
    map, symbol_short,
    testutils::{
        storage::{Instance as _, Persistent as _},
        Address as _, Events as _, IssuerFlags, Ledger as _, MockAuth, MockAuthInvoke,
    },
    token::{StellarAssetClient, TokenClient},
    vec, Address, Env, IntoVal, Map, Symbol, TryIntoVal, Val,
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
    setup_with_payer_balance(AMOUNT * 10)
}

fn setup_with_payer_balance<'a>(balance: i128) -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let platform = Address::generate(&env);
    let payer = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
    sac.issuer().set_flag(IssuerFlags::RevocableFlag); // lets tests freeze a holder
    StellarAssetClient::new(&env, &sac.address()).mint(&payer, &balance);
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

// ---- helpers ----

fn mint(s: &Setup, to: &Address, amount: i128) {
    StellarAssetClient::new(&s.env, &s.token.address).mint(to, &amount);
}

fn workers(env: &Env, n: u32) -> Vec<Address> {
    let mut ws = Vec::new(env);
    for _ in 0..n {
        ws.push_back(Address::generate(env));
    }
    ws
}

fn advance(env: &Env, ledgers: u32) {
    env.ledger().with_mut(|l| l.sequence_number += ledgers);
}

/// Events published by the escrow itself in the last call.
fn escrow_events(s: &Setup) -> Vec<(Address, Vec<Val>, Val)> {
    let mut out = Vec::new(&s.env);
    for e in s.env.events().all().iter() {
        if e.0 == s.contract {
            out.push_back(e);
        }
    }
    out
}

/// Amount of every token transfer in the last call, in order.
fn transfer_amounts(s: &Setup) -> std::vec::Vec<i128> {
    let mut out = std::vec::Vec::new();
    for (emitter, topics, data) in s.env.events().all().iter() {
        let name: Symbol = topics.get(0).unwrap().try_into_val(&s.env).unwrap();
        if emitter == s.token.address && name == symbol_short!("transfer") {
            out.push(data.try_into_val(&s.env).unwrap());
        }
    }
    out
}

// ---- question keys ----

#[test]
fn two_payers_use_the_same_id_independently() {
    let s = setup();
    let other = Address::generate(&s.env);
    mint(&s, &other, 1_000);
    s.client.submit(&other, &1, &1_000);
    s.client.submit(&s.payer, &1, &AMOUNT);
    assert_eq!(s.client.get_question(&other, &1).amount, 1_000);
    assert_eq!(s.client.get_question(&s.payer, &1).amount, AMOUNT);

    s.client.resolve(&s.payer, &1, &workers(&s.env, 1));
    assert_eq!(s.client.get_question(&other, &1).status, Status::Pending);
    assert_eq!(s.token.balance(&s.contract), 1_000);

    s.client.refund(&other, &1);
    assert_eq!(s.token.balance(&other), 1_000);
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Resolved);
}

#[test]
fn settled_id_cannot_be_reused() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    s.client.refund(&s.payer, &1);
    assert_eq!(
        s.client.try_submit(&s.payer, &1, &AMOUNT),
        Err(Ok(ContractError::QuestionAlreadyExists))
    );
}

#[test]
fn negative_amount_fails() {
    let s = setup();
    assert_eq!(s.client.try_submit(&s.payer, &1, &-1), Err(Ok(ContractError::InvalidAmount)));
}

#[test]
fn submit_without_enough_balance_records_nothing() {
    let s = setup();
    assert!(s.client.try_submit(&s.payer, &1, &(AMOUNT * 11)).is_err());
    assert_eq!(
        s.client.try_get_question(&s.payer, &1),
        Err(Ok(ContractError::QuestionNotFound))
    );
    assert_eq!(s.token.balance(&s.payer), AMOUNT * 10);
}

// ---- auth ----

#[test]
fn submit_requires_the_payers_auth() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    assert_eq!(s.env.auths()[0].0, s.payer);
    s.env.set_auths(&[]);
    assert!(s.client.try_submit(&s.payer, &2, &AMOUNT).is_err());
}

#[test]
fn resolve_and_refund_reject_every_signer_but_the_admin() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    let ws = workers(&s.env, 1);
    let worker = ws.get(0).unwrap();
    for signer in [&s.payer, &s.platform, &worker] {
        let resolve = MockAuthInvoke {
            contract: &s.contract,
            fn_name: "resolve",
            args: (&s.payer, 1u64, &ws).into_val(&s.env),
            sub_invokes: &[],
        };
        let refund = MockAuthInvoke {
            contract: &s.contract,
            fn_name: "refund",
            args: (&s.payer, 1u64).into_val(&s.env),
            sub_invokes: &[],
        };
        s.env.mock_auths(&[
            MockAuth { address: signer, invoke: &resolve },
            MockAuth { address: signer, invoke: &refund },
        ]);
        assert!(s.client.try_resolve(&s.payer, &1, &ws).is_err());
        assert!(s.client.try_refund(&s.payer, &1).is_err());
    }
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Pending);

    // The same shape of authorization works when the admin is the signer.
    s.env.mock_auths(&[MockAuth {
        address: &s.admin,
        invoke: &MockAuthInvoke {
            contract: &s.contract,
            fn_name: "resolve",
            args: (&s.payer, 1u64, &ws).into_val(&s.env),
            sub_invokes: &[],
        },
    }]);
    s.client.resolve(&s.payer, &1, &ws);
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Resolved);
}

// ---- resolve: worker list and amounts ----

#[test]
fn duplicate_worker_fails() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    let a = Address::generate(&s.env);
    let b = Address::generate(&s.env);
    for ws in [
        vec![&s.env, a.clone(), a.clone()],
        vec![&s.env, a.clone(), b.clone(), a.clone()],
    ] {
        assert_eq!(
            s.client.try_resolve(&s.payer, &1, &ws),
            Err(Ok(ContractError::DuplicateWorker))
        );
    }
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Pending);
    assert_eq!(s.token.balance(&s.contract), AMOUNT);
}

#[test]
fn twenty_one_workers_fails() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    assert_eq!(
        s.client.try_resolve(&s.payer, &1, &workers(&s.env, 21)),
        Err(Ok(ContractError::TooManyWorkers))
    );
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Pending);
}

#[test]
fn exactly_twenty_workers_are_paid() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    let ws = workers(&s.env, 20);
    s.client.resolve(&s.payer, &1, &ws);
    for w in ws.iter() {
        assert_eq!(s.token.balance(&w), 100_000);
    }
    assert_eq!(s.token.balance(&s.platform), 500_000);
    assert_eq!(s.token.balance(&s.contract), 0);
}

#[test]
fn amount_one_makes_no_zero_value_transfers() {
    let s = setup();
    // One worker: the fee rounds to 0, so only the worker is paid.
    s.client.submit(&s.payer, &1, &1);
    let w = workers(&s.env, 1);
    s.client.resolve(&s.payer, &1, &w);
    assert_eq!(transfer_amounts(&s), [1]);
    assert_eq!(s.token.balance(&w.get(0).unwrap()), 1);
    assert_eq!(s.token.balance(&s.platform), 0);

    // Two workers: the share rounds to 0, so only the platform is paid.
    s.client.submit(&s.payer, &2, &1);
    s.client.resolve(&s.payer, &2, &workers(&s.env, 2));
    assert_eq!(transfer_amounts(&s), [1]);
    assert_eq!(s.token.balance(&s.platform), 1);
    assert_eq!(s.token.balance(&s.contract), 0);
}

#[test]
fn largest_possible_amount_can_be_resolved() {
    // `amount * 2000` would overflow here and make the question unresolvable.
    let s = setup_with_payer_balance(i128::MAX);
    s.client.submit(&s.payer, &1, &i128::MAX);
    let ws = workers(&s.env, 1);
    s.client.resolve(&s.payer, &1, &ws);
    let fee = i128::MAX / 5;
    assert_eq!(s.token.balance(&s.platform), fee);
    assert_eq!(s.token.balance(&ws.get(0).unwrap()), i128::MAX - fee);
    assert_eq!(s.token.balance(&s.contract), 0);
}

#[test]
fn unpayable_worker_leaves_the_question_pending_and_refundable() {
    let s = setup_with_payer_balance(AMOUNT);
    s.client.submit(&s.payer, &1, &AMOUNT);
    let ws = workers(&s.env, 2);
    let frozen = ws.get(1).unwrap();
    StellarAssetClient::new(&s.env, &s.token.address).set_authorized(&frozen, &false);

    assert!(s.client.try_resolve(&s.payer, &1, &ws).is_err());
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Pending);
    assert_eq!(s.token.balance(&ws.get(0).unwrap()), 0);
    assert_eq!(s.token.balance(&s.contract), AMOUNT);

    s.client.refund(&s.payer, &1);
    assert_eq!(s.token.balance(&s.payer), AMOUNT);
}

// ---- reclaim ----

#[test]
fn reclaim_opens_exactly_at_the_timeout() {
    let s = setup();
    advance(&s.env, 1_000);
    s.client.submit(&s.payer, &1, &AMOUNT);
    assert_eq!(s.client.get_question(&s.payer, &1).created_at, s.env.ledger().sequence());

    assert_eq!(
        s.client.try_reclaim(&s.payer, &1),
        Err(Ok(ContractError::TimeoutNotReached))
    );
    advance(&s.env, 719);
    assert_eq!(
        s.client.try_reclaim(&s.payer, &1),
        Err(Ok(ContractError::TimeoutNotReached))
    );
    assert_eq!(s.token.balance(&s.contract), AMOUNT);

    advance(&s.env, 1); // sequence == created_at + 720
    s.client.reclaim(&s.payer, &1);
    assert_eq!(s.client.get_question(&s.payer, &1).status, Status::Refunded);
    assert_eq!(s.token.balance(&s.payer), AMOUNT * 10);
}

#[test]
fn reclaim_after_the_timeout_needs_no_auth_and_pays_the_payer() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    advance(&s.env, 5_000);
    s.env.set_auths(&[]); // nobody signs
    s.client.reclaim(&s.payer, &1);
    assert_eq!(s.token.balance(&s.payer), AMOUNT * 10);
    assert_eq!(s.token.balance(&s.contract), 0);
    assert_eq!(s.token.balance(&s.platform), 0);
}

#[test]
fn reclaim_after_settlement_fails() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    s.client.submit(&s.payer, &2, &AMOUNT);
    s.client.submit(&s.payer, &3, &AMOUNT);
    s.client.submit(&s.payer, &4, &AMOUNT); // still pending: funds are there to steal
    s.client.resolve(&s.payer, &1, &workers(&s.env, 1));
    s.client.refund(&s.payer, &2);
    advance(&s.env, 720);
    s.client.reclaim(&s.payer, &3);
    for id in [1, 2, 3] {
        assert_eq!(
            s.client.try_reclaim(&s.payer, &id),
            Err(Ok(ContractError::QuestionNotPending))
        );
    }
    assert_eq!(s.token.balance(&s.contract), AMOUNT);
}

#[test]
fn admin_cannot_settle_after_reclaim() {
    let s = setup();
    s.client.submit(&s.payer, &1, &AMOUNT);
    advance(&s.env, 720);
    s.client.reclaim(&s.payer, &1);
    assert_eq!(
        s.client.try_resolve(&s.payer, &1, &workers(&s.env, 1)),
        Err(Ok(ContractError::QuestionNotPending))
    );
    assert_eq!(
        s.client.try_refund(&s.payer, &1),
        Err(Ok(ContractError::QuestionNotPending))
    );
}

#[test]
fn reclaim_unknown_question_fails() {
    let s = setup();
    assert_eq!(
        s.client.try_reclaim(&s.payer, &9),
        Err(Ok(ContractError::QuestionNotFound))
    );
}

// ---- TTL ----

#[test]
fn only_settlements_pay_the_contract_rent() {
    let s = setup();
    let ttl = || s.env.as_contract(&s.contract, || s.env.storage().instance().get_ttl());
    let nearly_expire = || {
        let left = ttl();
        advance(&s.env, left - 10);
        assert_eq!(ttl(), 10);
    };
    assert_eq!(ttl(), INSTANCE_TTL_EXTEND_TO); // set by the constructor

    // However low it is, a user's call never tops it up: that could cost whole XLM.
    nearly_expire();
    for id in 1..=3 {
        s.client.submit(&s.payer, &id, &AMOUNT);
    }
    assert_eq!(ttl(), 10);

    s.client.resolve(&s.payer, &1, &workers(&s.env, 1));
    assert_eq!(ttl(), INSTANCE_TTL_EXTEND_TO);

    nearly_expire();
    s.client.refund(&s.payer, &2);
    assert_eq!(ttl(), INSTANCE_TTL_EXTEND_TO);

    nearly_expire();
    s.client.reclaim(&s.payer, &3);
    assert_eq!(ttl(), 10);

    // Question entries are extended on write.
    let q = DataKey::Question(s.payer.clone(), 3);
    let q_ttl = s.env.as_contract(&s.contract, || s.env.storage().persistent().get_ttl(&q));
    assert_eq!(q_ttl, QUESTION_TTL_EXTEND_TO);
}

#[test]
fn a_busy_contract_pays_rent_in_small_daily_steps() {
    let s = setup();
    let ttl = || s.env.as_contract(&s.contract, || s.env.storage().instance().get_ttl());
    for id in 0..40 {
        s.client.submit(&s.payer, &id, &1);
        let before = ttl();
        s.client.refund(&s.payer, &id);
        assert!(ttl() - before <= 17_280 + 8_640, "one step prepaid too much rent");
        assert!(ttl() >= INSTANCE_TTL_THRESHOLD);
        advance(&s.env, 8_640); // two settlements a day
    }
}

// ---- events ----

#[test]
fn each_mutating_call_emits_one_event() {
    let s = setup();
    let env = &s.env;
    let expect = |name: Symbol, id: u64, data: Val| {
        assert_eq!(
            escrow_events(&s),
            vec![env, (s.contract.clone(), (name, &s.payer, id).into_val(env), data)]
        );
    };
    let amount_data = || map![env, (symbol_short!("amount"), AMOUNT)].into_val(env);

    for id in 1..=3 {
        s.client.submit(&s.payer, &id, &AMOUNT);
        expect(symbol_short!("submit"), id, amount_data());
    }

    let ws = workers(env, 3);
    s.client.resolve(&s.payer, &1, &ws);
    let resolved: Map<Symbol, Val> = map![
        env,
        (Symbol::new(env, "workers"), ws.into_val(env)),
        (Symbol::new(env, "share"), 666_666i128.into_val(env)),
        (Symbol::new(env, "platform_amount"), 500_002i128.into_val(env)),
    ];
    expect(symbol_short!("resolve"), 1, resolved.into_val(env));

    s.client.refund(&s.payer, &2);
    expect(symbol_short!("refund"), 2, amount_data());

    advance(env, 720);
    s.client.reclaim(&s.payer, &3);
    expect(symbol_short!("reclaim"), 3, amount_data());
}

// ---- payout property ----

/// Escrows `amount`, resolves it to `n` workers and checks the payout rules.
fn check_payout(s: &Setup, id: u64, amount: i128, n: u32) {
    let payer = Address::generate(&s.env);
    mint(s, &payer, amount);
    s.client.submit(&payer, &id, &amount);
    let platform_before = s.token.balance(&s.platform);
    let ws = workers(&s.env, n);
    s.client.resolve(&payer, &id, &ws);
    let transfers = transfer_amounts(s);

    let platform = s.token.balance(&s.platform) - platform_before;
    let share = s.token.balance(&ws.get(0).unwrap());
    let case = std::format!("amount={amount} n={n} platform={platform} share={share}");
    for w in ws.iter() {
        assert_eq!(s.token.balance(&w), share, "uneven share: {case}");
    }
    assert_eq!(platform + n as i128 * share, amount, "not conserved: {case}");
    assert_eq!(s.token.balance(&s.contract), 0, "left in escrow: {case}");
    // The fee is computed here the long way, independently of the contract.
    let dust = platform - amount * 2_000 / 10_000;
    assert!((0..n as i128).contains(&dust), "wrong fee or dust {dust}: {case}");
    assert!(transfers.iter().all(|t| *t > 0), "zero-value transfer: {case}");
}

#[test]
fn payouts_always_add_up_to_the_escrowed_amount() {
    let mut cases = std::vec::Vec::new();
    for n in 1..=MAX_WORKERS {
        // Small amounts, where rounding matters most, and the largest one.
        cases.extend([1, 4, 5, 26].map(|amount| (amount, n)));
        cases.push((i64::MAX as i128, n));
    }
    // Pseudo-random amounts across every magnitude in 1..=i64::MAX. The seed is
    // fixed (splitmix64), so a failure always reproduces.
    let mut seed: u64 = 0x5EED;
    let mut next = || {
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    for _ in 0..100 {
        let amount = (next() >> (1 + next() % 63)).max(1) as i128;
        cases.push((amount, 1 + (next() % MAX_WORKERS as u64) as u32));
    }
    // The test host slows down as its ledger grows, so use a fresh one per batch.
    for batch in cases.chunks(4) {
        let s = setup();
        s.env.cost_estimate().budget().reset_unlimited();
        for (id, (amount, n)) in batch.iter().enumerate() {
            check_payout(&s, id as u64, *amount, *n);
        }
    }
}
