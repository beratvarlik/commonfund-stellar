//! Taksit ödeme ve pot dağıtımı testleri.
use super::*;
use crate::{storage::DataKey, storage::TTL_EXTEND_TO, Error, Status};
use soroban_sdk::testutils::{storage::Persistent as _, Ledger};

const START_BALANCE: i128 = 10_000 * UNIT;

/// Bütün üyeler bu turun taksitini öder.
fn pay_all(s: &Setup, id: u32, members: &[Address]) {
    for m in members {
        s.client.pay_installment(&id, m);
    }
}

#[test]
fn pay_installment_moves_funds_and_counts() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));

    s.client.pay_installment(&id, &m[1]);

    assert_eq!(s.client.member(&id, &m[1]).paid_rounds, 1);
    assert_eq!(s.client.status(&id).paid_this_round, 1);
    // 3 depozito + 1 taksit
    assert_eq!(s.usdc.balance(&s.client.address), 4 * INSTALLMENT);
    assert_eq!(s.usdc.balance(&m[1]), START_BALANCE - 2 * INSTALLMENT);
}

#[test]
fn cannot_pay_twice_in_a_round() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));

    s.client.pay_installment(&id, &m[0]);
    assert_eq!(
        s.client.try_pay_installment(&id, &m[0]),
        Err(Ok(Error::AlreadyPaid))
    );
}

#[test]
fn cannot_pay_before_start_or_as_stranger() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));
    assert_eq!(
        s.client.try_pay_installment(&id, &m[0]),
        Err(Ok(Error::NotActive))
    );

    let (id, _) = s.start_group(&s.params(3));
    let stranger = s.user(START_BALANCE);
    assert_eq!(
        s.client.try_pay_installment(&id, &stranger),
        Err(Ok(Error::NotMember))
    );
}

#[test]
fn draw_requires_every_installment() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));

    s.client.pay_installment(&id, &m[0]);
    s.client.pay_installment(&id, &m[1]);
    assert_eq!(s.client.try_draw(&id), Err(Ok(Error::RoundNotFunded)));

    s.client.pay_installment(&id, &m[2]);
    s.client.draw(&id);
    assert_eq!(s.client.status(&id).round, 1);
}

#[test]
fn draw_pays_slot_owner_minus_fee() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));
    // Sıra sırası üye sırasından farklı: 0. turun sahibi m[2].
    s.client.choose_slot(&id, &m[0], &1);
    s.client.choose_slot(&id, &m[1], &2);
    s.client.choose_slot(&id, &m[2], &0);

    pay_all(&s, id, &m);
    s.client.draw(&id);

    // Pot 300, 0. sıra %4 → 12 ücret. Güvence yok: kalan borç 200 pottan
    // bekletilir, cüzdana 88 geçer.
    let after_deposit_and_installment = START_BALANCE - 2 * INSTALLMENT;
    assert_eq!(
        s.usdc.balance(&m[2]),
        after_deposit_and_installment + 88 * UNIT
    );
    assert_eq!(s.client.member(&id, &m[2]).withheld, 200 * UNIT);
    assert!(s.client.member(&id, &m[2]).has_won);
    assert!(!s.client.member(&id, &m[0]).has_won);

    let g = s.client.status(&id);
    assert_eq!(g.fee_pool, 12 * UNIT);
    assert_eq!(g.paid_this_round, 0);
}

#[test]
fn draw_is_permissionless_and_round_advances() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    pay_all(&s, id, &m);

    // Draw'ın kendi auth gereksinimi yok; kimse imzalamadan çağrılabilir.
    s.env.set_auths(&[]);
    s.client.draw(&id);
    assert!(s.env.auths().is_empty());
    assert_eq!(s.client.status(&id).round, 1);
}

/// Dokümandaki örnek: 5 kişi × 100 USDC, ücretler %4 ve %2.
#[test]
fn full_cycle_money_flow() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));

    for _ in 0..5 {
        pay_all(&s, id, &m);
        s.client.draw(&id);
    }

    let g = s.client.status(&id);
    assert_eq!(g.round, 5);
    assert_eq!(g.fee_pool, 30 * UNIT);
    // Status Active kalır; depozito ve ücret havuzu complete_cycle ile döner.
    assert_eq!(g.status, Status::Active);

    // Her üye 1 depozito + 5 taksit = 600 ödedi, potu (500 − ücret) aldı.
    let net = [480, 490, 500, 500, 500];
    for (i, who) in m.iter().enumerate() {
        assert_eq!(
            s.usdc.balance(who),
            START_BALANCE - 600 * UNIT + net[i] * UNIT
        );
        assert_eq!(s.client.member(&id, who).paid_rounds, 5);
        assert!(s.client.member(&id, who).has_won);
    }
    // Kontratta yalnızca depozitolar ve ücret havuzu kalır.
    assert_eq!(s.usdc.balance(&s.client.address), 500 * UNIT + 30 * UNIT);

    // Bütün potlar dağıtıldı: yeni ödeme ya da draw yok.
    assert_eq!(
        s.client.try_pay_installment(&id, &m[0]),
        Err(Ok(Error::NotActive))
    );
    assert_eq!(s.client.try_draw(&id), Err(Ok(Error::NotActive)));
}

#[test]
fn interest_free_takes_flat_service_fee() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.interest_free_params(3, 3 * UNIT));

    for _ in 0..3 {
        pay_all(&s, id, &m);
        s.client.draw(&id);
    }
    assert_eq!(s.client.status(&id).fee_pool, 9 * UNIT);
    assert_eq!(
        s.usdc.balance(&m[0]),
        START_BALANCE - 400 * UNIT + 297 * UNIT
    );
}

#[test]
fn round_due_follows_schedule() {
    let s = Setup::new();
    s.env.ledger().set_timestamp(10_000);
    let (id, m) = s.start_group(&s.params(3));

    assert_eq!(s.client.round_due(&id), 10_000 + PERIOD);
    pay_all(&s, id, &m);
    s.client.draw(&id);
    assert_eq!(s.client.round_due(&id), 10_000 + 2 * PERIOD);
}

#[test]
fn payment_and_draw_extend_ttl() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    let ttl = || {
        s.env.as_contract(&s.client.address, || {
            s.env.storage().persistent().get_ttl(&DataKey::Group(id))
        })
    };

    // Ledger'ı ilerlet ve TTL'in eşiğin altına düşmesini sağla.
    let seq = s.env.ledger().sequence();
    s.env
        .ledger()
        .set_sequence_number(seq + TTL_EXTEND_TO - 1_000);
    assert!(ttl() <= 1_000);

    s.client.pay_installment(&id, &m[0]);
    assert_eq!(ttl(), TTL_EXTEND_TO);

    s.env
        .ledger()
        .set_sequence_number(seq + 2 * TTL_EXTEND_TO - 2_000);
    s.client.pay_installment(&id, &m[1]);
    s.client.pay_installment(&id, &m[2]);
    s.env
        .ledger()
        .set_sequence_number(s.env.ledger().sequence() + TTL_EXTEND_TO - 1_000);
    s.client.draw(&id);
    assert_eq!(ttl(), TTL_EXTEND_TO);
}
