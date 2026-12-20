//! Kefilli Güvence Modeli: kalan borç ve güvence hesapları.
//!
//! Değişmez kural: potu alan üyenin toplam güvencesi (kendi kasası + kefil
//! kasaları + pottan bekletilen pay) kalan borcundan az olamaz.
use crate::types::{Coverage, GroupParams, Member};

/// Kalan borç. Potu almamış üyenin borcu yoktur; almış üyenin borcu ödenmemiş
/// taksitlerinin toplamıdır.
pub fn required(p: &GroupParams, m: &Member) -> i128 {
    if m.has_won {
        (p.max_members - m.paid_rounds) as i128 * p.installment
    } else {
        0
    }
}

pub fn total(m: &Member) -> i128 {
    m.own_collateral + m.guaranteed + m.withheld
}

/// Kuralı bozmadan serbest bırakılabilecek güvence.
pub fn excess(p: &GroupParams, m: &Member) -> i128 {
    (total(m) - required(p, m)).max(0)
}

pub fn coverage(p: &GroupParams, m: &Member) -> Coverage {
    Coverage {
        own: m.own_collateral,
        guaranteed: m.guaranteed,
        withheld: m.withheld,
        total: total(m),
        required: required(p, m),
    }
}

/// Kalan borç kuralı. Her durum değişikliğinden sonra çağrılır; ihlal bir
/// hatadır ve işlemi geri alır.
pub fn assert_rule(p: &GroupParams, m: &Member) {
    if total(m) < required(p, m) {
        panic!("collateral rule violated");
    }
}

/// Fazla güvence varsa önce pottan bekletilen payı serbest bırakır; serbest
/// kalan tutarı döner (üyeye ödenmek üzere).
pub fn release_withheld(p: &GroupParams, m: &mut Member) -> i128 {
    let amount = excess(p, m).min(m.withheld);
    m.withheld -= amount;
    amount
}
