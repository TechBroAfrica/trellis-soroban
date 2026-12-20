#![no_std]
#![allow(clippy::too_many_arguments)]
//! # Trellis Vesting
//!
//! A funder locks tokens that unlock gradually for a beneficiary.
//!
//! - Nothing unlocks before `start + cliff_duration`.
//! - From the cliff on, tokens are released linearly: the vested share is
//!   `total * (now - start) / duration`, reaching 100% at `start + duration`.
//! - The beneficiary calls `claim` whenever they want to withdraw what has vested.
//!
//! With `cliff_duration = 0` this is plain linear vesting.
//!
//! WARNING: unaudited. Testnet use only.

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, token, Address, Env};

/// Approximate ledgers per day (about 5 seconds per ledger).
const DAY_IN_LEDGERS: u32 = 17_280;
const TTL_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
const TTL_EXTEND_TO: u32 = 60 * DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Schedule {
    pub funder: Address,
    pub beneficiary: Address,
    pub token: Address,
    pub total: i128,
    pub claimed: i128,
    /// Unix timestamp (seconds) when vesting begins.
    pub start: u64,
    /// Unix timestamp before which nothing can be claimed.
    pub cliff: u64,
    /// Unix timestamp when everything is vested.
    pub end: u64,
}

#[contracttype]
enum DataKey {
    Counter,
    Schedule(u32),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    InvalidAmount = 1,
    InvalidDuration = 2,
    InvalidCliff = 3,
    NotFound = 4,
    NothingToClaim = 5,
    Overflow = 6,
}

#[contract]
pub struct VestingContract;

#[contractimpl]
impl VestingContract {
    /// Lock `amount` of `token` from `funder` for `beneficiary`.
    /// Returns the new schedule id.
    pub fn create(
        env: Env,
        funder: Address,
        beneficiary: Address,
        token: Address,
        amount: i128,
        start: u64,
        cliff_duration: u64,
        duration: u64,
    ) -> Result<u32, Error> {
        funder.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if duration == 0 {
            return Err(Error::InvalidDuration);
        }
        if cliff_duration > duration {
            return Err(Error::InvalidCliff);
        }
        let cliff = start.checked_add(cliff_duration).ok_or(Error::Overflow)?;
        let end = start.checked_add(duration).ok_or(Error::Overflow)?;

        token::Client::new(&env, &token).transfer(&funder, env.current_contract_address(), &amount);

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

        let schedule = Schedule {
            funder,
            beneficiary,
            token,
            total: amount,
            claimed: 0,
            start,
            cliff,
            end,
        };
        save(&env, id, &schedule);
        Ok(id)
    }

    /// Beneficiary withdraws everything that has vested and not yet been claimed.
    /// Returns the amount paid out.
    pub fn claim(env: Env, id: u32) -> Result<i128, Error> {
        let mut schedule = load(&env, id)?;
        schedule.beneficiary.require_auth();

        let amount = claimable_amount(&env, &schedule)?;
        if amount == 0 {
            return Err(Error::NothingToClaim);
        }

        schedule.claimed += amount;
        save(&env, id, &schedule);
        token::Client::new(&env, &schedule.token).transfer(
            &env.current_contract_address(),
            &schedule.beneficiary,
            &amount,
        );
        Ok(amount)
    }

    /// How much the beneficiary could claim right now.
    pub fn claimable(env: Env, id: u32) -> Result<i128, Error> {
        let schedule = load(&env, id)?;
        claimable_amount(&env, &schedule)
    }

    /// Read a schedule by id.
    pub fn get(env: Env, id: u32) -> Result<Schedule, Error> {
        load(&env, id)
    }

    /// Anyone can call this to keep a long-running schedule from expiring.
    pub fn extend_ttl(env: Env, id: u32) -> Result<(), Error> {
        let schedule = load(&env, id)?;
        save(&env, id, &schedule);
        env.storage()
            .instance()
            .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
        Ok(())
    }
}

fn load(env: &Env, id: u32) -> Result<Schedule, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Schedule(id))
        .ok_or(Error::NotFound)
}

fn save(env: &Env, id: u32, schedule: &Schedule) {
    let key = DataKey::Schedule(id);
    env.storage().persistent().set(&key, schedule);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

/// Total vested at `now`, before subtracting what was already claimed.
fn vested_amount(schedule: &Schedule, now: u64) -> Result<i128, Error> {
    if now < schedule.cliff {
        return Ok(0);
    }
    if now >= schedule.end {
        return Ok(schedule.total);
    }
    let elapsed = (now - schedule.start) as i128;
    let duration = (schedule.end - schedule.start) as i128;
    let vested = schedule.total.checked_mul(elapsed).ok_or(Error::Overflow)? / duration;
    Ok(vested)
}

fn claimable_amount(env: &Env, schedule: &Schedule) -> Result<i128, Error> {
    let vested = vested_amount(schedule, env.ledger().timestamp())?;
    Ok(vested - schedule.claimed)
}

#[cfg(test)]
mod test;
