//! `liquidate_missed` ve `prepay_all` temel davranışları.
use super::*;
use crate::Error;
use soroban_sdk::testutils::Ledger;

const START_BALANCE: i128 = 10_000 * UNIT;

#[test]
fn cannot_liquidate_before_due_plus_grace() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    let keeper = s.user(0);
    s.pay_all_except(id, &m, &[&m[1]]);

    let due = s.client.round_due(&id);
    s.env.ledger().set_timestamp(due + GRACE);
    assert_eq!(
        s.client.try_liquidate_missed(&id, &m[1], &keeper),
        Err(Ok(Error::NotLate))
    );
    s.env.ledger().set_timestamp(due + GRACE + 1);
    s.client.liquidate_missed(&id, &m[1], &keeper);
}

#[test]
fn cannot_liquidate_a_paid_member() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    s.client.pay_installment(&id, &m[0]);
    s.pass_grace(id);
    assert_eq!(
        s.client.try_liquidate_missed(&id, &m[0], &s.user(0)),
        Err(Ok(Error::AlreadyPaid))
    );
}

#[test]
fn penalty_and_caller_reward() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    let keeper = s.user(0);
    s.client.deposit_collateral(&id, &m[2], &(200 * UNIT));
    s.pay_all_except(id, &m, &[&m[2]]);
    s.pass_grace(id);

    s.client.liquidate_missed(&id, &m[2], &keeper);

    let mm = s.client.member(&id, &m[2]);
    assert_eq!(mm.paid_rounds, 1);
    assert_eq!(mm.missed, 1);
    // Taksit kendi kasasından; 10 USDC ceza depozitodan.
    assert_eq!(mm.own_collateral, 100 * UNIT);
    assert_eq!(mm.deposit, 90 * UNIT);
    // Ödül cezanın %25'i; kalanı ücret havuzuna.
    assert_eq!(s.usdc.balance(&keeper), 25_000_000);
    assert_eq!(s.client.status(&id).fee_pool, 75_000_000);
}

#[test]
fn group_continues_after_liquidation() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    s.pay_all_except(id, &m, &[&m[1]]);
    assert_eq!(s.client.try_draw(&id), Err(Ok(Error::RoundNotFunded)));

    s.pass_grace(id);
    s.client.liquidate_missed(&id, &m[1], &s.user(0));
    s.client.draw(&id);
    assert_eq!(s.client.status(&id).round, 1);
}

#[test]
fn prepay_all_closes_debt_and_frees_collateral() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    s.pay_all_except(id, &m, &[]);
    s.client.draw(&id);
    assert_eq!(s.client.coverage(&id, &m[0]).withheld, 400 * UNIT);

    let before = s.usdc.balance(&m[0]);
    assert_eq!(s.client.prepay_all(&id, &m[0]), 400 * UNIT);
    // 400 öder, bekletilen 400 geri gelir.
    assert_eq!(s.usdc.balance(&m[0]), before);
    let c = s.client.coverage(&id, &m[0]);
    assert_eq!((c.required, c.withheld), (0, 0));

    assert_eq!(
        s.client.try_prepay_all(&id, &m[0]),
        Err(Ok(Error::AlreadyPaid))
    );
    assert_eq!(
        s.client.try_pay_installment(&id, &m[0]),
        Err(Ok(Error::AlreadyPaid))
    );
    assert_eq!(
        s.client.try_prepay_all(&id, &m[1]),
        Err(Ok(Error::NotWinner))
    );

    // Sonraki turlar onsuz tamamlanır; döngü kapanır ve para kalmaz.
    for _ in 1..5 {
        s.pay_all_except(id, &m, &[&m[0]]);
        s.client.draw(&id);
    }
    s.client.complete_cycle(&id);
    assert_eq!(s.usdc.balance(&s.client.address), 0);
    assert_eq!(s.usdc.balance(&m[0]), START_BALANCE - 20 * UNIT);
}
