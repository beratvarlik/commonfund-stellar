//! Döngü kapanışı testleri.
use super::*;
use crate::{Error, Status};

const START_BALANCE: i128 = 10_000 * UNIT;

fn run_all_rounds(s: &Setup, id: u32, members: &[Address]) {
    let n = s.client.status(&id).params.max_members;
    for _ in 0..n {
        for m in members {
            s.client.pay_installment(&id, m);
        }
        s.client.draw(&id);
    }
}

/// 5 kişi × 100 USDC: 30 USDC ücret havuzu son iki sıraya 1:2 dağılır,
/// depozitolar iade edilir ve kontratta para kalmaz.
#[test]
fn complete_cycle_distributes_fees_and_refunds_deposits() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    run_all_rounds(&s, id, &m);

    s.client.complete_cycle(&id);

    let g = s.client.status(&id);
    assert_eq!(g.status, Status::Completed);
    assert_eq!(g.fee_pool, 0);
    assert_eq!(s.usdc.balance(&s.client.address), 0);

    // Net sonuç = pot − ücret + kazanç − 5 taksit (depozito geri döndü).
    let net = [-20, -10, 0, 10, 20];
    for (i, who) in m.iter().enumerate() {
        assert_eq!(s.usdc.balance(who), START_BALANCE + net[i] * UNIT);
        assert_eq!(s.client.member(&id, who).deposit, 0);
    }
    // Sıfır toplamlı: grubun toplam parası değişmedi.
    assert_eq!(net.iter().sum::<i128>(), 0);
}

#[test]
fn cannot_complete_before_last_pot() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    for _ in 0..2 {
        for who in &m {
            s.client.pay_installment(&id, who);
        }
        s.client.draw(&id);
    }
    assert_eq!(
        s.client.try_complete_cycle(&id),
        Err(Ok(Error::CycleNotFinished))
    );

    let (forming, _) = s.form_group(&s.params(3));
    assert_eq!(
        s.client.try_complete_cycle(&forming),
        Err(Ok(Error::NotActive))
    );
}

#[test]
fn cannot_complete_twice() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    run_all_rounds(&s, id, &m);
    s.client.complete_cycle(&id);

    assert_eq!(s.client.try_complete_cycle(&id), Err(Ok(Error::NotActive)));
    assert_eq!(s.usdc.balance(&s.client.address), 0);
}

#[test]
fn interest_free_service_fee_shared_equally() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.interest_free_params(4, 2 * UNIT));
    run_all_rounds(&s, id, &m);
    s.client.complete_cycle(&id);

    // Herkes 2 USDC bedel ödedi, 8 USDC havuzdan 2 USDC geri aldı.
    for who in &m {
        assert_eq!(s.usdc.balance(who), START_BALANCE);
    }
    assert_eq!(s.usdc.balance(&s.client.address), 0);
}

#[test]
fn rounding_dust_goes_to_last_rewarded_slot() {
    let s = Setup::new();
    let mut p = s.params(3);
    // Havuz 3'e tam bölünmesin: 0. sıranın %1 ücreti 3,0000001 USDC, ağırlıklar 1:1:1.
    p.installment = 100 * UNIT + 34;
    p.fee_bps = soroban_sdk::vec![&s.env, 100, 0, 0];
    p.reward_weights = soroban_sdk::vec![&s.env, 1, 1, 1];
    let (id, m) = s.start_group(&p);
    run_all_rounds(&s, id, &m);

    let pool = s.client.status(&id).fee_pool;
    assert_ne!(pool % 3, 0);
    s.client.complete_cycle(&id);

    assert_eq!(s.usdc.balance(&s.client.address), 0);
    let share = pool / 3;
    let gain = |who: &Address| s.usdc.balance(who) - START_BALANCE;
    // m[1] ücret ödemedi: kazancı yalnızca payı. m[2] artığı da alır.
    assert_eq!(gain(&m[1]), share);
    assert_eq!(gain(&m[2]), share + pool - 3 * share);
}
