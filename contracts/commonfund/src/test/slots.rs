//! Sıra seçimi ve sıraya göre ücret testleri.
use super::*;
use crate::{Error, Status, NO_SLOT};
use soroban_sdk::{testutils::Ledger, vec};

#[test]
fn choose_slot_records_claim() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));

    s.client.choose_slot(&id, &m[0], &2);
    assert_eq!(s.client.member(&id, &m[0]).slot, 2);
    assert_eq!(s.client.slot_claims(&id, &2), vec![&s.env, m[0].clone()]);
    assert_eq!(s.client.status(&id).chosen_count, 1);
}

#[test]
fn changing_slot_moves_claim() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));

    s.client.choose_slot(&id, &m[0], &2);
    s.client.choose_slot(&id, &m[0], &1);

    assert!(s.client.slot_claims(&id, &2).is_empty());
    assert_eq!(s.client.slot_claims(&id, &1), vec![&s.env, m[0].clone()]);
    assert_eq!(s.client.status(&id).chosen_count, 1);
}

#[test]
fn invalid_slot_and_non_member_rejected() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));

    assert_eq!(
        s.client.try_choose_slot(&id, &m[0], &3),
        Err(Ok(Error::InvalidSlot))
    );
    let stranger = s.user(0);
    assert_eq!(
        s.client.try_choose_slot(&id, &stranger, &0),
        Err(Ok(Error::NotMember))
    );
}

#[test]
fn cycle_starts_when_every_slot_has_one_owner() {
    let s = Setup::new();
    s.env.ledger().set_timestamp(1_000);
    let (id, m) = s.form_group(&s.params(3));

    s.client.choose_slot(&id, &m[0], &2);
    s.client.choose_slot(&id, &m[1], &0);
    assert_eq!(s.client.status(&id).status, Status::Forming);
    s.client.choose_slot(&id, &m[2], &1);

    let g = s.client.status(&id);
    assert_eq!(g.status, Status::Active);
    assert_eq!(g.start_ts, 1_000);
    assert_eq!(g.round, 0);
    assert_eq!(s.client.slot_owner(&id, &0), Some(m[1].clone()));
    assert_eq!(s.client.slot_owner(&id, &1), Some(m[2].clone()));
    assert_eq!(s.client.slot_owner(&id, &2), Some(m[0].clone()));
}

#[test]
fn conflicting_claims_block_start_until_resolved() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));

    s.client.choose_slot(&id, &m[0], &0);
    s.client.choose_slot(&id, &m[1], &0);
    s.client.choose_slot(&id, &m[2], &2);

    // Herkes seçti ama 0. sırada iki talip var, 1. sıra boş.
    assert_eq!(s.client.status(&id).status, Status::Forming);
    assert_eq!(s.client.slot_claims(&id, &0).len(), 2);
    assert_eq!(s.client.slot_owner(&id, &0), None);

    s.client.choose_slot(&id, &m[1], &1);
    assert_eq!(s.client.status(&id).status, Status::Active);
}

#[test]
fn does_not_start_before_group_is_full() {
    let s = Setup::new();
    let creator = s.user(1_000 * UNIT);
    let id = s.client.create_group(&creator, &s.params(3));
    s.client.choose_slot(&id, &creator, &0);
    let bob = s.user(1_000 * UNIT);
    s.client.join(&id, &bob);
    s.client.choose_slot(&id, &bob, &1);

    assert_eq!(s.client.status(&id).status, Status::Forming);
}

#[test]
fn no_join_or_slot_change_after_start() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));

    let late = s.user(1_000 * UNIT);
    assert_eq!(s.client.try_join(&id, &late), Err(Ok(Error::NotForming)));
    assert_eq!(
        s.client.try_choose_slot(&id, &m[0], &2),
        Err(Ok(Error::NotForming))
    );
}

#[test]
fn new_member_has_no_slot() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));
    assert_eq!(s.client.member(&id, &m[1]).slot, NO_SLOT);
}

/// Dokümandaki örnek: 5 kişi, ayda 100 USDC.
#[test]
fn quote_matches_fee_table() {
    let s = Setup::new();
    let (id, _) = s.form_group(&s.params(5));

    let q: std::vec::Vec<_> = (0..5).map(|i| s.client.quote(&id, &i)).collect();

    let debts: std::vec::Vec<i128> = q.iter().map(|q| q.remaining_debt / UNIT).collect();
    assert_eq!(debts, [400, 300, 200, 100, 0]);

    let fees: std::vec::Vec<i128> = q.iter().map(|q| q.fee / UNIT).collect();
    assert_eq!(fees, [20, 10, 0, 0, 0]); // %4, %2 of 500

    let rewards: std::vec::Vec<i128> = q.iter().map(|q| q.expected_reward / UNIT).collect();
    assert_eq!(rewards, [0, 0, 0, 10, 20]); // 30 USDC havuz, 1:2

    assert_eq!(q[0].pot, 500 * UNIT);
    assert_eq!(q[0].net_payout, 480 * UNIT);
    assert_eq!(s.client.try_quote(&id, &5), Err(Ok(Error::InvalidSlot)));
}

#[test]
fn interest_free_quote_shares_service_fee_equally() {
    let s = Setup::new();
    let (id, _) = s.form_group(&s.interest_free_params(4, 2 * UNIT));

    for slot in 0..4 {
        let q = s.client.quote(&id, &slot);
        assert_eq!(q.fee, 2 * UNIT);
        // 4 pot × 2 USDC = 8 USDC, 4 üyeye eşit.
        assert_eq!(q.expected_reward, 2 * UNIT);
    }
}
