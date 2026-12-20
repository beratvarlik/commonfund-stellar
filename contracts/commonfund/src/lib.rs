//! CommonFund — Döngü modülü.
//!
//! Üyeler her dönem aynı taksiti öder, potu sırayla alır. Kontratın admin,
//! owner ya da upgrade fonksiyonu yoktur; grup parametreleri oluşturulduktan
//! sonra değiştirilemez.
#![no_std]

mod events;
mod storage;
mod types;

#[cfg(test)]
mod test;

pub use types::*;

use soroban_sdk::{contract, contractimpl, token, Address, Env, Vec};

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

    // ------------------------------------------------------------------
    // Grup kurma ve katılım
    // ------------------------------------------------------------------

    /// Yeni bir grup kurar. Kurucu otomatik olarak ilk üye olur ve 1 taksitlik
    /// katılım depozitosunu yatırır. Parametreler bir daha değiştirilemez.
    pub fn create_group(env: Env, creator: Address, params: GroupParams) -> Result<u32, Error> {
        creator.require_auth();
        validate_params(&params)?;

        let id = storage::next_group_id(&env);
        let group = Group {
            params,
            creator: creator.clone(),
            status: Status::Forming,
            members: Vec::new(&env),
            chosen_count: 0,
            start_ts: 0,
            round: 0,
            paid_this_round: 0,
            fee_pool: 0,
        };
        events::GroupCreated {
            group_id: id,
            creator: creator.clone(),
        }
        .publish(&env);
        add_member(&env, id, group, &creator)?;
        Ok(id)
    }

    /// Gruba katılır ve 1 taksitlik depozitoyu yatırır. Adres başına tek koltuk.
    pub fn join(env: Env, group_id: u32, member: Address) -> Result<(), Error> {
        member.require_auth();
        let group = storage::group(&env, group_id)?;
        add_member(&env, group_id, group, &member)
    }

    // ------------------------------------------------------------------
    // Okuma
    // ------------------------------------------------------------------

    pub fn status(env: Env, group_id: u32) -> Result<Group, Error> {
        storage::group(&env, group_id)
    }

    pub fn member(env: Env, group_id: u32, addr: Address) -> Result<Member, Error> {
        storage::member(&env, group_id, &addr)
    }
}

fn validate_params(p: &GroupParams) -> Result<(), Error> {
    let n = p.max_members;
    if p.installment <= 0 || !(2..=MAX_MEMBERS).contains(&n) || p.period_secs == 0 {
        return Err(Error::InvalidParams);
    }
    if p.grace_secs > p.period_secs {
        return Err(Error::InvalidParams);
    }
    if p.fee_bps.len() != n || p.reward_weights.len() != n {
        return Err(Error::InvalidParams);
    }
    let pot = p.installment * n as i128;
    match p.mode {
        Mode::Standard => {
            if p.service_fee != 0 {
                return Err(Error::InvalidParams);
            }
            let mut any_fee = false;
            for bps in p.fee_bps.iter() {
                if bps > MAX_FEE_BPS {
                    return Err(Error::InvalidParams);
                }
                any_fee |= bps > 0;
            }
            // Toplanan ücretin dağıtılacağı en az bir sıra olmalı.
            let weight_sum: u64 = p.reward_weights.iter().map(|w| w as u64).sum();
            if any_fee && weight_sum == 0 {
                return Err(Error::InvalidParams);
            }
        }
        Mode::InterestFree => {
            if p.fee_bps.iter().any(|bps| bps != 0) || p.reward_weights.iter().any(|w| w != 0) {
                return Err(Error::InvalidParams);
            }
            if p.service_fee < 0 || p.service_fee * BPS_DENOMINATOR > pot * MAX_FEE_BPS as i128 {
                return Err(Error::InvalidParams);
            }
        }
    }
    Ok(())
}

fn add_member(env: &Env, id: u32, mut group: Group, addr: &Address) -> Result<(), Error> {
    if group.status != Status::Forming {
        return Err(Error::NotForming);
    }
    if storage::has_member(env, id, addr) {
        return Err(Error::AlreadyMember);
    }
    if group.members.len() >= group.params.max_members {
        return Err(Error::GroupFull);
    }

    let deposit = group.params.installment;
    token::TokenClient::new(env, &storage::usdc(env)).transfer(
        addr,
        env.current_contract_address(),
        &deposit,
    );

    group.members.push_back(addr.clone());
    storage::set_member(
        env,
        id,
        addr,
        &Member {
            deposit,
            slot: NO_SLOT,
            paid_rounds: 0,
            has_won: false,
        },
    );
    storage::set_group(env, id, &group);
    storage::bump_group(env, id, &group);

    events::Joined {
        group_id: id,
        member: addr.clone(),
        deposit,
    }
    .publish(env);
    Ok(())
}
