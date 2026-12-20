//! Kontrat testleri için ortak kurulum.
extern crate std;

mod collateral;
mod complete;
mod default;
mod group;
mod guarantee;
mod liquidation;
mod lottery;
#[path = "../../../mock-vault/src/contract.rs"]
mod mock_vault;
mod reputation;
mod rounds;
mod slots;
mod vault;

use crate::{CommonFund, CommonFundClient, GroupParams, Mode};
use soroban_sdk::{
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, Env, Vec,
};

/// USDC 7 ondalıklıdır.
pub const UNIT: i128 = 10_000_000;
pub const INSTALLMENT: i128 = 100 * UNIT;
pub const PERIOD: u64 = 60;
pub const GRACE: u64 = 30;

pub struct Setup<'a> {
    pub env: Env,
    pub usdc: TokenClient<'a>,
    pub usdc_admin: StellarAssetClient<'a>,
    pub client: CommonFundClient<'a>,
    pub vault: Option<Address>,
}

impl<'a> Setup<'a> {
    pub fn new() -> Self {
        Self::build(None)
    }

    /// Güvenceleri `apy_bps` yıllık getirili MockVault'ta tutan kurulum.
    /// Vault'a getiri ödemesi için 1 000 000 USDC rezerv yatırılır.
    pub fn with_vault(apy_bps: u32) -> Self {
        Self::build(Some(apy_bps))
    }

    fn build(vault_apy: Option<u32>) -> Self {
        let env = Env::default();
        env.mock_all_auths();

        let issuer = Address::generate(&env);
        let sac = env.register_stellar_asset_contract_v2(issuer);
        let usdc = TokenClient::new(&env, &sac.address());
        let usdc_admin = StellarAssetClient::new(&env, &sac.address());

        let vault = vault_apy.map(|apy| {
            let id = env.register(mock_vault::MockVault, (sac.address(), apy));
            usdc_admin.mint(&id, &(1_000_000 * UNIT));
            id
        });
        let contract_id = env.register(CommonFund, (sac.address(), vault.clone()));
        let client = CommonFundClient::new(&env, &contract_id);

        Setup {
            env,
            usdc,
            usdc_admin,
            client,
            vault,
        }
    }

    /// Bakiyesi olan yeni bir kullanıcı üretir.
    pub fn user(&self, balance: i128) -> Address {
        let user = Address::generate(&self.env);
        if balance > 0 {
            self.usdc_admin.mint(&user, &balance);
        }
        user
    }

    /// `n` kişilik grup kurar, herkes katılır; sıra seçilmez.
    pub fn form_group(&self, params: &GroupParams) -> (u32, std::vec::Vec<Address>) {
        let members: std::vec::Vec<Address> = (0..params.max_members)
            .map(|_| self.user(10_000 * UNIT))
            .collect();
        let id = self.client.create_group(&members[0], params);
        for m in &members[1..] {
            self.client.join(&id, m);
        }
        (id, members)
    }

    /// Grubu kurar ve i. üyeye i. sırayı verir; döngü başlar.
    pub fn start_group(&self, params: &GroupParams) -> (u32, std::vec::Vec<Address>) {
        let (id, members) = self.form_group(params);
        for (i, m) in members.iter().enumerate() {
            self.client.choose_slot(&id, m, &(i as u32));
        }
        (id, members)
    }

    /// Bütün üyeler bu turun taksitini öder (`skip` hariç).
    pub fn pay_all_except(&self, id: u32, members: &[Address], skip: &[&Address]) {
        for m in members {
            if !skip.contains(&m) {
                self.client.pay_installment(&id, m);
            }
        }
    }

    /// Zamanı şu anki turun son ödeme tarihi + ek süre sonrasına taşır.
    pub fn pass_grace(&self, id: u32) {
        use soroban_sdk::testutils::Ledger;
        let due = self.client.round_due(&id);
        self.env.ledger().set_timestamp(due + GRACE + 1);
    }

    /// Dokümandaki örneğe benzeyen standart parametreler: 1. sıra %4,
    /// (n ≥ 4 ise) 2. sıra %2 öder; ücretler son iki sıraya 1:2 dağılır.
    pub fn params(&self, n: u32) -> GroupParams {
        let mut fee_bps = Vec::new(&self.env);
        let mut reward_weights = Vec::new(&self.env);
        for i in 0..n {
            fee_bps.push_back(match i {
                0 => 400,
                1 if n >= 4 => 200,
                _ => 0,
            });
            reward_weights.push_back(if i == n - 1 {
                2
            } else if i == n - 2 && n >= 4 {
                1
            } else {
                0
            });
        }
        GroupParams {
            installment: INSTALLMENT,
            max_members: n,
            period_secs: PERIOD,
            grace_secs: GRACE,
            mode: Mode::Standard,
            fee_bps,
            reward_weights,
            service_fee: 0,
            guarantor_share_bps: 5_000,
        }
    }

    pub fn interest_free_params(&self, n: u32, service_fee: i128) -> GroupParams {
        let mut zeros = Vec::new(&self.env);
        for _ in 0..n {
            zeros.push_back(0u32);
        }
        GroupParams {
            installment: INSTALLMENT,
            max_members: n,
            period_secs: PERIOD,
            grace_secs: GRACE,
            mode: Mode::InterestFree,
            fee_bps: zeros.clone(),
            reward_weights: zeros,
            service_fee,
            guarantor_share_bps: 0,
        }
    }
}

#[test]
fn constructor_pins_usdc() {
    let s = Setup::new();
    assert_eq!(s.client.usdc(), s.usdc.address);
}
