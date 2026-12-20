//! Temerrüt: ödenmeyen taksitin güvencelerden tahsil edilmesi ve ceza.
//!
//! Tahsilat sırası (potu almış üye): pottan bekletilen pay → kendi kasası →
//! kefil kasaları (kefillik oranında). Potu henüz almamış üyenin kefile
//! borcu yoktur: önce kendi kasası, sonra katılım depozitosu; yetmeyen kısım
//! grubun likit tamponundan karşılanır ve üyenin potundan geri alınır.
use soroban_sdk::{token, Address, Env};

use crate::{
    collateral, events, storage,
    types::{Error, Group, Member, BPS_DENOMINATOR},
};

/// Ceza: taksitin %10'u.
pub const PENALTY_BPS: i128 = 1_000;
/// Tahsilatı tetikleyene giden ödül: tahsil edilen cezanın %25'i.
pub const LIQUIDATOR_REWARD_BPS: i128 = 2_500;

pub struct Outcome {
    pub collected: i128,
    pub arrears: i128,
    pub penalty: i128,
    pub reward: i128,
}

/// Likit tampon: depozitolar + ücret havuzu − tampondan kullanılan.
fn buffer_available(env: &Env, id: u32, group: &Group) -> i128 {
    let deposits: i128 = group
        .members
        .iter()
        .map(|a| storage::member(env, id, &a).map(|m| m.deposit).unwrap_or(0))
        .sum();
    deposits + group.fee_pool - group.buffer_used
}

fn take(from: &mut i128, want: &mut i128) -> i128 {
    let amount = (*from).min(*want).max(0);
    *from -= amount;
    *want -= amount;
    amount
}

/// Kefil kasalarından, kefillik oranında `amount` keser.
fn take_from_guarantors(env: &Env, id: u32, addr: &Address, m: &mut Member, amount: i128) {
    if amount == 0 {
        return;
    }
    let total = m.guaranteed;
    let count = m.guarantors.len();
    let mut taken = 0;
    for (i, g) in m.guarantors.clone().iter().enumerate() {
        let current = storage::guarantee(env, id, addr, &g);
        let share = if i as u32 + 1 == count {
            amount - taken
        } else {
            amount * current / total
        }
        .min(current);
        taken += share;
        storage::set_guarantee(env, id, addr, &g, current - share);
        storage::set_guarantee_total(env, &g, storage::guarantee_total(env, &g) - share);
        if current == share {
            if let Some(idx) = m.guarantors.first_index_of(&g) {
                m.guarantors.remove(idx);
            }
        }
        events::GuarantorCharged {
            group_id: id,
            borrower: addr.clone(),
            guarantor: g,
            amount: share,
        }
        .publish(env);
    }
    m.guaranteed -= taken;
}

pub fn liquidate(
    env: &Env,
    id: u32,
    group: &mut Group,
    addr: &Address,
    caller: &Address,
) -> Result<Outcome, Error> {
    let p = group.params.clone();
    let mut m = storage::member(env, id, addr)?;
    if m.paid_rounds > group.round {
        return Err(Error::AlreadyPaid);
    }
    let due = group.start_ts + (group.round as u64 + 1) * p.period_secs;
    if env.ledger().timestamp() <= due + p.grace_secs {
        return Err(Error::NotLate);
    }

    // 1) Taksit
    let mut want = p.installment;
    let mut arrears = 0;
    if m.has_won {
        take(&mut m.withheld, &mut want);
        take(&mut m.own_collateral, &mut want);
        let from_guarantors = want.min(m.guaranteed);
        take_from_guarantors(env, id, addr, &mut m, from_guarantors);
        want -= from_guarantors;
        // Kural gereği güvence kalan borcu, dolayısıyla taksiti karşılar.
        if want > 0 {
            panic!("collateral rule violated");
        }
    } else {
        take(&mut m.own_collateral, &mut want);
        let from_deposit = take(&mut m.deposit, &mut want);
        if want > 0 {
            // Depozitonun kullanılan kısmı artık tamponda değil.
            if buffer_available(env, id, group) - from_deposit < want {
                return Err(Error::InsufficientBuffer);
            }
            arrears = want;
            m.arrears += want;
            group.buffer_used += want;
        }
    }
    m.paid_rounds += 1;
    m.missed += 1;

    // Güven Pasaportu: temerrüt itibarı sıfırlar.
    let mut rep = storage::reputation(env, addr);
    rep.defaults += 1;
    rep.cycles_completed = 0;
    rep.on_time_repaid = 0;
    storage::set_reputation(env, addr, &rep);
    group.paid_this_round += 1;

    // 2) Ceza: depozito, sonra kuralı bozmayacak fazla güvence. Tahsil
    // edilemeyen ceza düşer.
    let mut want = p.installment * PENALTY_BPS / BPS_DENOMINATOR;
    let mut penalty = take(&mut m.deposit, &mut want);
    let mut spare = collateral::excess(group, &m);
    let mut from_own = m.own_collateral.min(spare).min(want);
    m.own_collateral -= from_own;
    spare -= from_own;
    want -= from_own;
    let from_withheld = m.withheld.min(spare).min(want);
    m.withheld -= from_withheld;
    from_own += from_withheld;
    penalty += from_own;
    collateral::assert_rule(group, &m);
    storage::set_member(env, id, addr, &m);

    let reward = penalty * LIQUIDATOR_REWARD_BPS / BPS_DENOMINATOR;
    group.fee_pool += penalty - reward;
    if reward > 0 {
        token::TokenClient::new(env, &storage::usdc(env)).transfer(
            &env.current_contract_address(),
            caller,
            &reward,
        );
    }

    Ok(Outcome {
        collected: p.installment - arrears,
        arrears,
        penalty,
        reward,
    })
}
