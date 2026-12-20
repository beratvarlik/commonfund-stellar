//! MockVault — Blend yerine geçen test vault'u.
//!
//! CommonFund'un `Vault` arayüzünü uygular: (sahip, hesap) çiftine göre
//! USDC tutar ve sabit yıllık oranla (`apy_bps`) basit getiri biriktirir.
//! Getiri, vault'a önceden yatırılmış rezervden ödenir. Yalnızca test ve
//! demo içindir; gerçek ağda `BlendVault` adaptörü kullanılır.
#![no_std]

mod contract;
pub use contract::*;

#[cfg(test)]
mod test {
    extern crate std;
    use crate::*;
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::{token, Address, Env};

    const UNIT: i128 = 10_000_000;

    #[test]
    fn accrues_simple_yield() {
        let env = Env::default();
        env.mock_all_auths();
        let sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let admin = token::StellarAssetClient::new(&env, &sac.address());
        let vault_id = env.register(MockVault, (sac.address(), 600u32));
        let vault = MockVaultClient::new(&env, &vault_id);
        let user = Address::generate(&env);
        admin.mint(&user, &(1_000 * UNIT));
        admin.mint(&vault_id, &(100 * UNIT)); // getiri rezervi

        vault.deposit(&user, &7, &(1_000 * UNIT));
        env.ledger().set_timestamp(YEAR_SECS as u64);
        // %6 yıllık → 60 USDC.
        assert_eq!(vault.balance(&user, &7), 1_060 * UNIT);
        vault.withdraw(&user, &7, &(1_060 * UNIT));
        assert_eq!(vault.balance(&user, &7), 0);
        assert_eq!(
            vault.try_withdraw(&user, &7, &1),
            Err(Ok(VaultError::InsufficientBalance))
        );
    }
}
