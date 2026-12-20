#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::token::{StellarAssetClient, TokenClient};
use soroban_sdk::vec;

struct Setup<'a> {
    env: Env,
    client: MultisigContractClient<'a>,
    token: TokenClient<'a>,
    alice: Address,
    bob: Address,
    carol: Address,
    recipient: Address,
}

/// A 2-of-3 treasury holding 1,000 tokens.
fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let carol = Address::generate(&env);
    let signers = vec![&env, alice.clone(), bob.clone(), carol.clone()];

    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin);
    let token_addr = sac.address();

    let contract_id = env.register(MultisigContract, (signers, 2u32));
    StellarAssetClient::new(&env, &token_addr).mint(&contract_id, &1_000);

    Setup {
        client: MultisigContractClient::new(&env, &contract_id),
        token: TokenClient::new(&env, &token_addr),
        recipient: Address::generate(&env),
        alice,
        bob,
        carol,
        env,
    }
}

fn propose(s: &Setup, amount: i128) -> u32 {
    s.client
        .propose(&s.alice, &s.token.address, &s.recipient, &amount)
}

#[test]
fn constructor_stores_signers_and_threshold() {
    let s = setup();
    assert_eq!(s.client.threshold(), 2);
    assert_eq!(s.client.signers().len(), 3);
}

#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn constructor_rejects_zero_threshold() {
    let env = Env::default();
    let signers = vec![&env, Address::generate(&env)];
    env.register(MultisigContract, (signers, 0u32));
}

#[test]
#[should_panic(expected = "Error(Contract, #1)")]
fn constructor_rejects_threshold_above_signer_count() {
    let env = Env::default();
    let signers = vec![&env, Address::generate(&env), Address::generate(&env)];
    env.register(MultisigContract, (signers, 3u32));
}

#[test]
#[should_panic(expected = "Error(Contract, #2)")]
fn constructor_rejects_duplicate_signers() {
    let env = Env::default();
    let a = Address::generate(&env);
    let signers = vec![&env, a.clone(), a];
    env.register(MultisigContract, (signers, 1u32));
}

#[test]
fn propose_counts_as_first_approval() {
    let s = setup();
    let id = propose(&s, 300);
    let p = s.client.get_proposal(&id);
    assert_eq!(p.approvals.len(), 1);
    assert!(!p.executed);
}

#[test]
fn two_of_three_flow_pays_recipient() {
    let s = setup();
    let id = propose(&s, 300);
    s.client.approve(&s.bob, &id);
    s.client.execute(&id);
    assert_eq!(s.token.balance(&s.recipient), 300);
    assert_eq!(s.token.balance(&s.client.address), 700);
    assert!(s.client.get_proposal(&id).executed);
}

#[test]
fn execute_before_threshold_fails() {
    let s = setup();
    let id = propose(&s, 300);
    assert_eq!(s.client.try_execute(&id), Err(Ok(Error::ThresholdNotMet)));
    assert_eq!(s.token.balance(&s.recipient), 0);
}

#[test]
fn same_signer_cannot_approve_twice() {
    let s = setup();
    let id = propose(&s, 300);
    assert_eq!(
        s.client.try_approve(&s.alice, &id),
        Err(Ok(Error::AlreadyApproved))
    );
    s.client.approve(&s.bob, &id);
    assert_eq!(
        s.client.try_approve(&s.bob, &id),
        Err(Ok(Error::AlreadyApproved))
    );
}

#[test]
fn cannot_execute_twice() {
    let s = setup();
    let id = propose(&s, 300);
    s.client.approve(&s.carol, &id);
    s.client.execute(&id);
    assert_eq!(s.client.try_execute(&id), Err(Ok(Error::AlreadyExecuted)));
    assert_eq!(
        s.client.try_approve(&s.bob, &id),
        Err(Ok(Error::AlreadyExecuted))
    );
}

#[test]
fn non_signer_cannot_propose_or_approve() {
    let s = setup();
    let outsider = Address::generate(&s.env);
    assert_eq!(
        s.client
            .try_propose(&outsider, &s.token.address, &s.recipient, &100),
        Err(Ok(Error::NotASigner))
    );
    let id = propose(&s, 300);
    assert_eq!(
        s.client.try_approve(&outsider, &id),
        Err(Ok(Error::NotASigner))
    );
}

#[test]
fn rejects_zero_amount() {
    let s = setup();
    assert_eq!(
        s.client
            .try_propose(&s.alice, &s.token.address, &s.recipient, &0),
        Err(Ok(Error::InvalidAmount))
    );
}

#[test]
fn unknown_id_is_not_found() {
    let s = setup();
    assert_eq!(s.client.try_get_proposal(&99), Err(Ok(Error::NotFound)));
    assert_eq!(s.client.try_execute(&99), Err(Ok(Error::NotFound)));
}

#[test]
fn proposal_ids_increment() {
    let s = setup();
    assert_eq!(propose(&s, 100), 1);
    assert_eq!(propose(&s, 100), 2);
}
