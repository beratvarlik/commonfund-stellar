//! Kontrat testleri için ortak kurulum.
extern crate std;

use crate::{CommonFund, CommonFundClient};
use soroban_sdk::{
    testutils::Address as _,
    token::{StellarAssetClient, TokenClient},
    Address, Env,
};

pub struct Setup<'a> {
    pub env: Env,
    pub usdc: TokenClient<'a>,
    pub usdc_admin: StellarAssetClient<'a>,
    pub client: CommonFundClient<'a>,
}

impl<'a> Setup<'a> {
    pub fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();

        let issuer = Address::generate(&env);
        let sac = env.register_stellar_asset_contract_v2(issuer);
        let usdc = TokenClient::new(&env, &sac.address());
        let usdc_admin = StellarAssetClient::new(&env, &sac.address());

        let contract_id = env.register(CommonFund, (sac.address(),));
        let client = CommonFundClient::new(&env, &contract_id);

        Setup {
            env,
            usdc,
            usdc_admin,
            client,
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
}

#[test]
fn constructor_pins_usdc() {
    let s = Setup::new();
    assert_eq!(s.client.usdc(), s.usdc.address);
}
