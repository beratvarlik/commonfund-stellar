//! Güvencelerin getiri katmanı (Blend) için soyut arayüz.
//!
//! `BlendVault` adaptörü ve test için `MockVault` (`contracts/mock-vault`)
//! aynı arayüzü uygular. Her grup vault'ta kendi hesabını (`account` =
//! grup kimliği) kullanır.
//!
//! Muhasebe sade tutulur: bir güvence işlemi başlarken grubun vault hesabı
//! tamamen çekilir (`begin`), işlem nakitle yürür, sonunda güncel güvence
//! toplamı geri yatırılır (`end`). Aradaki fark grubun getiri havuzudur ve
//! döngü sonunda zaman ağırlıklı olarak güvence sahiplerine dağıtılır.
//! Katılım depozitosu, taksitler ve ücret havuzu vault'a gitmez.
use soroban_sdk::{
    auth::{ContractContext, InvokerContractAuthEntry, SubContractInvocation},
    contractclient, vec, Address, Env, IntoVal, Symbol,
};

use crate::{
    storage,
    types::{Group, Status},
};

#[allow(dead_code)]
#[contractclient(name = "VaultClient")]
pub trait Vault {
    /// `from` adresinden `amount` USDC çeker ve (from, account) hesabına yazar.
    fn deposit(env: Env, from: Address, account: u64, amount: i128);
    /// (owner, account) hesabından `amount` USDC'yi `owner` adresine öder.
    fn withdraw(env: Env, owner: Address, account: u64, amount: i128);
    /// Hesabın getiri dahil güncel değeri.
    fn balance(env: Env, owner: Address, account: u64) -> i128;
}

/// Grubun vault hesabını nakde çevirir ve getiriyi havuza ekler.
pub fn begin(env: &Env, id: u32, group: &mut Group) {
    if !group.uses_vault || group.vault_principal == 0 {
        return;
    }
    let vault = VaultClient::new(env, &storage::vault(env).unwrap());
    let me = env.current_contract_address();
    let balance = vault.balance(&me, &(id as u64));
    if balance > 0 {
        vault.withdraw(&me, &(id as u64), &balance);
    }
    group.yield_pool += balance - group.vault_principal;
    group.vault_principal = 0;
}

/// Güncel güvence toplamını vault'a geri yatırır.
pub fn end(env: &Env, id: u32, group: &mut Group) {
    if !group.uses_vault || group.status == Status::Completed {
        return;
    }
    let mut target: i128 = 0;
    for a in group.members.iter() {
        if let Ok(m) = storage::member(env, id, &a) {
            target += m.own_collateral + m.withheld + m.guaranteed;
        }
    }
    if target > 0 {
        let vault_addr = storage::vault(env).unwrap();
        let me = env.current_contract_address();
        // Vault, USDC'yi bu kontrattan çeker: transferi önceden yetkilendir.
        env.authorize_as_current_contract(vec![
            env,
            InvokerContractAuthEntry::Contract(SubContractInvocation {
                context: ContractContext {
                    contract: storage::usdc(env),
                    fn_name: Symbol::new(env, "transfer"),
                    args: (me.clone(), vault_addr.clone(), target).into_val(env),
                },
                sub_invocations: vec![env],
            }),
        ]);
        VaultClient::new(env, &vault_addr).deposit(&me, &(id as u64), &target);
    }
    group.vault_principal = target;
}
