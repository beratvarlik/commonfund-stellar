//! Grup oluşturma, katılım ve depozito testleri.
use super::*;
use crate::{Error, Mode, Status, NO_SLOT};
use soroban_sdk::vec;

#[test]
fn create_group_adds_creator_and_takes_deposit() {
    let s = Setup::new();
    let creator = s.user(1_000 * UNIT);

    let id = s.client.create_group(&creator, &s.params(5));
    assert_eq!(id, 1);

    let g = s.client.status(&id);
    assert_eq!(g.status, Status::Forming);
    assert_eq!(g.creator, creator);
    assert_eq!(g.members, vec![&s.env, creator.clone()]);

    let m = s.client.member(&id, &creator);
    assert_eq!(m.deposit, INSTALLMENT);
    assert_eq!(m.slot, NO_SLOT);
    assert_eq!(s.usdc.balance(&creator), 1_000 * UNIT - INSTALLMENT);
    assert_eq!(s.usdc.balance(&s.client.address), INSTALLMENT);
}

#[test]
fn group_ids_increase() {
    let s = Setup::new();
    let a = s.user(1_000 * UNIT);
    assert_eq!(s.client.create_group(&a, &s.params(3)), 1);
    assert_eq!(s.client.create_group(&a, &s.params(3)), 2);
}

#[test]
fn join_takes_one_installment_deposit() {
    let s = Setup::new();
    let creator = s.user(1_000 * UNIT);
    let id = s.client.create_group(&creator, &s.params(3));

    let bob = s.user(1_000 * UNIT);
    s.client.join(&id, &bob);

    assert_eq!(s.client.status(&id).members.len(), 2);
    assert_eq!(s.client.member(&id, &bob).deposit, INSTALLMENT);
    assert_eq!(s.usdc.balance(&s.client.address), 2 * INSTALLMENT);
}

#[test]
fn one_seat_per_address() {
    let s = Setup::new();
    let creator = s.user(1_000 * UNIT);
    let id = s.client.create_group(&creator, &s.params(3));

    assert_eq!(
        s.client.try_join(&id, &creator),
        Err(Ok(Error::AlreadyMember))
    );
}

#[test]
fn cannot_join_full_group() {
    let s = Setup::new();
    let creator = s.user(1_000 * UNIT);
    let id = s.client.create_group(&creator, &s.params(2));
    s.client.join(&id, &s.user(1_000 * UNIT));

    let late = s.user(1_000 * UNIT);
    assert_eq!(s.client.try_join(&id, &late), Err(Ok(Error::GroupFull)));
}

#[test]
fn join_unknown_group_fails() {
    let s = Setup::new();
    let bob = s.user(1_000 * UNIT);
    assert_eq!(s.client.try_join(&7, &bob), Err(Ok(Error::GroupNotFound)));
}

#[test]
fn join_without_funds_fails() {
    let s = Setup::new();
    let creator = s.user(1_000 * UNIT);
    let id = s.client.create_group(&creator, &s.params(3));

    let broke = s.user(0);
    assert!(s.client.try_join(&id, &broke).is_err());
    assert_eq!(s.client.status(&id).members.len(), 1);
}

#[test]
fn rejects_invalid_params() {
    let s = Setup::new();
    let creator = s.user(1_000 * UNIT);
    let bad = |f: &dyn Fn(&mut crate::GroupParams)| {
        let mut p = s.params(3);
        f(&mut p);
        assert_eq!(
            s.client.try_create_group(&creator, &p),
            Err(Ok(Error::InvalidParams))
        );
    };

    bad(&|p| p.installment = 0);
    bad(&|p| p.max_members = 1);
    bad(&|p| p.max_members = 21);
    bad(&|p| p.period_secs = 0);
    bad(&|p| p.grace_secs = p.period_secs + 1);
    // Ücret vektörü üye sayısıyla aynı uzunlukta olmalı.
    bad(&|p| p.fee_bps.push_back(0));
    bad(&|p| {
        p.reward_weights.pop_back();
    });
    // Sıra başına ücret %20'yi aşamaz.
    bad(&|p| p.fee_bps.set(0, 2_001));
    // Ücret varsa dağıtılacak ağırlık da olmalı.
    bad(&|p| p.reward_weights = vec![&s.env, 0, 0, 0]);
    // Standart modda sabit hizmet bedeli olmaz.
    bad(&|p| p.service_fee = 1);
    // Faizsiz modda sıraya göre ücret olmaz.
    bad(&|p| p.mode = Mode::InterestFree);

    // Hiçbiri grup oluşturmadı, depozito alınmadı.
    assert_eq!(s.usdc.balance(&s.client.address), 0);
}

#[test]
fn interest_free_params() {
    let s = Setup::new();
    let creator = s.user(1_000 * UNIT);

    let ok = s.interest_free_params(3, 2 * UNIT);
    s.client.create_group(&creator, &ok);

    let too_big = s.interest_free_params(3, 100 * UNIT);
    assert_eq!(
        s.client.try_create_group(&creator, &too_big),
        Err(Ok(Error::InvalidParams))
    );
}
