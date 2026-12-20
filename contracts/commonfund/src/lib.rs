//! CommonFund — Döngü modülü.
//!
//! Üyeler her dönem aynı taksiti öder, potu sırayla alır. Kontratın admin,
//! owner ya da upgrade fonksiyonu yoktur; grup parametreleri oluşturulduktan
//! sonra değiştirilemez.
#![no_std]

mod collateral;
mod economics;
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
    // Sıra seçimi
    // ------------------------------------------------------------------

    /// Üye potu almak istediği sırayı (0 = ilk tur) seçer ya da seçimini
    /// değiştirir. Aynı sırayı birden fazla üye isteyebilir; bütün üyeler
    /// katılıp her sıranın tek sahibi olduğunda döngü kendiliğinden başlar.
    pub fn choose_slot(env: Env, group_id: u32, member: Address, slot: u32) -> Result<(), Error> {
        member.require_auth();
        let mut group = storage::group(&env, group_id)?;
        if group.status != Status::Forming {
            return Err(Error::NotForming);
        }
        let mut m = storage::member(&env, group_id, &member)?;
        if slot >= group.params.max_members {
            return Err(Error::InvalidSlot);
        }
        if m.slot == slot {
            return Ok(());
        }

        if m.slot == NO_SLOT {
            group.chosen_count += 1;
        } else {
            let mut old = storage::slot_claims(&env, group_id, m.slot);
            if let Some(i) = old.first_index_of(&member) {
                old.remove(i);
            }
            storage::set_slot_claims(&env, group_id, m.slot, &old);
        }
        let mut claims = storage::slot_claims(&env, group_id, slot);
        claims.push_back(member.clone());
        storage::set_slot_claims(&env, group_id, slot, &claims);

        m.slot = slot;
        storage::set_member(&env, group_id, &member, &m);
        events::SlotChosen {
            group_id,
            member,
            slot,
        }
        .publish(&env);

        try_start(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
        storage::bump_group(&env, group_id, &group);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Taksit ve pot
    // ------------------------------------------------------------------

    /// Üye bu turun taksitini öder. Her tur her üye tam bir taksit öder.
    pub fn pay_installment(env: Env, group_id: u32, member: Address) -> Result<(), Error> {
        member.require_auth();
        let mut group = active_group(&env, group_id)?;
        let mut m = storage::member(&env, group_id, &member)?;
        if m.paid_rounds > group.round {
            return Err(Error::AlreadyPaid);
        }

        let amount = group.params.installment;
        token::TokenClient::new(&env, &storage::usdc(&env)).transfer(
            &member,
            env.current_contract_address(),
            &amount,
        );
        m.paid_rounds += 1;
        group.paid_this_round += 1;

        // Kalan borç azaldı: fazla kalan bekletilen pay üyeye döner.
        let released = collateral::release_withheld(&group.params, &mut m);
        if released > 0 {
            token::TokenClient::new(&env, &storage::usdc(&env)).transfer(
                &env.current_contract_address(),
                &member,
                &released,
            );
        }
        collateral::assert_rule(&group.params, &m);

        storage::set_member(&env, group_id, &member, &m);
        storage::set_group(&env, group_id, &group);
        storage::bump_group(&env, group_id, &group);
        events::InstallmentPaid {
            group_id,
            round: group.round,
            member,
            amount,
        }
        .publish(&env);
        Ok(())
    }

    /// Turu kapatır: bütün taksitler ödendiyse potu sıranın sahibine öder,
    /// ücreti havuza ayırır ve bir sonraki tura geçer. Herkes çağırabilir;
    /// sonuç çağıranın kimliğine bağlı değildir.
    pub fn draw(env: Env, group_id: u32) -> Result<(), Error> {
        let mut group = active_group(&env, group_id)?;
        let n = group.params.max_members;
        if group.paid_this_round < n {
            return Err(Error::RoundNotFunded);
        }

        let round = group.round;
        let winner = storage::slot_owner(&env, group_id, round).unwrap();
        let pot = economics::pot(&group.params);
        let fee = economics::slot_fee(&group.params, round);
        let payout = pot - fee;

        // Kalan borç kuralı: kendi kasası + kefiller yetmezse eksik kısım
        // pottan bekletilir.
        let mut w = storage::member(&env, group_id, &winner)?;
        w.has_won = true;
        let shortfall = collateral::required(&group.params, &w) - collateral::total(&w);
        let withheld = shortfall.clamp(0, payout);
        w.withheld += withheld;
        if collateral::total(&w) < collateral::required(&group.params, &w) {
            return Err(Error::InsufficientCollateral);
        }
        collateral::assert_rule(&group.params, &w);
        storage::set_member(&env, group_id, &winner, &w);

        group.fee_pool += fee;
        group.round += 1;
        group.paid_this_round = 0;
        storage::set_group(&env, group_id, &group);
        storage::bump_group(&env, group_id, &group);

        token::TokenClient::new(&env, &storage::usdc(&env)).transfer(
            &env.current_contract_address(),
            &winner,
            &(payout - withheld),
        );
        events::PotPaid {
            group_id,
            round,
            winner,
            payout,
            fee,
            withheld,
        }
        .publish(&env);
        Ok(())
    }

    /// Bütün potlar dağıtıldıktan sonra döngüyü kapatır: ücret havuzunu
    /// sıralara dağıtır ve katılım depozitolarını iade eder. Herkes çağırabilir.
    pub fn complete_cycle(env: Env, group_id: u32) -> Result<(), Error> {
        let mut group = storage::group(&env, group_id)?;
        if group.status != Status::Active {
            return Err(Error::NotActive);
        }
        let n = group.params.max_members;
        if group.round < n {
            return Err(Error::CycleNotFinished);
        }

        let pool = group.fee_pool;
        let mut shares = Vec::new(&env);
        let mut distributed: i128 = 0;
        let mut dust_slot = 0;
        for slot in 0..n {
            let share = economics::reward_share(&group.params, pool, slot);
            if economics::receives_reward(&group.params, slot) {
                dust_slot = slot;
            }
            distributed += share;
            shares.push_back(share);
        }
        // Yuvarlama artığı son pay sahibine gider; havuzda para kalmaz.
        if pool > 0 {
            let last = shares.get_unchecked(dust_slot);
            shares.set(dust_slot, last + pool - distributed);
        }

        group.status = Status::Completed;
        group.fee_pool = 0;
        storage::set_group(&env, group_id, &group);

        let token = token::TokenClient::new(&env, &storage::usdc(&env));
        for slot in 0..n {
            let owner = storage::slot_owner(&env, group_id, slot).unwrap();
            let mut m = storage::member(&env, group_id, &owner)?;
            let reward = shares.get_unchecked(slot);
            // Depozito ve kalan güvence (kendi kasası + bekletilen pay) döner.
            let refund = m.deposit + m.own_collateral + m.withheld;
            m.deposit = 0;
            m.own_collateral = 0;
            m.withheld = 0;
            storage::set_member(&env, group_id, &owner, &m);

            let amount = reward + refund;
            if amount > 0 {
                token.transfer(&env.current_contract_address(), &owner, &amount);
            }
            events::Settled {
                group_id,
                member: owner,
                reward,
                refund,
            }
            .publish(&env);
        }
        storage::bump_group(&env, group_id, &group);
        events::CycleCompleted {
            group_id,
            fee_pool: pool,
        }
        .publish(&env);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Güvence kasası
    // ------------------------------------------------------------------

    /// Üye kendi güvence kasasına USDC yatırır.
    pub fn deposit_collateral(
        env: Env,
        group_id: u32,
        member: Address,
        amount: i128,
    ) -> Result<(), Error> {
        member.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let group = storage::group(&env, group_id)?;
        if group.status == Status::Completed {
            return Err(Error::NotActive);
        }
        let mut m = storage::member(&env, group_id, &member)?;
        let token = token::TokenClient::new(&env, &storage::usdc(&env));
        token.transfer(&member, env.current_contract_address(), &amount);
        m.own_collateral += amount;

        // Kendi kasası bekletilen payın yerini alabilir.
        let released = collateral::release_withheld(&group.params, &mut m);
        if released > 0 {
            token.transfer(&env.current_contract_address(), &member, &released);
        }
        collateral::assert_rule(&group.params, &m);
        storage::set_member(&env, group_id, &member, &m);
        storage::bump_group(&env, group_id, &group);
        events::CollateralDeposited {
            group_id,
            member,
            amount,
        }
        .publish(&env);
        Ok(())
    }

    /// Üye kendi kasasından, kalan borç kuralını bozmayacak kadarını çeker.
    pub fn withdraw_collateral(
        env: Env,
        group_id: u32,
        member: Address,
        amount: i128,
    ) -> Result<(), Error> {
        member.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let group = storage::group(&env, group_id)?;
        let mut m = storage::member(&env, group_id, &member)?;
        if amount > m.own_collateral || amount > collateral::excess(&group.params, &m) {
            return Err(Error::InsufficientCollateral);
        }
        m.own_collateral -= amount;
        collateral::assert_rule(&group.params, &m);
        storage::set_member(&env, group_id, &member, &m);

        token::TokenClient::new(&env, &storage::usdc(&env)).transfer(
            &env.current_contract_address(),
            &member,
            &amount,
        );
        events::CollateralWithdrawn {
            group_id,
            member,
            amount,
        }
        .publish(&env);
        Ok(())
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

    /// Üyenin kalan borcu, yani tutması gereken asgari güvence.
    pub fn required_collateral(env: Env, group_id: u32, member: Address) -> Result<i128, Error> {
        let p = storage::group(&env, group_id)?.params;
        Ok(collateral::required(
            &p,
            &storage::member(&env, group_id, &member)?,
        ))
    }

    /// Üyenin güvence kaynakları ve kalan borcu.
    pub fn coverage(env: Env, group_id: u32, member: Address) -> Result<Coverage, Error> {
        let p = storage::group(&env, group_id)?.params;
        Ok(collateral::coverage(
            &p,
            &storage::member(&env, group_id, &member)?,
        ))
    }

    /// Şu anki turun son ödeme anı: `start_ts + (round + 1) × period_secs`.
    /// Ek süre (`grace_secs`) bunun üzerine eklenir.
    pub fn round_due(env: Env, group_id: u32) -> Result<u64, Error> {
        let g = active_group(&env, group_id)?;
        Ok(g.start_ts + (g.round as u64 + 1) * g.params.period_secs)
    }

    /// Bir sırayı isteyen üyeler (döngü başlamadan önce çakışmaları gösterir).
    pub fn slot_claims(env: Env, group_id: u32, slot: u32) -> Result<Vec<Address>, Error> {
        storage::group(&env, group_id)?;
        Ok(storage::slot_claims(&env, group_id, slot))
    }

    /// Döngü başladıktan sonra sıranın kesin sahibi.
    pub fn slot_owner(env: Env, group_id: u32, slot: u32) -> Result<Option<Address>, Error> {
        storage::group(&env, group_id)?;
        Ok(storage::slot_owner(&env, group_id, slot))
    }

    /// Sıranın ücreti, net potu, kalan borcu ve tahmini kazancı.
    pub fn quote(env: Env, group_id: u32, slot: u32) -> Result<SlotQuote, Error> {
        let p = storage::group(&env, group_id)?.params;
        if slot >= p.max_members {
            return Err(Error::InvalidSlot);
        }
        let pot = economics::pot(&p);
        let fee = economics::slot_fee(&p, slot);
        Ok(SlotQuote {
            slot,
            pot,
            fee,
            net_payout: pot - fee,
            remaining_debt: economics::remaining_debt(&p, slot),
            expected_reward: economics::expected_reward(&p, slot),
        })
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
    // Pot, ücret düşüldükten sonra potu alanın kalan borcunu her zaman
    // karşılayabilmeli; ücret bir taksiti aşamaz.
    for slot in 0..n {
        if economics::slot_fee(p, slot) > p.installment {
            return Err(Error::InvalidParams);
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
            own_collateral: 0,
            guaranteed: 0,
            withheld: 0,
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

/// Döngüsü süren ve henüz bütün potları dağıtılmamış grup.
fn active_group(env: &Env, id: u32) -> Result<Group, Error> {
    let group = storage::group(env, id)?;
    if group.status != Status::Active || group.round >= group.params.max_members {
        return Err(Error::NotActive);
    }
    Ok(group)
}

/// Bütün koltuklar dolmuş, herkes sıra seçmiş ve her sıranın tek talibi varsa
/// sıra sahiplerini kesinleştirir ve döngüyü başlatır.
fn try_start(env: &Env, id: u32, group: &mut Group) {
    let n = group.params.max_members;
    if group.members.len() != n || group.chosen_count != n {
        return;
    }
    let mut owners = Vec::new(env);
    for slot in 0..n {
        let claims = storage::slot_claims(env, id, slot);
        if claims.len() != 1 {
            // Çakışma var: sıralar commit-reveal kurasıyla çözülecek (Faz 3).
            return;
        }
        owners.push_back(claims.get_unchecked(0));
    }
    for (slot, owner) in owners.iter().enumerate() {
        storage::set_slot_owner(env, id, slot as u32, &owner);
    }
    group.status = Status::Active;
    group.start_ts = env.ledger().timestamp();
    group.round = 0;
    events::CycleStarted {
        group_id: id,
        start_ts: group.start_ts,
    }
    .publish(env);
}
