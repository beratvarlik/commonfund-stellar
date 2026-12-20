//! Güven Pasaportu testleri.
use super::*;
use crate::Reputation;
use soroban_sdk::testutils::Ledger;

fn run_cycle(s: &Setup, id: u32, m: &[Address]) {
    let n = m.len();
    for _ in 0..n {
        s.pay_all_except(id, m, &[]);
        s.client.draw(&id);
    }
    s.client.complete_cycle(&id);
}

#[test]
fn clean_cycle_builds_reputation() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    run_cycle(&s, id, &m);

    // m[0] potu 1. turda aldı, sonraki 2 taksiti vadesinde ödedi.
    assert_eq!(
        s.client.reputation(&m[0]),
        Reputation {
            cycles_completed: 1,
            on_time_repaid: 2 * INSTALLMENT,
            defaults: 0,
        }
    );
    // Son sıradakinin pot sonrası borcu yoktu.
    assert_eq!(s.client.reputation(&m[2]).on_time_repaid, 0);
    assert_eq!(s.client.reputation(&m[2]).cycles_completed, 1);

    // İkinci döngü birikir.
    let id2 = s.client.create_group(&m[0], &s.params(3));
    s.client.join(&id2, &m[1]);
    s.client.join(&id2, &m[2]);
    for (i, who) in m.iter().enumerate() {
        s.client.choose_slot(&id2, who, &(i as u32));
    }
    run_cycle(&s, id2, &m);
    assert_eq!(s.client.reputation(&m[0]).cycles_completed, 2);
}

#[test]
fn late_payment_is_not_on_time() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    s.pay_all_except(id, &m, &[]);
    s.client.draw(&id);

    // Vade geçti ama tahsil edilmeden ödendi: borç kapanır, itibar kazanılmaz.
    let due = s.client.round_due(&id);
    s.env.ledger().set_timestamp(due + 1);
    s.pay_all_except(id, &m, &[]);
    assert_eq!(s.client.reputation(&m[0]).on_time_repaid, 0);
}

#[test]
fn default_resets_reputation() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(3));
    run_cycle(&s, id, &m);
    assert_eq!(s.client.reputation(&m[0]).cycles_completed, 1);

    let (id2, m2) = {
        let id2 = s.client.create_group(&m[0], &s.params(3));
        s.client.join(&id2, &m[1]);
        s.client.join(&id2, &m[2]);
        for (i, who) in m.iter().enumerate() {
            s.client.choose_slot(&id2, who, &(i as u32));
        }
        (id2, m.clone())
    };
    s.pay_all_except(id2, &m2, &[]);
    s.client.draw(&id2);
    s.pay_all_except(id2, &m2, &[&m2[0]]);
    s.pass_grace(id2);
    s.client.liquidate_missed(&id2, &m2[0], &s.user(0));

    assert_eq!(
        s.client.reputation(&m2[0]),
        Reputation {
            cycles_completed: 0,
            on_time_repaid: 0,
            defaults: 1,
        }
    );

    // Temerrüde düşen döngüyü tamamlasa da bu döngü sayılmaz.
    s.client.draw(&id2);
    s.pay_all_except(id2, &m2, &[]);
    s.client.draw(&id2);
    s.client.complete_cycle(&id2);
    assert_eq!(s.client.reputation(&m2[0]).cycles_completed, 0);
    assert_eq!(s.client.reputation(&m2[1]).cycles_completed, 2);
}

#[test]
fn prepay_counts_as_on_time() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(4));
    s.pay_all_except(id, &m, &[]);
    s.client.draw(&id);
    s.client.prepay_all(&id, &m[0]);
    assert_eq!(s.client.reputation(&m[0]).on_time_repaid, 3 * INSTALLMENT);
}
