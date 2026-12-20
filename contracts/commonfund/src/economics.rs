//! Sıraya göre ücret ve kazanç hesapları. Hepsi saf fonksiyondur; sonuçlar
//! yalnızca değiştirilemez grup parametrelerine bağlıdır.
use crate::types::{GroupParams, Mode, BPS_DENOMINATOR};

/// Brüt pot: her turda bütün üyelerin ödediği taksitlerin toplamı.
pub fn pot(p: &GroupParams) -> i128 {
    p.installment * p.max_members as i128
}

/// `slot` sırasındaki üyenin potu alırken ödeyeceği ücret.
pub fn slot_fee(p: &GroupParams, slot: u32) -> i128 {
    match p.mode {
        Mode::Standard => pot(p) * p.fee_bps.get_unchecked(slot) as i128 / BPS_DENOMINATOR,
        Mode::InterestFree => p.service_fee,
    }
}

/// Potu `slot` turunda alan üyenin, pot sonrasında ödemesi gereken taksitlerin
/// toplamı: (n − 1 − slot) × taksit.
pub fn remaining_debt(p: &GroupParams, slot: u32) -> i128 {
    (p.max_members - 1 - slot) as i128 * p.installment
}

/// Döngü boyunca toplanacak ücret havuzu.
pub fn total_fees(p: &GroupParams) -> i128 {
    (0..p.max_members).map(|s| slot_fee(p, s)).sum()
}

fn weight_sum(p: &GroupParams) -> i128 {
    p.reward_weights.iter().map(|w| w as i128).sum()
}

/// `slot` sırasının döngü sonunda ücret havuzundan alacağı pay. Standart modda
/// `reward_weights` oranında, faizsiz modda eşit bölünür. Yuvarlama artığı son
/// pay sahibine gider (bkz. `complete_cycle`).
pub fn expected_reward(p: &GroupParams, slot: u32) -> i128 {
    reward_share(p, total_fees(p), slot)
}

/// `pool` tutarındaki havuzdan `slot` sırasına düşen pay (artık hariç).
pub fn reward_share(p: &GroupParams, pool: i128, slot: u32) -> i128 {
    match p.mode {
        Mode::Standard => {
            let sum = weight_sum(p);
            if sum == 0 {
                0
            } else {
                pool * p.reward_weights.get_unchecked(slot) as i128 / sum
            }
        }
        Mode::InterestFree => pool / p.max_members as i128,
    }
}

/// Sıra ücret havuzundan pay alıyor mu?
pub fn receives_reward(p: &GroupParams, slot: u32) -> bool {
    match p.mode {
        Mode::Standard => p.reward_weights.get_unchecked(slot) > 0,
        Mode::InterestFree => true,
    }
}

/// Potu alanın ücretinden kefillere gidecek toplam pay: ücret ×
/// `guarantor_share_bps` × (kefillerin karşıladığı borç / kalan borç).
pub fn guarantor_fee(p: &GroupParams, fee: i128, guaranteed: i128, debt: i128) -> i128 {
    if p.mode != Mode::Standard || fee == 0 || guaranteed == 0 || debt == 0 {
        return 0;
    }
    fee * p.guarantor_share_bps as i128 * guaranteed.min(debt) / (BPS_DENOMINATOR * debt)
}
