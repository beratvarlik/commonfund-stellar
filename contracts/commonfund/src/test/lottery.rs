//! Commit-reveal kurası testleri.
use super::*;
use crate::{Error, Status};
use soroban_sdk::{testutils::Ledger, Bytes, BytesN};

fn secret(s: &Setup, b: u8) -> BytesN<32> {
    BytesN::from_array(&s.env, &[b; 32])
}

fn hash(s: &Setup, secret: &BytesN<32>) -> BytesN<32> {
    s.env
        .crypto()
        .sha256(&Bytes::from_array(&s.env, &secret.to_array()))
        .into()
}

/// 3 kişilik grup: m[0] ve m[1] 0. sırayı ister, m[2] 2. sırayı. 1. sıra boş.
fn conflicted(s: &Setup) -> (u32, std::vec::Vec<Address>) {
    s.env.ledger().set_timestamp(1_000);
    let (id, m) = s.form_group(&s.params(3));
    s.client.choose_slot(&id, &m[0], &0);
    s.client.choose_slot(&id, &m[1], &0);
    s.client.choose_slot(&id, &m[2], &2);
    (id, m)
}

fn to_reveal_window(s: &Setup) {
    s.env.ledger().set_timestamp(1_000 + PERIOD);
}

fn to_after_reveal(s: &Setup) {
    s.env.ledger().set_timestamp(1_000 + 2 * PERIOD);
}

#[test]
fn conflict_opens_lottery_and_freezes() {
    let s = Setup::new();
    let (id, m) = conflicted(&s);

    let g = s.client.status(&id);
    assert_eq!(g.status, Status::Lottery);
    assert_eq!(g.lottery_start, 1_000);
    assert_eq!(
        s.client.try_choose_slot(&id, &m[0], &1),
        Err(Ok(Error::NotForming))
    );

    // Kuradan önceki pencerede güvence çekimi donar.
    s.client.deposit_collateral(&id, &m[0], &UNIT);
    assert_eq!(
        s.client.try_withdraw_collateral(&id, &m[0], &UNIT),
        Err(Ok(Error::Frozen))
    );
    let g = s.user(10 * UNIT);
    s.client.guarantee(&id, &g, &m[1], &UNIT);
    assert_eq!(
        s.client.try_release_guarantee(&id, &g, &m[1]),
        Err(Ok(Error::Frozen))
    );
}

#[test]
fn only_contestants_commit_once_in_window() {
    let s = Setup::new();
    let (id, m) = conflicted(&s);
    let h = hash(&s, &secret(&s, 1));

    assert_eq!(
        s.client.try_commit(&id, &m[2], &h),
        Err(Ok(Error::NotContestant))
    );
    s.client.commit(&id, &m[0], &h);
    assert_eq!(
        s.client.try_commit(&id, &m[0], &h),
        Err(Ok(Error::AlreadyCommitted))
    );
    to_reveal_window(&s);
    assert_eq!(
        s.client.try_commit(&id, &m[1], &h),
        Err(Ok(Error::WindowClosed))
    );
}

#[test]
fn reveal_must_match_and_be_in_window() {
    let s = Setup::new();
    let (id, m) = conflicted(&s);
    let sec = secret(&s, 7);
    s.client.commit(&id, &m[0], &hash(&s, &sec));

    // Commit penceresinde açıklanamaz.
    assert_eq!(
        s.client.try_reveal(&id, &m[0], &sec),
        Err(Ok(Error::WindowClosed))
    );
    to_reveal_window(&s);
    assert_eq!(
        s.client.try_reveal(&id, &m[0], &secret(&s, 8)),
        Err(Ok(Error::BadReveal))
    );
    s.client.reveal(&id, &m[0], &sec);
}

