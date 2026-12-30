#![no_std]
//! oracle-escrow: custodies USDC per question, keyed by (payer, question_id).
//! Every question moves Pending -> Resolved | Refunded exactly once. The admin
//! (platform key) settles; if it never does, anyone can trigger a full refund to
//! the payer after `REFUND_TIMEOUT_LEDGERS`. The contract is immutable: there is
//! deliberately no upgrade entry point.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, Env, Vec,
};

/// The platform fee is 1/5 (20%) of the amount, rounded down. Dividing directly,
/// rather than multiplying by basis points first, cannot overflow for any amount.
const PLATFORM_FEE_DIVISOR: i128 = 5;
/// Upper bound on workers paid by one `resolve`, so it fits in one transaction.
const MAX_WORKERS: u32 = 20;
/// Ledgers after `submit` before `reclaim` opens (about 1 hour at 5s per ledger).
const REFUND_TIMEOUT_LEDGERS: u32 = 720;
/// Lifetime of a question entry, prepaid by its `submit` (a few hundred bytes).
const QUESTION_TTL_THRESHOLD: u32 = 100_000;
const QUESTION_TTL_EXTEND_TO: u32 = 500_000;
/// Lifetime of the instance and the contract code. Rent for the code is by far the
/// biggest cost here, so only the deployer and the admin's settlements ever pay it, in
/// steps of about one day: a payer must never be charged weeks of contract rent.
const INSTANCE_TTL_THRESHOLD: u32 = 240_000; // about 2 weeks at 5s per ledger
const INSTANCE_TTL_EXTEND_TO: u32 = INSTANCE_TTL_THRESHOLD + 17_280; // plus 1 day

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Token,
    Platform,
    Question(Address, u64),
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Pending,
    Resolved,
    Refunded,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    pub payer: Address,
    pub amount: i128,
    pub status: Status,
    pub created_at: u32,
}

/// Append only: never renumber or reuse a code. 1 (AlreadyInitialized) and
/// 2 (NotInitialized) belonged to v0.1's `initialize` and are retired.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ContractError {
    InvalidAmount = 3,
    QuestionAlreadyExists = 4,
    QuestionNotFound = 5,
    QuestionNotPending = 6,
    NoWorkers = 7,
    DuplicateWorker = 8,
    TooManyWorkers = 9,
    TimeoutNotReached = 10,
}

#[contractevent(topics = ["submit"])]
pub struct SubmitEvent {
    #[topic]
    pub payer: Address,
    #[topic]
    pub question_id: u64,
    pub amount: i128,
}

#[contractevent(topics = ["resolve"])]
pub struct ResolveEvent {
    #[topic]
    pub payer: Address,
    #[topic]
    pub question_id: u64,
    pub workers: Vec<Address>,
    /// Paid to each worker.
    pub share: i128,
    /// Fee plus rounding dust, paid to the platform.
    pub platform_amount: i128,
}

#[contractevent(topics = ["refund"])]
pub struct RefundEvent {
    #[topic]
    pub payer: Address,
    #[topic]
    pub question_id: u64,
    pub amount: i128,
}

#[contractevent(topics = ["reclaim"])]
pub struct ReclaimEvent {
    #[topic]
    pub payer: Address,
    #[topic]
    pub question_id: u64,
    pub amount: i128,
}

#[contract]
pub struct OracleEscrow;

/// Reads an address the constructor always sets.
fn config(env: &Env, key: DataKey) -> Address {
    env.storage().instance().get(&key).unwrap()
}

/// Keeps the instance (config) and the contract code alive. Not for calls that users pay for.
fn extend_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND_TO);
}

fn load(env: &Env, payer: &Address, question_id: u64) -> Result<Question, ContractError> {
    env.storage()
        .persistent()
        .get(&DataKey::Question(payer.clone(), question_id))
        .ok_or(ContractError::QuestionNotFound)
}

fn load_pending(env: &Env, payer: &Address, question_id: u64) -> Result<Question, ContractError> {
    let q = load(env, payer, question_id)?;
    if q.status != Status::Pending {
        return Err(ContractError::QuestionNotPending);
    }
    Ok(q)
}

fn save(env: &Env, question_id: u64, q: &Question) {
    let key = DataKey::Question(q.payer.clone(), question_id);
    env.storage().persistent().set(&key, q);
    env.storage()
        .persistent()
        .extend_ttl(&key, QUESTION_TTL_THRESHOLD, QUESTION_TTL_EXTEND_TO);
}

