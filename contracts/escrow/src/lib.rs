#![no_std]
//! # Trellis Escrow
//!
//! A depositor locks tokens in the contract for a recipient. An arbiter decides
//! whether the funds are released to the recipient or refunded to the depositor.
//! If the arbiter never acts, the depositor can reclaim the funds after the deadline.
//!
//! Set `arbiter == depositor` for the simple "client approves the work" case.
//!
//! WARNING: unaudited. Testnet use only.

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, token, Address, Env};

/// Approximate ledgers per day (about 5 seconds per ledger).
const DAY_IN_LEDGERS: u32 = 17_280;
const TTL_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
const TTL_EXTEND_TO: u32 = 60 * DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Funded,
    Released,
    Refunded,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EscrowData {
    pub depositor: Address,
    pub recipient: Address,
    pub arbiter: Address,
    pub token: Address,
    pub amount: i128,
    /// Unix timestamp (seconds). After this, the depositor may reclaim funds.
    pub deadline: u64,
    pub status: Status,
}

#[contracttype]
enum DataKey {
    Counter,
    Escrow(u32),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    InvalidAmount = 1,
    InvalidDeadline = 2,
    NotFound = 3,
    NotFunded = 4,
    DeadlineNotReached = 5,
}

#[contract]
pub struct EscrowContract;

#[contractimpl]
impl EscrowContract {
    /// Lock `amount` of `token` from `depositor`. Returns the new escrow id.
    pub fn create(
        env: Env,
        depositor: Address,
        recipient: Address,
        arbiter: Address,
        token: Address,
        amount: i128,
        deadline: u64,
    ) -> Result<u32, Error> {
        depositor.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if deadline <= env.ledger().timestamp() {
            return Err(Error::InvalidDeadline);
        }

        token::Client::new(&env, &token).transfer(
            &depositor,
            env.current_contract_address(),
            &amount,
        );

        let id: u32 = env
            .storage()
            .instance()
            .get(&DataKey::Counter)
            .unwrap_or(0u32)
            + 1;
        env.storage().instance().set(&DataKey::Counter, &id);
        env.storage()
            .instance()
            .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);

        let escrow = EscrowData {
            depositor,
            recipient,
            arbiter,
            token,
            amount,
            deadline,
            status: Status::Funded,
        };
        save(&env, id, &escrow);
        Ok(id)
    }

    /// Arbiter approves: funds go to the recipient.
    pub fn release(env: Env, id: u32) -> Result<(), Error> {
        let mut escrow = load(&env, id)?;
        escrow.arbiter.require_auth();
        ensure_funded(&escrow)?;

        escrow.status = Status::Released;
        save(&env, id, &escrow);
        pay(&env, &escrow, &escrow.recipient);
        Ok(())
    }

    /// Arbiter rejects: funds go back to the depositor, at any time.
    pub fn refund(env: Env, id: u32) -> Result<(), Error> {
        let mut escrow = load(&env, id)?;
        escrow.arbiter.require_auth();
        ensure_funded(&escrow)?;

        escrow.status = Status::Refunded;
        save(&env, id, &escrow);
        pay(&env, &escrow, &escrow.depositor);
        Ok(())
    }

    /// Depositor reclaims funds once the deadline has passed.
    pub fn reclaim(env: Env, id: u32) -> Result<(), Error> {
        let mut escrow = load(&env, id)?;
        escrow.depositor.require_auth();
        ensure_funded(&escrow)?;
        if env.ledger().timestamp() < escrow.deadline {
            return Err(Error::DeadlineNotReached);
        }

        escrow.status = Status::Refunded;
        save(&env, id, &escrow);
        pay(&env, &escrow, &escrow.depositor);
        Ok(())
    }

    /// Read an escrow by id.
    pub fn get(env: Env, id: u32) -> Result<EscrowData, Error> {
        load(&env, id)
    }
}

fn load(env: &Env, id: u32) -> Result<EscrowData, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Escrow(id))
        .ok_or(Error::NotFound)
}

fn save(env: &Env, id: u32, escrow: &EscrowData) {
    let key = DataKey::Escrow(id);
    env.storage().persistent().set(&key, escrow);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn ensure_funded(escrow: &EscrowData) -> Result<(), Error> {
    if escrow.status != Status::Funded {
        return Err(Error::NotFunded);
    }
    Ok(())
}

fn pay(env: &Env, escrow: &EscrowData, to: &Address) {
    token::Client::new(env, &escrow.token).transfer(
        &env.current_contract_address(),
        to,
        &escrow.amount,
    );
}

#[cfg(test)]
mod test;
