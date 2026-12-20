#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::token::{StellarAssetClient, TokenClient};

struct Setup<'a> {
    env: Env,
    client: VestingContractClient<'a>,
    token: TokenClient<'a>,
    funder: Address,
    beneficiary: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin);
    let token_addr = sac.address();
    let funder = Address::generate(&env);
    StellarAssetClient::new(&env, &token_addr).mint(&funder, &10_000);

    let contract_id = env.register(VestingContract, ());
    Setup {
        client: VestingContractClient::new(&env, &contract_id),
        token: TokenClient::new(&env, &token_addr),
        beneficiary: Address::generate(&env),
        funder,
        env,
    }
}

fn set_time(s: &Setup, t: u64) {
    s.env.ledger().with_mut(|l| l.timestamp = t);
}

/// Creates a schedule starting at t=1000.
fn create(s: &Setup, amount: i128, cliff_duration: u64, duration: u64) -> u32 {
    s.client.create(
        &s.funder,
        &s.beneficiary,
        &s.token.address,
        &amount,
        &1_000,
        &cliff_duration,
        &duration,
    )
}

#[test]
fn create_locks_funds_in_contract() {
    let s = setup();
    let id = create(&s, 1_000, 0, 1_000);
    assert_eq!(id, 1);
    assert_eq!(s.token.balance(&s.funder), 9_000);
    assert_eq!(s.token.balance(&s.client.address), 1_000);
    assert_eq!(s.client.get(&id).claimed, 0);
}

#[test]
fn linear_vesting_halfway() {
    let s = setup();
    let id = create(&s, 1_000, 0, 1_000);
    set_time(&s, 1_500);
    assert_eq!(s.client.claimable(&id), 500);
    assert_eq!(s.client.claim(&id), 500);
    assert_eq!(s.token.balance(&s.beneficiary), 500);
}

#[test]
fn nothing_vests_before_cliff() {
    let s = setup();
    let id = create(&s, 1_000, 500, 1_000);
    set_time(&s, 1_499);
    assert_eq!(s.client.claimable(&id), 0);
    assert_eq!(s.client.try_claim(&id), Err(Ok(Error::NothingToClaim)));
}

#[test]
fn cliff_unlocks_accrued_share_at_once() {
    let s = setup();
    let id = create(&s, 1_000, 500, 1_000);
    set_time(&s, 1_500);
    assert_eq!(s.client.claim(&id), 500);
}

#[test]
fn full_amount_after_end() {
    let s = setup();
    let id = create(&s, 1_000, 0, 1_000);
    set_time(&s, 5_000);
    assert_eq!(s.client.claim(&id), 1_000);
    assert_eq!(s.token.balance(&s.client.address), 0);
    assert_eq!(s.client.try_claim(&id), Err(Ok(Error::NothingToClaim)));
}

#[test]
fn partial_claims_add_up() {
    let s = setup();
    let id = create(&s, 1_000, 0, 1_000);
    set_time(&s, 1_250);
    assert_eq!(s.client.claim(&id), 250);
    set_time(&s, 1_500);
    assert_eq!(s.client.claim(&id), 250);
    set_time(&s, 2_000);
    assert_eq!(s.client.claim(&id), 500);
    assert_eq!(s.token.balance(&s.beneficiary), 1_000);
}

#[test]
fn rounding_never_overpays() {
    let s = setup();
    let id = create(&s, 10, 0, 3);
    set_time(&s, 1_001);
    assert_eq!(s.client.claimable(&id), 3);
    set_time(&s, 1_003);
    assert_eq!(s.client.claimable(&id), 10);
}

#[test]
fn rejects_zero_amount() {
    let s = setup();
    let res = s.client.try_create(
        &s.funder,
        &s.beneficiary,
        &s.token.address,
        &0,
        &1_000,
        &0,
        &1_000,
    );
    assert_eq!(res, Err(Ok(Error::InvalidAmount)));
}

#[test]
fn rejects_zero_duration() {
    let s = setup();
    let res = s.client.try_create(
        &s.funder,
        &s.beneficiary,
        &s.token.address,
        &100,
        &1_000,
        &0,
        &0,
    );
    assert_eq!(res, Err(Ok(Error::InvalidDuration)));
}

#[test]
fn rejects_cliff_longer_than_duration() {
    let s = setup();
    let res = s.client.try_create(
        &s.funder,
        &s.beneficiary,
        &s.token.address,
        &100,
        &1_000,
        &2_000,
        &1_000,
    );
    assert_eq!(res, Err(Ok(Error::InvalidCliff)));
}

#[test]
fn unknown_id_is_not_found() {
    let s = setup();
    assert_eq!(s.client.try_get(&99), Err(Ok(Error::NotFound)));
    assert_eq!(s.client.try_claim(&99), Err(Ok(Error::NotFound)));
}

#[test]
fn extend_ttl_works_for_anyone() {
    let s = setup();
    let id = create(&s, 1_000, 0, 1_000);
    s.client.extend_ttl(&id);
    assert_eq!(s.client.try_extend_ttl(&99), Err(Ok(Error::NotFound)));
}
