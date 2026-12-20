//! CommonFund — Döngü modülü.
//!
//! Üyeler her dönem aynı taksiti öder, potu sırayla alır. Kontratın admin,
//! owner ya da upgrade fonksiyonu yoktur; grup parametreleri oluşturulduktan
//! sonra değiştirilemez.
#![no_std]

mod storage;

#[cfg(test)]
mod test;

use soroban_sdk::{contract, contractimpl, Address, Env};

#[contract]
pub struct CommonFund;

#[contractimpl]
impl CommonFund {
    /// Deploy anında bir kez çağrılır. Teminat ve taksit için kabul edilen tek
    /// token (USDC) burada sabitlenir; sonradan değiştirilemez.
    pub fn __constructor(env: Env, usdc: Address) {
        storage::set_usdc(&env, &usdc);
    }

    /// Kontratın kabul ettiği USDC token adresi.
    pub fn usdc(env: Env) -> Address {
        storage::usdc(&env)
    }
}