/// Transfers out of escrow. Skips zero amounts, which some tokens reject.
fn pay(env: &Env, tok: &token::Client, to: &Address, amount: i128) {
    if amount > 0 {
        tok.transfer(&env.current_contract_address(), to, &amount);
    }
}

/// Marks a pending question refunded and returns the full amount to its payer.
fn refund_payer(env: &Env, question_id: u64, mut q: Question) {
    q.status = Status::Refunded;
    save(env, question_id, &q);
    let tok = token::Client::new(env, &config(env, DataKey::Token));
    pay(env, &tok, &q.payer, q.amount);
}

#[contractimpl]
impl OracleEscrow {
    /// Runs once, atomically with deployment, so setup cannot be front-run.
    pub fn __constructor(env: Env, admin: Address, token: Address, platform: Address) {
        let s = env.storage().instance();
        s.set(&DataKey::Admin, &admin);
        s.set(&DataKey::Token, &token);
        s.set(&DataKey::Platform, &platform);
        extend_instance(&env);
    }

    /// Locks `amount` from `payer` in escrow.
    pub fn submit(
        env: Env,
        payer: Address,
        question_id: u64,
        amount: i128,
    ) -> Result<(), ContractError> {
        payer.require_auth();
        if amount <= 0 {
            return Err(ContractError::InvalidAmount);
        }
        if load(&env, &payer, question_id).is_ok() {
            return Err(ContractError::QuestionAlreadyExists);
        }
        let q = Question {
            payer: payer.clone(),
            amount,
            status: Status::Pending,
            created_at: env.ledger().sequence(),
        };
        // Effects before interactions.
        save(&env, question_id, &q);
        token::Client::new(&env, &config(&env, DataKey::Token)).transfer(
            &payer,
            &env.current_contract_address(),
            &amount,
        );
        SubmitEvent { payer, question_id, amount }.publish(&env);
        Ok(())
    }

    /// Pays 80% evenly across `workers` (1 to 20, no duplicates); the 20% fee and
    /// any rounding dust go to the platform. Admin only.
    pub fn resolve(
        env: Env,
        payer: Address,
        question_id: u64,
        workers: Vec<Address>,
    ) -> Result<(), ContractError> {
        config(&env, DataKey::Admin).require_auth();
        extend_instance(&env);
        let mut q = load_pending(&env, &payer, question_id)?;
        if workers.is_empty() {
            return Err(ContractError::NoWorkers);
        }
        if workers.len() > MAX_WORKERS {
            return Err(ContractError::TooManyWorkers);
        }
        for (i, w) in workers.iter().enumerate() {
            if workers.first_index_of(&w) != Some(i as u32) {
                return Err(ContractError::DuplicateWorker);
            }
        }

        let n = workers.len() as i128;
        let fee = q.amount / PLATFORM_FEE_DIVISOR;
        let share = (q.amount - fee) / n;
        let platform_amount = q.amount - share * n; // fee + dust

        // Effects before interactions.
        q.status = Status::Resolved;
        save(&env, question_id, &q);

        let tok = token::Client::new(&env, &config(&env, DataKey::Token));
        pay(&env, &tok, &config(&env, DataKey::Platform), platform_amount);
        for w in workers.iter() {
            pay(&env, &tok, &w, share);
        }
        ResolveEvent { payer, question_id, workers, share, platform_amount }.publish(&env);
        Ok(())
    }

    /// Returns the full amount to the payer. Admin only.
    pub fn refund(env: Env, payer: Address, question_id: u64) -> Result<(), ContractError> {
        config(&env, DataKey::Admin).require_auth();
        extend_instance(&env);
        let q = load_pending(&env, &payer, question_id)?;
        let amount = q.amount;
        refund_payer(&env, question_id, q);
        RefundEvent { payer, question_id, amount }.publish(&env);
        Ok(())
    }

    /// Returns the full amount to the payer once the question has been pending for
    /// `REFUND_TIMEOUT_LEDGERS`. Anyone can call it; the money only goes to the payer.
    pub fn reclaim(env: Env, payer: Address, question_id: u64) -> Result<(), ContractError> {
        let q = load_pending(&env, &payer, question_id)?;
        if env.ledger().sequence() < q.created_at.saturating_add(REFUND_TIMEOUT_LEDGERS) {
            return Err(ContractError::TimeoutNotReached);
        }
        let amount = q.amount;
        refund_payer(&env, question_id, q);
        ReclaimEvent { payer, question_id, amount }.publish(&env);
        Ok(())
    }

    pub fn get_question(
        env: Env,
        payer: Address,
        question_id: u64,
    ) -> Result<Question, ContractError> {
        load(&env, &payer, question_id)
    }
}

#[cfg(test)]
mod test;
