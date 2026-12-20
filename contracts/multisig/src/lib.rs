#![no_std]
//! # Trellis Multisig
//!
//! A shared treasury controlled by N signers, where M of them must approve
//! each payment.
//!
//! 1. Anyone sends tokens to the contract's address.
//! 2. A signer calls `propose` to suggest a payment. This counts as their approval.
//! 3. Other signers call `approve`.
//! 4. Once M approvals exist, anyone can call `execute` and the payment is sent.
//!
//! The signers and the threshold are fixed when the contract is deployed.
//!
//! WARNING: unaudited. Testnet use only.

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, token, Address, Env, Vec};

/// Approximate ledgers per day (about 5 seconds per ledger).
const DAY_IN_LEDGERS: u32 = 17_280;
const TTL_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
const TTL_EXTEND_TO: u32 = 60 * DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Proposal {
    pub token: Address,
    pub to: Address,
    pub amount: i128,
    pub approvals: Vec<Address>,
    pub executed: bool,
}

#[contracttype]
enum DataKey {
    Signers,
    Threshold,
    Counter,
    Proposal(u32),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    InvalidThreshold = 1,
    DuplicateSigner = 2,
    NotASigner = 3,
    InvalidAmount = 4,
    NotFound = 5,
    AlreadyExecuted = 6,
    AlreadyApproved = 7,
    ThresholdNotMet = 8,
}

#[contract]
pub struct MultisigContract;

#[contractimpl]
impl MultisigContract {
    /// Runs once at deployment. `threshold` approvals out of `signers` are needed per payment.
    pub fn __constructor(env: Env, signers: Vec<Address>, threshold: u32) -> Result<(), Error> {
        if threshold == 0 || threshold > signers.len() {
            return Err(Error::InvalidThreshold);
        }
        let mut seen: Vec<Address> = Vec::new(&env);
        for signer in signers.iter() {
            if seen.contains(&signer) {
                return Err(Error::DuplicateSigner);
            }
            seen.push_back(signer);
        }
        env.storage().instance().set(&DataKey::Signers, &signers);
        env.storage()
            .instance()
            .set(&DataKey::Threshold, &threshold);
        Ok(())
    }

    /// A signer proposes a payment. Their own approval is recorded automatically.
    /// Returns the proposal id.
    pub fn propose(
        env: Env,
        proposer: Address,
        token: Address,
        to: Address,
        amount: i128,
    ) -> Result<u32, Error> {
        proposer.require_auth();
        ensure_signer(&env, &proposer)?;
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        let id: u32 = env
            .storage()
            .instance()
            .get(&DataKey::Counter)
            .unwrap_or(0u32)
            + 1;
        env.storage().instance().set(&DataKey::Counter, &id);
        bump_instance(&env);

        let mut approvals: Vec<Address> = Vec::new(&env);
        approvals.push_back(proposer);
        let proposal = Proposal {
            token,
            to,
            amount,
            approvals,
            executed: false,
        };
        save(&env, id, &proposal);
        Ok(id)
    }

    /// A signer approves an existing proposal.
    pub fn approve(env: Env, signer: Address, id: u32) -> Result<(), Error> {
        signer.require_auth();
        ensure_signer(&env, &signer)?;
        let mut proposal = load(&env, id)?;
        if proposal.executed {
            return Err(Error::AlreadyExecuted);
        }
        if proposal.approvals.contains(&signer) {
            return Err(Error::AlreadyApproved);
        }
        proposal.approvals.push_back(signer);
        save(&env, id, &proposal);
        bump_instance(&env);
        Ok(())
    }

    /// Sends the payment once enough signers have approved. Anyone can call this.
    pub fn execute(env: Env, id: u32) -> Result<(), Error> {
        let mut proposal = load(&env, id)?;
        if proposal.executed {
            return Err(Error::AlreadyExecuted);
        }
        let threshold: u32 = env
            .storage()
            .instance()
            .get(&DataKey::Threshold)
            .ok_or(Error::InvalidThreshold)?;
        if proposal.approvals.len() < threshold {
            return Err(Error::ThresholdNotMet);
        }

        proposal.executed = true;
        save(&env, id, &proposal);
        token::Client::new(&env, &proposal.token).transfer(
            &env.current_contract_address(),
            &proposal.to,
            &proposal.amount,
        );
        Ok(())
    }

    /// Read a proposal by id.
    pub fn get_proposal(env: Env, id: u32) -> Result<Proposal, Error> {
        load(&env, id)
    }

    /// The list of signers.
    pub fn signers(env: Env) -> Vec<Address> {
        env.storage()
            .instance()
            .get(&DataKey::Signers)
            .unwrap_or(Vec::new(&env))
    }

    /// How many approvals each payment needs.
    pub fn threshold(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::Threshold)
            .unwrap_or(0)
    }
}

fn ensure_signer(env: &Env, who: &Address) -> Result<(), Error> {
    let signers: Vec<Address> = env
        .storage()
        .instance()
        .get(&DataKey::Signers)
        .unwrap_or(Vec::new(env));
    if !signers.contains(who) {
        return Err(Error::NotASigner);
    }
    Ok(())
}

fn load(env: &Env, id: u32) -> Result<Proposal, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Proposal(id))
        .ok_or(Error::NotFound)
}

fn save(env: &Env, id: u32, proposal: &Proposal) {
    let key = DataKey::Proposal(id);
    env.storage().persistent().set(&key, proposal);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

#[cfg(test)]
mod test;
