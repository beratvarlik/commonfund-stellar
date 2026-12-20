//! Temerrüt senaryoları. İlk senaryo dokümandaki canlı demonun kendisidir:
//! 2. dönemde potu alan üye ödemeyi bırakır, taksitler tahsil edilir, grup
//! kesintisiz devam eder.
use super::*;
use crate::Error;

const START_BALANCE: i128 = 10_000 * UNIT;

/// Kalan borç kuralını bütün üyeler için doğrular.
fn assert_rule(s: &Setup, id: u32, members: &[Address]) {
    for who in members {
        let c = s.client.coverage(&id, who);
        assert!(c.total >= c.required, "rule broken: {c:?}");
    }
}

fn sum_balances(s: &Setup, who: &[&Address]) -> i128 {
    who.iter().map(|a| s.usdc.balance(a)).sum()
}

/// Turu oynatır: `skip` dışındakiler öder, ek süre geçer, `skip` tahsil
/// edilir, pot dağıtılır. Her adımdan sonra kural doğrulanır.
fn play_round(s: &Setup, id: u32, m: &[Address], skip: &[&Address], keeper: &Address) {
    s.pay_all_except(id, m, skip);
    assert_rule(s, id, m);
    if !skip.is_empty() {
        s.pass_grace(id);
        for who in skip {
            s.client.liquidate_missed(&id, who, keeper);
            assert_rule(s, id, m);
        }
    }
    s.client.draw(&id);
    assert_rule(s, id, m);
}

#[test]
fn second_round_winner_stops_paying_and_group_continues() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    let keeper = s.user(0);
    let kefil = s.user(START_BALANCE);
    let all: std::vec::Vec<&Address> = m.iter().chain([&keeper, &kefil]).collect();
    // Grup dışındaki herkesin parası + kontrattaki depozitolar.
    let total_before = sum_balances(&s, &all) + s.usdc.balance(&s.client.address);

    // Mehmet (m[1]) 2. dönemde potu alır; 100 USDC kefili var.
    let mehmet = &m[1];
    s.client.guarantee(&id, &kefil, mehmet, &(100 * UNIT));

    play_round(&s, id, &m, &[], &keeper);
    play_round(&s, id, &m, &[], &keeper);
    let c = s.client.coverage(&id, mehmet);
    assert_eq!(
        (c.required, c.guaranteed, c.withheld),
        (300 * UNIT, 100 * UNIT, 200 * UNIT)
    );

    // Mehmet ödemeyi bırakır: kalan 3 taksit güvencelerinden tahsil edilir.
    for round in 2..5u32 {
        play_round(&s, id, &m, &[mehmet], &keeper);
        assert_eq!(s.client.status(&id).round, round + 1);
    }

    let mm = s.client.member(&id, mehmet);
    assert_eq!(mm.missed, 3);
    assert_eq!(mm.paid_rounds, 5);
    // Önce bekletilen pay (200), sonra kefil (100) tükendi.
    assert_eq!((mm.withheld, mm.guaranteed), (0, 0));
    assert_eq!(s.client.guarantee_of(&id, mehmet, &kefil), 0);
    // Her temerrütte 10 USDC ceza depozitodan; Bekçi'ye 3 × 2,5.
    assert_eq!(mm.deposit, 70 * UNIT);
    assert_eq!(s.usdc.balance(&keeper), 75_000_000);

    // Döngü normal kapanır, kontratta para kalmaz, para yoktan var olmaz.
    s.client.complete_cycle(&id);
    assert_eq!(s.usdc.balance(&s.client.address), 0);
    assert_eq!(sum_balances(&s, &all), total_before);

    // Diğer üyeler hiçbir kayıp yaşamadı: sıraya göre ücret/kazanç ve
    // cezalardan gelen pay dışında başladıkları yerdeler.
    for (i, who) in m.iter().enumerate() {
        if i == 1 {
            continue;
        }
        assert!(s.usdc.balance(who) >= START_BALANCE - 20 * UNIT);
    }
    // Kefil verdiği 100'ü kaybetti, ücretten pay aldı.
    assert_eq!(
        s.usdc.balance(&kefil),
        START_BALANCE - 100 * UNIT + 16_666_666
    );
}

/// Pot alındıktan sonra ilk tur kaçırılır.
fn winner_misses(s: &Setup, setup: impl Fn(u32, &[Address])) -> (u32, std::vec::Vec<Address>) {
    let (id, m) = s.start_group(&s.params(5));
    setup(id, &m);
    s.pay_all_except(id, &m, &[]);
    s.client.draw(&id);
    s.pay_all_except(id, &m, &[&m[0]]);
    s.pass_grace(id);
    s.client.liquidate_missed(&id, &m[0], &s.user(0));
    assert_rule(s, id, &m);
    (id, m)
}

#[test]
fn collects_from_withheld_share_first() {
    let s = Setup::new();
    let (id, m) = winner_misses(&s, |_, _| {});
    let c = s.client.coverage(&id, &m[0]);
    assert_eq!((c.withheld, c.own, c.required), (300 * UNIT, 0, 300 * UNIT));
}

