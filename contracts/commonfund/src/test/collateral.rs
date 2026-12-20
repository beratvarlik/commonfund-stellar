//! Güvence kasası, pottan bekletilen pay ve kalan borç kuralı testleri.
use super::*;
use crate::{Coverage, Error};

const START_BALANCE: i128 = 10_000 * UNIT;

fn pay_all(s: &Setup, id: u32, members: &[Address]) {
    for m in members {
        s.client.pay_installment(&id, m);
    }
}

/// Kalan borç kuralı: potu alan herkesin güvencesi kalan borcunu karşılar.
pub fn assert_rule_for_all(s: &Setup, id: u32, members: &[Address]) {
    for who in members {
        let c = s.client.coverage(&id, who);
        assert!(c.total >= c.required, "rule broken for member: {c:?}");
    }
}

#[test]
fn deposit_and_withdraw_before_winning() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));

    s.client.deposit_collateral(&id, &m[0], &(250 * UNIT));
    assert_eq!(s.client.member(&id, &m[0]).own_collateral, 250 * UNIT);
    assert_eq!(s.client.required_collateral(&id, &m[0]), 0);

    // Potu almamış üyenin borcu yok: hepsini çekebilir.
    s.client.withdraw_collateral(&id, &m[0], &(250 * UNIT));
    assert_eq!(s.usdc.balance(&m[0]), START_BALANCE - INSTALLMENT);
}

#[test]
fn invalid_amounts_rejected() {
    let s = Setup::new();
    let (id, m) = s.form_group(&s.params(3));
    assert_eq!(
        s.client.try_deposit_collateral(&id, &m[0], &0),
        Err(Ok(Error::InvalidAmount))
    );
    assert_eq!(
        s.client.try_withdraw_collateral(&id, &m[0], &-1),
        Err(Ok(Error::InvalidAmount))
    );
    assert_eq!(
        s.client.try_withdraw_collateral(&id, &m[0], &1),
        Err(Ok(Error::InsufficientCollateral))
    );
}

#[test]
fn own_collateral_avoids_withholding() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    s.client.deposit_collateral(&id, &m[0], &(400 * UNIT));

    pay_all(&s, id, &m);
    s.client.draw(&id);

    // Kalan borç 400, tamamı kendi kasasından: pot (500 − 20) olduğu gibi geçer.
    assert_eq!(
        s.client.coverage(&id, &m[0]),
        Coverage {
            own: 400 * UNIT,
            guaranteed: 0,
            withheld: 0,
            total: 400 * UNIT,
            required: 400 * UNIT,
        }
    );
    assert_eq!(
        s.usdc.balance(&m[0]),
        START_BALANCE - 600 * UNIT + 480 * UNIT
    );
}

#[test]
fn missing_collateral_is_withheld_from_pot() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    s.client.deposit_collateral(&id, &m[0], &(150 * UNIT));

    pay_all(&s, id, &m);
    s.client.draw(&id);

    let c = s.client.coverage(&id, &m[0]);
    assert_eq!(c.withheld, 250 * UNIT);
    assert_eq!(c.total, c.required);
    // Cüzdana 480 − 250 = 230 geçer.
    assert_eq!(
        s.usdc.balance(&m[0]),
        START_BALANCE - 2 * INSTALLMENT - 150 * UNIT + 230 * UNIT
    );
}

#[test]
fn withdrawal_cannot_break_rule() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    s.client.deposit_collateral(&id, &m[0], &(500 * UNIT));
    pay_all(&s, id, &m);
    s.client.draw(&id);

    // Kalan borç 400, kasa 500: yalnızca 100 çekilebilir.
    assert_eq!(
        s.client.try_withdraw_collateral(&id, &m[0], &(101 * UNIT)),
        Err(Ok(Error::InsufficientCollateral))
    );
    s.client.withdraw_collateral(&id, &m[0], &(100 * UNIT));
    assert_rule_for_all(&s, id, &m);
}

#[test]
fn each_installment_releases_collateral_gradually() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    s.client.deposit_collateral(&id, &m[0], &(400 * UNIT));
    pay_all(&s, id, &m);
    s.client.draw(&id);

    for round in 1..5u32 {
        pay_all(&s, id, &m);
        let c = s.client.coverage(&id, &m[0]);
        assert_eq!(c.required, (4 - round as i128) * INSTALLMENT);
        // Her taksitten sonra 100 USDC daha çekilebilir hâle gelir.
        s.client.withdraw_collateral(&id, &m[0], &INSTALLMENT);
        assert_rule_for_all(&s, id, &m);
        s.client.draw(&id);
        assert_rule_for_all(&s, id, &m);
    }
    assert_eq!(s.client.coverage(&id, &m[0]).own, 0);
}

#[test]
fn withheld_share_is_released_with_each_installment() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    pay_all(&s, id, &m);
    s.client.draw(&id);
    assert_eq!(s.client.member(&id, &m[0]).withheld, 400 * UNIT);

    let before = s.usdc.balance(&m[0]);
    s.client.pay_installment(&id, &m[0]);
    // 100 öder, bekletilen paydan 100 geri alır.
    assert_eq!(s.usdc.balance(&m[0]), before);
    assert_eq!(s.client.member(&id, &m[0]).withheld, 300 * UNIT);
}

#[test]
fn deposit_after_winning_replaces_withheld_share() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    pay_all(&s, id, &m);
    s.client.draw(&id);

    s.client.deposit_collateral(&id, &m[0], &(150 * UNIT));
    let c = s.client.coverage(&id, &m[0]);
    assert_eq!(c.own, 150 * UNIT);
    assert_eq!(c.withheld, 250 * UNIT);
    assert_eq!(c.total, c.required);
}

#[test]
fn rule_holds_through_whole_cycle_and_collateral_returns() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    s.client.deposit_collateral(&id, &m[1], &(500 * UNIT));

    for _ in 0..5 {
        pay_all(&s, id, &m);
        assert_rule_for_all(&s, id, &m);
        s.client.draw(&id);
        assert_rule_for_all(&s, id, &m);
    }
    s.client.complete_cycle(&id);

    // Sıfır toplamlı sonuç güvenceden etkilenmez; kontratta para kalmaz.
    let net = [-20, -10, 0, 10, 20];
    for (i, who) in m.iter().enumerate() {
        assert_eq!(s.usdc.balance(who), START_BALANCE + net[i] * UNIT);
    }
    assert_eq!(s.usdc.balance(&s.client.address), 0);
}

#[test]
fn fee_above_one_installment_rejected() {
    let s = Setup::new();
    let creator = s.user(START_BALANCE);
    // 20 kişi × %20 = 4 taksit ücret: pot kalan borcu karşılayamaz.
    let mut p = s.params(20);
    p.fee_bps.set(0, 2_000);
    assert_eq!(
        s.client.try_create_group(&creator, &p),
        Err(Ok(Error::InvalidParams))
    );
}
