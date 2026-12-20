//! Vault (Blend yerine MockVault) entegrasyonu testleri.
use super::mock_vault::MockVaultClient;
use super::*;
use crate::{Error, Status};
use soroban_sdk::testutils::Ledger;

const START_BALANCE: i128 = 10_000 * UNIT;
const YEAR: u64 = 365 * 24 * 60 * 60;

fn vault_balance(s: &Setup, id: u32) -> i128 {
    MockVaultClient::new(&s.env, s.vault.as_ref().unwrap()).balance(&s.client.address, &(id as u64))
}

#[test]
fn collateral_goes_to_vault_deposit_stays_liquid() {
    let s = Setup::with_vault(600);
    let (id, m) = s.form_group(&s.params(3));
    assert!(s.client.status(&id).uses_vault);

    s.client.deposit_collateral(&id, &m[0], &(200 * UNIT));
    assert_eq!(vault_balance(&s, id), 200 * UNIT);
    // Kontratta yalnızca katılım depozitoları (likit tampon) kalır.
    assert_eq!(s.usdc.balance(&s.client.address), 3 * INSTALLMENT);

    s.client.withdraw_collateral(&id, &m[0], &(50 * UNIT));
    assert_eq!(vault_balance(&s, id), 150 * UNIT);
    assert_eq!(s.client.status(&id).vault_principal, 150 * UNIT);
}

#[test]
fn interest_free_groups_do_not_use_vault() {
    let s = Setup::with_vault(600);
    let (id, m) = s.form_group(&s.interest_free_params(3, UNIT));
    assert!(!s.client.status(&id).uses_vault);
    s.client.deposit_collateral(&id, &m[0], &(100 * UNIT));
    assert_eq!(vault_balance(&s, id), 0);
}

#[test]
fn vault_collateral_counts_at_95_percent() {
    let s = Setup::with_vault(600);
    let (id, m) = s.start_group(&s.params(5));
    s.pay_all_except(id, &m, &[]);
    s.client.draw(&id);

    // 400 borç için 400 / 0,95 ≈ 421,05 USDC bekletilir.
    let c = s.client.coverage(&id, &m[0]);
    assert_eq!(c.required, 400 * UNIT);
    assert_eq!(c.withheld, 4_210_526_316);
    assert!(c.total >= c.required);
    assert_eq!(vault_balance(&s, id), 4_210_526_316);

    // Kendi kasası 400 olsa bile 0,95 × 400 < 400: çekim yapılamaz.
    s.client.deposit_collateral(&id, &m[1], &(400 * UNIT));
    assert_eq!(
        s.client.try_withdraw_collateral(&id, &m[0], &1),
        Err(Ok(Error::InsufficientCollateral))
    );
}

#[test]
fn vault_validation_is_stricter() {
    let s = Setup::with_vault(600);
    let creator = s.user(START_BALANCE);
    // 20 kişide 1. sıranın %4 ücreti, %95 değerlemeyle borcu karşılayamaz.
    assert_eq!(
        s.client.try_create_group(&creator, &s.params(20)),
        Err(Ok(Error::InvalidParams))
    );
    // Vault'suz kontrat aynı parametreleri kabul eder.
    let plain = Setup::new();
    let c = plain.user(START_BALANCE);
    plain.client.create_group(&c, &plain.params(20));
}

#[test]
fn liquidation_works_with_vault() {
    let s = Setup::with_vault(600);
    let (id, m) = s.start_group(&s.params(5));
    s.pay_all_except(id, &m, &[]);
    s.client.draw(&id);
    s.pay_all_except(id, &m, &[&m[0]]);
    s.pass_grace(id);
    s.client.liquidate_missed(&id, &m[0], &s.user(0));

    let c = s.client.coverage(&id, &m[0]);
    assert_eq!(c.required, 300 * UNIT);
    assert!(c.total >= c.required);
    s.client.draw(&id);
}

/// Yıllık %10, her tur bir yıl sürsün: güvence sahipleri getiri kazanır,
/// kontratta ve vault hesabında para kalmaz.
#[test]
fn yield_is_shared_by_collateral_time() {
    let s = Setup::with_vault(1_000);
    let (id, m) = s.start_group(&s.params(3));
    let kefil = s.user(START_BALANCE);
    s.client.deposit_collateral(&id, &m[0], &(300 * UNIT));
    s.client.guarantee(&id, &kefil, &m[1], &(300 * UNIT));

    let mut now = s.env.ledger().timestamp();
    for _ in 0..3 {
        now += YEAR;
        s.env.ledger().set_timestamp(now);
        s.pay_all_except(id, &m, &[]);
        s.client.draw(&id);
    }
    now += YEAR;
    s.env.ledger().set_timestamp(now);
    s.client.complete_cycle(&id);
    s.client.release_guarantee(&id, &kefil, &m[1]);

    assert_eq!(s.client.status(&id).status, Status::Completed);
    assert_eq!(vault_balance(&s, id), 0);
    assert_eq!(s.usdc.balance(&s.client.address), 0);

    // Kefil anaparasını, ücret payını ve getiri payını aldı.
    assert!(s.usdc.balance(&kefil) > START_BALANCE);
    // Güvence koyan m[0], koymayan m[2]'den daha çok getiri aldı (m[0]
    // ücret öder, m[2] ücretten pay alır; getiri bu farkı kapatır).
    let gain = |a: &Address| s.usdc.balance(a) - START_BALANCE;
    assert!(gain(&m[0]) > 0, "m[0] gain {}", gain(&m[0]));
    assert!(gain(&m[0]) > gain(&m[2]));
}
