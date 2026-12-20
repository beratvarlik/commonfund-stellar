//! Kefilli Güvence Modeli: kalan borç ve güvence hesapları.
//!
//! Değişmez kural: potu alan üyenin sayılan güvencesi (kendi kasası + kefil
//! kasaları + pottan bekletilen pay) kalan borcundan az olamaz. Güvenceler
//! vault'ta (Blend) duruyorsa %95 değerle sayılır.
use crate::types::{Coverage, Group, Member, BPS_DENOMINATOR};

/// Vault'taki varlıkların güvence hesabındaki değeri.
pub const VAULT_HAIRCUT_BPS: i128 = 9_500;

pub fn haircut_bps(g: &Group) -> i128 {
    if g.uses_vault {
        VAULT_HAIRCUT_BPS
    } else {
        BPS_DENOMINATOR
    }
}

/// Kalan borç. Potu almamış üyenin borcu yoktur; almış üyenin borcu ödenmemiş
/// taksitlerinin toplamıdır.
pub fn required(g: &Group, m: &Member) -> i128 {
    if m.has_won {
        (g.params.max_members - m.paid_rounds) as i128 * g.params.installment
    } else {
        0
    }
}

/// Güvencelerin anapara toplamı.
pub fn total(m: &Member) -> i128 {
    m.own_collateral + m.guaranteed + m.withheld
}

/// Güvencenin kural için sayılan değeri.
pub fn counted(g: &Group, m: &Member) -> i128 {
    total(m) * haircut_bps(g) / BPS_DENOMINATOR
}

/// Kalan borcu karşılamak için gereken asgari anapara (yukarı yuvarlanır).
pub fn principal_needed(g: &Group, m: &Member) -> i128 {
    let h = haircut_bps(g);
    (required(g, m) * BPS_DENOMINATOR + h - 1) / h
}

/// Kuralı bozmadan serbest bırakılabilecek anapara.
pub fn excess(g: &Group, m: &Member) -> i128 {
    (total(m) - principal_needed(g, m)).max(0)
}

pub fn coverage(g: &Group, m: &Member) -> Coverage {
    Coverage {
        own: m.own_collateral,
        guaranteed: m.guaranteed,
        withheld: m.withheld,
        total: counted(g, m),
        required: required(g, m),
    }
}

/// Kalan borç kuralı. Her durum değişikliğinden sonra çağrılır; ihlal bir
/// hatadır ve işlemi geri alır.
pub fn assert_rule(g: &Group, m: &Member) {
    if counted(g, m) < required(g, m) {
        panic!("collateral rule violated");
    }
}

/// Fazla güvence varsa önce pottan bekletilen payı serbest bırakır; serbest
/// kalan tutarı döner (üyeye ödenmek üzere).
pub fn release_withheld(g: &Group, m: &mut Member) -> i128 {
    let amount = excess(g, m).min(m.withheld);
    m.withheld -= amount;
    amount
}
