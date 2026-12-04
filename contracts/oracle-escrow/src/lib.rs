#![no_std]
//! oracle-escrow: custodies USDC per question. Only the admin (platform key) can
//! settle, and every question moves Pending -> Resolved | Refunded exactly once.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, token, Address, Env, Vec,
};

const PLATFORM_FEE_BPS: i128 = 2000; // 20%
const BPS_DENOM: i128 = 10_000;
const TTL_THRESHOLD: u32 = 100_000;
const TTL_EXTEND_TO: u32 = 500_000;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,
    Token,
    Platform,
    Question(u64),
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

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ContractError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    InvalidAmount = 3,
    QuestionAlreadyExists = 4,
    QuestionNotFound = 5,
    QuestionNotPending = 6,
    NoWorkers = 7,
}

#[contract]
pub struct OracleEscrow;

fn require_admin(env: &Env) -> Result<(), ContractError> {
    let admin: Address = env
        .storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(ContractError::NotInitialized)?;
    admin.require_auth();
    Ok(())
}

fn token_client(env: &Env) -> token::Client<'_> {
    let token: Address = env.storage().instance().get(&DataKey::Token).unwrap();
    token::Client::new(env, &token)
}

fn load_pending(env: &Env, question_id: u64) -> Result<Question, ContractError> {
    let q: Question = env
        .storage()
        .persistent()
        .get(&DataKey::Question(question_id))
        .ok_or(ContractError::QuestionNotFound)?;
    if q.status != Status::Pending {
        return Err(ContractError::QuestionNotPending);
    }
    Ok(q)
}

fn save(env: &Env, question_id: u64, q: &Question) {
    let key = DataKey::Question(question_id);
    env.storage().persistent().set(&key, q);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

#[contractimpl]
impl OracleEscrow {
    pub fn initialize(
        env: Env,
        admin: Address,
        token: Address,
        platform: Address,
    ) -> Result<(), ContractError> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(ContractError::AlreadyInitialized);
        }
        admin.require_auth();
        let s = env.storage().instance();
        s.set(&DataKey::Admin, &admin);
        s.set(&DataKey::Token, &token);
        s.set(&DataKey::Platform, &platform);
        Ok(())
    }

    pub fn submit(
        env: Env,
        payer: Address,
        question_id: u64,
        amount: i128,
    ) -> Result<(), ContractError> {
        payer.require_auth();
        if !env.storage().instance().has(&DataKey::Admin) {
            return Err(ContractError::NotInitialized);
        }
        if amount <= 0 {
            return Err(ContractError::InvalidAmount);
        }
        if env
            .storage()
            .persistent()
            .has(&DataKey::Question(question_id))
        {
            return Err(ContractError::QuestionAlreadyExists);
        }
        token_client(&env).transfer(&payer, &env.current_contract_address(), &amount);
        let q = Question {
            payer,
            amount,
            status: Status::Pending,
            created_at: env.ledger().sequence(),
        };
        save(&env, question_id, &q);
        Ok(())
    }

    pub fn resolve(env: Env, question_id: u64, workers: Vec<Address>) -> Result<(), ContractError> {
        require_admin(&env)?;
        let mut q = load_pending(&env, question_id)?;
        let n = workers.len() as i128;
        if n == 0 {
            return Err(ContractError::NoWorkers);
        }
        let fee = q.amount * PLATFORM_FEE_BPS / BPS_DENOM;
        let pool = q.amount - fee;
        let share = pool / n;
        let dust = pool - share * n;

        // Effects before interactions.
        q.status = Status::Resolved;
        save(&env, question_id, &q);

        let tok = token_client(&env);
        let me = env.current_contract_address();
        let platform: Address = env.storage().instance().get(&DataKey::Platform).unwrap();
        tok.transfer(&me, &platform, &(fee + dust));
        if share > 0 {
            for w in workers.iter() {
                tok.transfer(&me, &w, &share);
            }
        }
        Ok(())
    }

    pub fn refund(env: Env, question_id: u64) -> Result<(), ContractError> {
        require_admin(&env)?;
        let mut q = load_pending(&env, question_id)?;
        q.status = Status::Refunded;
        save(&env, question_id, &q);
        token_client(&env).transfer(&env.current_contract_address(), &q.payer, &q.amount);
        Ok(())
    }

    pub fn get_question(env: Env, question_id: u64) -> Result<Question, ContractError> {
        env.storage()
            .persistent()
            .get(&DataKey::Question(question_id))
            .ok_or(ContractError::QuestionNotFound)
    }
}

#[cfg(test)]
mod test;
