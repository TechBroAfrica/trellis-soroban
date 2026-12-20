#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::token::{StellarAssetClient, TokenClient};

struct Setup<'a> {
    env: Env,
    client: EscrowContractClient<'a>,
    token: TokenClient<'a>,
    depositor: Address,
    recipient: Address,
    arbiter: Address,
}

fn setup<'a>() -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|l| l.timestamp = 1_000);

    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin);
    let token_addr = sac.address();
    let depositor = Address::generate(&env);
    StellarAssetClient::new(&env, &token_addr).mint(&depositor, &1_000);

    let contract_id = env.register(EscrowContract, ());
    Setup {
        client: EscrowContractClient::new(&env, &contract_id),
        token: TokenClient::new(&env, &token_addr),
        recipient: Address::generate(&env),
        arbiter: Address::generate(&env),
        depositor,
        env,
    }
}

fn create(s: &Setup, amount: i128, deadline: u64) -> u32 {
    s.client.create(
        &s.depositor,
        &s.recipient,
        &s.arbiter,
        &s.token.address,
        &amount,
        &deadline,
    )
}

#[test]
fn create_locks_funds_in_contract() {
    let s = setup();
    let id = create(&s, 400, 2_000);
    assert_eq!(id, 1);
    assert_eq!(s.token.balance(&s.depositor), 600);
    assert_eq!(s.token.balance(&s.client.address), 400);
    assert_eq!(s.client.get(&id).status, Status::Funded);
}

#[test]
fn release_pays_recipient() {
    let s = setup();
    let id = create(&s, 400, 2_000);
    s.client.release(&id);
    assert_eq!(s.token.balance(&s.recipient), 400);
    assert_eq!(s.token.balance(&s.client.address), 0);
    assert_eq!(s.client.get(&id).status, Status::Released);
}

#[test]
fn refund_returns_to_depositor() {
    let s = setup();
    let id = create(&s, 400, 2_000);
    s.client.refund(&id);
    assert_eq!(s.token.balance(&s.depositor), 1_000);
    assert_eq!(s.client.get(&id).status, Status::Refunded);
}

#[test]
fn reclaim_after_deadline_works() {
    let s = setup();
    let id = create(&s, 400, 2_000);
    s.env.ledger().with_mut(|l| l.timestamp = 2_000);
    s.client.reclaim(&id);
    assert_eq!(s.token.balance(&s.depositor), 1_000);
}

#[test]
fn reclaim_before_deadline_fails() {
    let s = setup();
    let id = create(&s, 400, 2_000);
    let res = s.client.try_reclaim(&id);
    assert_eq!(res, Err(Ok(Error::DeadlineNotReached)));
}

#[test]
fn cannot_settle_twice() {
    let s = setup();
    let id = create(&s, 400, 2_000);
    s.client.release(&id);
    assert_eq!(s.client.try_release(&id), Err(Ok(Error::NotFunded)));
    assert_eq!(s.client.try_refund(&id), Err(Ok(Error::NotFunded)));
}

#[test]
fn rejects_zero_amount() {
    let s = setup();
    let res = s.client.try_create(
        &s.depositor,
        &s.recipient,
        &s.arbiter,
        &s.token.address,
        &0,
        &2_000,
    );
    assert_eq!(res, Err(Ok(Error::InvalidAmount)));
}

#[test]
fn rejects_past_deadline() {
    let s = setup();
    let res = s.client.try_create(
        &s.depositor,
        &s.recipient,
        &s.arbiter,
        &s.token.address,
        &100,
        &1_000,
    );
    assert_eq!(res, Err(Ok(Error::InvalidDeadline)));
}

#[test]
fn unknown_id_is_not_found() {
    let s = setup();
    assert_eq!(s.client.try_get(&99), Err(Ok(Error::NotFound)));
}

#[test]
fn ids_increment() {
    let s = setup();
    assert_eq!(create(&s, 100, 2_000), 1);
    assert_eq!(create(&s, 100, 2_000), 2);
}