#[test]
fn collects_from_own_vault() {
    let s = Setup::new();
    let (id, m) = winner_misses(&s, |id, m| {
        s.client.deposit_collateral(&id, &m[0], &(400 * UNIT));
    });
    let c = s.client.coverage(&id, &m[0]);
    assert_eq!((c.withheld, c.own, c.required), (0, 300 * UNIT, 300 * UNIT));
}

#[test]
fn collects_from_guarantor_vault() {
    let s = Setup::new();
    let kefil = s.user(START_BALANCE);
    let (id, m) = winner_misses(&s, |id, m| {
        s.client.guarantee(&id, &kefil, &m[0], &(400 * UNIT));
    });
    let c = s.client.coverage(&id, &m[0]);
    assert_eq!((c.guaranteed, c.required), (300 * UNIT, 300 * UNIT));
    assert_eq!(s.client.guarantee_of(&id, &m[0], &kefil), 300 * UNIT);
    assert_eq!(s.client.guarantee_total(&kefil), 300 * UNIT);
}

#[test]
fn collection_order_withheld_then_own_then_guarantor() {
    let s = Setup::new();
    let kefil = s.user(START_BALANCE);
    let (id, m) = winner_misses(&s, |id, m| {
        s.client.deposit_collateral(&id, &m[0], &(50 * UNIT));
        s.client.guarantee(&id, &kefil, &m[0], &(300 * UNIT));
    });
    // 400 borç: 50 kendi + 300 kefil + 50 bekletilen. İlk taksit 50
    // bekletilenden + 50 kendi kasasından; kefile dokunulmaz.
    let c = s.client.coverage(&id, &m[0]);
    assert_eq!((c.withheld, c.own, c.guaranteed), (0, 0, 300 * UNIT));

    // İkinci temerrüt kefilden.
    s.client.draw(&id);
    s.pay_all_except(id, &m, &[&m[0]]);
    s.pass_grace(id);
    s.client.liquidate_missed(&id, &m[0], &s.user(0));
    assert_eq!(s.client.coverage(&id, &m[0]).guaranteed, 200 * UNIT);
    assert_rule(&s, id, &m);
}

#[test]
fn guarantors_charged_pro_rata() {
    let s = Setup::new();
    let a = s.user(START_BALANCE);
    let b = s.user(START_BALANCE);
    let (id, m) = winner_misses(&s, |id, m| {
        s.client.guarantee(&id, &a, &m[0], &(300 * UNIT));
        s.client.guarantee(&id, &b, &m[0], &(100 * UNIT));
    });
    assert_eq!(s.client.guarantee_of(&id, &m[0], &a), 225 * UNIT);
    assert_eq!(s.client.guarantee_of(&id, &m[0], &b), 75 * UNIT);
}

/// Potu almamış üyenin temerrüdü: depozito, sonra tampon; tampondan alınan
/// kendi potundan geri kesilir. Kefiller sorumlu tutulmaz.
#[test]
fn non_winner_default_is_recovered_from_own_pot() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(5));
    let keeper = s.user(0);
    let kefil = s.user(START_BALANCE);
    s.client.guarantee(&id, &kefil, &m[4], &(100 * UNIT));
    let last = &m[4];

    // 0. tur: depozitodan.
    play_round(&s, id, &m, &[last], &keeper);
    assert_eq!(s.client.member(&id, last).deposit, 0);
    // 1. tur: tampondan, borç olarak.
    play_round(&s, id, &m, &[last], &keeper);
    assert_eq!(s.client.member(&id, last).arrears, 100 * UNIT);
    assert_eq!(s.client.status(&id).buffer_used, 100 * UNIT);
    assert_eq!(s.client.guarantee_of(&id, last, &kefil), 100 * UNIT);

    // Sonra düzenli öder; potundan 100 düşülür, tampon kapanır.
    play_round(&s, id, &m, &[], &keeper);
    play_round(&s, id, &m, &[], &keeper);
    let before = s.usdc.balance(last);
    s.pay_all_except(id, &m, &[]);
    s.client.draw(&id);
    assert_eq!(s.usdc.balance(last), before - INSTALLMENT + 400 * UNIT);
    assert_eq!(s.client.status(&id).buffer_used, 0);
    assert_eq!(s.client.member(&id, last).arrears, 0);

    s.client.complete_cycle(&id);
    s.client.release_guarantee(&id, &kefil, last);
    assert_eq!(s.usdc.balance(&s.client.address), 0);
}

#[test]
fn liquidation_needs_buffer() {
    let s = Setup::new();
    let (id, m) = s.start_group(&s.params(2));
    let keeper = s.user(0);
    // İki kişilik grupta herkes kaçırırsa tampon (2 depozito) iki turu
    // karşılar, üçüncüsünü karşılayamaz.
    s.pass_grace(id);
    s.client.liquidate_missed(&id, &m[0], &keeper);
    s.client.liquidate_missed(&id, &m[1], &keeper);
    s.client.draw(&id);
    s.pass_grace(id);
    assert_eq!(
        s.client.try_liquidate_missed(&id, &m[1], &keeper),
        Err(Ok(Error::InsufficientBuffer))
    );
}