#[test]
fn draw_waits_for_reveals_or_deadline() {
    let s = Setup::new();
    let (id, m) = conflicted(&s);
    s.client.commit(&id, &m[0], &hash(&s, &secret(&s, 1)));
    s.client.commit(&id, &m[1], &hash(&s, &secret(&s, 2)));
    to_reveal_window(&s);
    s.client.reveal(&id, &m[0], &secret(&s, 1));
    assert_eq!(s.client.try_draw(&id), Err(Ok(Error::LotteryPending)));

    // Herkes açıklayınca süre dolmadan çekilebilir.
    s.client.reveal(&id, &m[1], &secret(&s, 2));
    s.client.draw(&id);
    assert_eq!(s.client.status(&id).status, Status::Active);
}

#[test]
fn lottery_assigns_winner_and_moves_loser_to_empty_slot() {
    let s = Setup::new();
    let (id, m) = conflicted(&s);
    s.client.commit(&id, &m[0], &hash(&s, &secret(&s, 1)));
    s.client.commit(&id, &m[1], &hash(&s, &secret(&s, 2)));
    to_reveal_window(&s);
    s.client.reveal(&id, &m[0], &secret(&s, 1));
    s.client.reveal(&id, &m[1], &secret(&s, 2));
    to_after_reveal(&s);
    s.client.draw(&id);

    let first = s.client.slot_owner(&id, &0).unwrap();
    let second = s.client.slot_owner(&id, &1).unwrap();
    assert!(first != second);
    assert!([&m[0], &m[1]].contains(&&first));
    assert!([&m[0], &m[1]].contains(&&second));
    assert_eq!(s.client.slot_owner(&id, &2), Some(m[2].clone()));
    assert_eq!(s.client.member(&id, &second).slot, 1);
    // Döngü kura anında başlar.
    assert_eq!(s.client.status(&id).start_ts, 1_000 + 2 * PERIOD);
}

#[test]
fn result_does_not_depend_on_who_triggers_the_draw() {
    // Aynı girdilerle iki ayrı dünyada kura aynı sonucu verir.
    let outcome = |swap_order: bool| {
        let s = Setup::new();
        let (id, m) = conflicted(&s);
        s.client.commit(&id, &m[0], &hash(&s, &secret(&s, 3)));
        s.client.commit(&id, &m[1], &hash(&s, &secret(&s, 4)));
        to_reveal_window(&s);
        if swap_order {
            s.client.reveal(&id, &m[1], &secret(&s, 4));
            s.client.reveal(&id, &m[0], &secret(&s, 3));
        } else {
            s.client.reveal(&id, &m[0], &secret(&s, 3));
            s.client.reveal(&id, &m[1], &secret(&s, 4));
        }
        to_after_reveal(&s);
        s.client.draw(&id);
        let winner = s.client.slot_owner(&id, &0).unwrap();
        m.iter().position(|a| *a == winner).unwrap()
    };
    assert_eq!(outcome(false), outcome(true));
}

#[test]
fn member_who_does_not_reveal_drops_out() {
    let s = Setup::new();
    let (id, m) = conflicted(&s);
    s.client.commit(&id, &m[0], &hash(&s, &secret(&s, 1)));
    s.client.commit(&id, &m[1], &hash(&s, &secret(&s, 2)));
    to_reveal_window(&s);
    s.client.reveal(&id, &m[1], &secret(&s, 2));
    // m[0] açıklamaz.
    to_after_reveal(&s);
    s.client.draw(&id);

    assert_eq!(s.client.slot_owner(&id, &0), Some(m[1].clone()));
    assert_eq!(s.client.slot_owner(&id, &1), Some(m[0].clone()));
}

#[test]
fn nobody_reveals_slots_follow_member_order() {
    let s = Setup::new();
    let (id, m) = conflicted(&s);
    to_after_reveal(&s);
    s.client.draw(&id);

    assert_eq!(s.client.slot_owner(&id, &0), Some(m[0].clone()));
    assert_eq!(s.client.slot_owner(&id, &1), Some(m[1].clone()));
    assert_eq!(s.client.status(&id).status, Status::Active);
}
