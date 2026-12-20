//! Kefillik testleri.
use super::*;
use crate::{Error, MAX_GUARANTEE_PER_ADDRESS, MAX_GUARANTORS};

const START_BALANCE: i128 = 10_000 * UNIT;

fn pay_all(s: &Setup, id: u32, members: &[Address]) {
    for m in members {
        s.client.pay_installment(&id, m);
    }
}

/// Dokümandaki örnek: Ayşe'nin parası yok ama potu 1. ayda alır. Üç arkadaşı
/// 100'er USDC kefil olur, potun 100 USDC'si kasada bekler.
#[test]
fn ayse_takes_first_pot_with_three_guarantors() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    let ayse = &m[0];
    let friends: std::vec::Vec<Address> = (0..3).map(|_| s.user(START_BALANCE)).collect();
    for f in &friends {
        s.client.guarantee(&id, f, ayse, &(100 * UNIT));
    }
    assert_eq!(s.client.coverage(&id, ayse).guaranteed, 300 * UNIT);

    pay_all(&s, id, &m);
    s.client.draw(&id);

    let c = s.client.coverage(&id, ayse);
    assert_eq!(c.required, 400 * UNIT);
    assert_eq!(c.withheld, 100 * UNIT);
    assert_eq!(c.total, c.required);
    // Pot 500 − ücret 20 − bekletilen 100 = 380 cüzdana geçer.
    assert_eq!(
        s.usdc.balance(ayse),
        START_BALANCE - 2 * INSTALLMENT + 380 * UNIT
    );

    // Ücretin %50'si × (300/400 karşılama) = 7,5 USDC kefillere, eşit.
    for f in &friends {
        assert_eq!(s.usdc.balance(f), START_BALANCE - 100 * UNIT + 25_000_000);
    }
    assert_eq!(s.client.status(&id).fee_pool, 20 * UNIT - 75_000_000);
}

#[test]
fn guarantor_share_is_pro_rata() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    let a = s.user(START_BALANCE);
    let b = s.user(START_BALANCE);
    s.client.guarantee(&id, &a, &m[0], &(300 * UNIT));
    s.client.guarantee(&id, &b, &m[0], &(100 * UNIT));

    pay_all(&s, id, &m);
    s.client.draw(&id);

    // Tam karşılama: ücretin %50'si = 10 USDC, 3:1 bölünür.
    assert_eq!(s.usdc.balance(&a), START_BALANCE - 300 * UNIT + 75_000_000);
    assert_eq!(s.usdc.balance(&b), START_BALANCE - 100 * UNIT + 25_000_000);
    assert_eq!(s.client.coverage(&id, &m[0]).withheld, 0);
}

#[test]
fn guarantee_validation() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));
    let g = s.user(START_BALANCE);

    assert_eq!(
        s.client.try_guarantee(&id, &m[0], &m[0], &UNIT),
        Err(Ok(Error::SelfGuarantee))
    );
    assert_eq!(
        s.client.try_guarantee(&id, &g, &m[0], &0),
        Err(Ok(Error::InvalidAmount))
    );
    let stranger = s.user(0);
    assert_eq!(
        s.client.try_guarantee(&id, &g, &stranger, &UNIT),
        Err(Ok(Error::NotMember))
    );
}

#[test]
fn guarantor_count_is_capped() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));
    for _ in 0..MAX_GUARANTORS {
        s.client
            .guarantee(&id, &s.user(START_BALANCE), &m[0], &UNIT);
    }
    let extra = s.user(START_BALANCE);
    assert_eq!(
        s.client.try_guarantee(&id, &extra, &m[0], &UNIT),
        Err(Ok(Error::TooManyGuarantors))
    );
}

#[test]
fn guarantee_limit_spans_groups() {
    let s = Setup::new();
    let (g1, m1) = s.form_group(&s.params(3));
    let (g2, m2) = s.form_group(&s.params(3));
    let rich = s.user(2 * MAX_GUARANTEE_PER_ADDRESS);

    s.client
        .guarantee(&g1, &rich, &m1[0], &(MAX_GUARANTEE_PER_ADDRESS - UNIT));
    s.client.guarantee(&g2, &rich, &m2[0], &UNIT);
    assert_eq!(s.client.guarantee_total(&rich), MAX_GUARANTEE_PER_ADDRESS);
    assert_eq!(
        s.client.try_guarantee(&g2, &rich, &m2[1], &1),
        Err(Ok(Error::GuaranteeLimit))
    );
}

#[test]
fn release_before_borrower_wins_is_full() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));
    let g = s.user(START_BALANCE);
    s.client.guarantee(&id, &g, &m[0], &(150 * UNIT));

    assert_eq!(s.client.release_guarantee(&id, &g, &m[0]), 150 * UNIT);
    assert_eq!(s.usdc.balance(&g), START_BALANCE);
    assert_eq!(s.client.guarantee_total(&g), 0);
    assert!(s.client.member(&id, &m[0]).guarantors.is_empty());
    assert_eq!(
        s.client.try_release_guarantee(&id, &g, &m[0]),
        Err(Ok(Error::NoGuarantee))
    );
}

#[test]
fn release_after_win_is_gradual() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    let g = s.user(START_BALANCE);
    s.client.guarantee(&id, &g, &m[0], &(400 * UNIT));
    pay_all(&s, id, &m);
    s.client.draw(&id);

    // Kalan borç 400, kefillik 400: hiçbir şey çekilemez.
    assert_eq!(
        s.client.try_release_guarantee(&id, &g, &m[0]),
        Err(Ok(Error::InsufficientCollateral))
    );

    // Her taksit kefilin 100 USDC'sini serbest bırakır.
    pay_all(&s, id, &m);
    assert_eq!(s.client.release_guarantee(&id, &g, &m[0]), 100 * UNIT);
    assert_eq!(s.client.guarantee_of(&id, &m[0], &g), 300 * UNIT);
    let c = s.client.coverage(&id, &m[0]);
    assert_eq!(c.total, c.required);
}

#[test]
fn guarantee_after_win_releases_withheld_share() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    pay_all(&s, id, &m);
    s.client.draw(&id);
    assert_eq!(s.client.coverage(&id, &m[0]).withheld, 400 * UNIT);

    let before = s.usdc.balance(&m[0]);
    let g = s.user(START_BALANCE);
    s.client.guarantee(&id, &g, &m[0], &(300 * UNIT));
    assert_eq!(s.client.coverage(&id, &m[0]).withheld, 100 * UNIT);
    assert_eq!(s.usdc.balance(&m[0]), before + 300 * UNIT);
}

#[test]
fn guarantors_reclaim_everything_after_cycle() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    let g = s.user(START_BALANCE);
    s.client.guarantee(&id, &g, &m[0], &(200 * UNIT));
    for _ in 0..3 {
        pay_all(&s, id, &m);
        s.client.draw(&id);
    }
    s.client.complete_cycle(&id);
    assert_eq!(
        s.client.try_guarantee(&id, &g, &m[0], &UNIT),
        Err(Ok(Error::NotActive))
    );

    s.client.release_guarantee(&id, &g, &m[0]);
    assert_eq!(s.usdc.balance(&s.client.address), 0);
    // Kefil ücretten pay aldı: 300 × %4 = 12, %50'si = 6 USDC.
    assert_eq!(s.usdc.balance(&g), START_BALANCE + 6 * UNIT);
}
