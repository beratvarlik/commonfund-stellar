//! CommonFund — Döngü modülü.
//!
//! Üyeler her dönem aynı taksiti öder, potu sırayla alır. Kontratın admin,
//! owner ya da upgrade fonksiyonu yoktur; grup parametreleri oluşturulduktan
//! sonra değiştirilemez.
#![no_std]

mod collateral;
mod economics;
mod events;
mod liquidation;
mod lottery;
mod storage;
mod types;
mod vault;

#[cfg(test)]
mod test;

pub use types::*;

use soroban_sdk::{contract, contractimpl, token, Address, BytesN, Env, Map, Vec};

#[contract]
pub struct CommonFund;

#[contractimpl]
impl CommonFund {
    /// Deploy anında bir kez çağrılır. Teminat ve taksit için kabul edilen tek
    /// token (USDC) burada sabitlenir; sonradan değiştirilemez.
    ///
    /// `vault` verilirse standart moddaki grupların güvenceleri bu vault'ta
    /// (Blend adaptörü ya da MockVault) getiri kazanır ve %95 değerle sayılır.
    pub fn __constructor(env: Env, usdc: Address, vault: Option<Address>) {
        storage::set_usdc(&env, &usdc);
        storage::set_vault(&env, &vault);
    }

    /// Güvencelerin yatırıldığı vault (yoksa `None`).
    pub fn vault(env: Env) -> Option<Address> {
        storage::vault(&env)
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
        let uses_vault = params.mode == Mode::Standard && storage::vault(&env).is_some();
        validate_params(&params, uses_vault)?;

        let id = storage::next_group_id(&env);
        let group = Group {
            params,
            creator: creator.clone(),
            status: Status::Forming,
            members: Vec::new(&env),
            chosen_count: 0,
            start_ts: 0,
            lottery_start: 0,
            round: 0,
            paid_this_round: 0,
            fee_pool: 0,
            buffer_used: 0,
            uses_vault,
            vault_principal: 0,
            yield_pool: 0,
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
    // Commit-reveal kurası
    // ------------------------------------------------------------------

    /// Sırası çakışan üye `sha256(secret)` taahhüdünü verir.
    pub fn commit(env: Env, group_id: u32, member: Address, hash: BytesN<32>) -> Result<(), Error> {
        member.require_auth();
        let group = lottery_group(&env, group_id)?;
        lottery::check_commit(&env, &group)?;
        let m = storage::member(&env, group_id, &member)?;
        if !lottery::is_contestant(&env, group_id, m.slot) {
            return Err(Error::NotContestant);
        }
        if storage::commitment(&env, group_id, &member).is_some() {
            return Err(Error::AlreadyCommitted);
        }
        storage::set_commitment(&env, group_id, &member, &hash);
        storage::bump_group(&env, group_id, &group);
        events::Committed { group_id, member }.publish(&env);
        Ok(())
    }

    /// Commit penceresi kapandıktan sonra sır açıklanır.
    pub fn reveal(
        env: Env,
        group_id: u32,
        member: Address,
        secret: BytesN<32>,
    ) -> Result<(), Error> {
        member.require_auth();
        let group = lottery_group(&env, group_id)?;
        lottery::check_reveal(&env, &group)?;
        let hash = storage::commitment(&env, group_id, &member).ok_or(Error::BadReveal)?;
        let digest: BytesN<32> = env
            .crypto()
            .sha256(&soroban_sdk::Bytes::from_array(&env, &secret.to_array()))
            .into();
        if digest != hash {
            return Err(Error::BadReveal);
        }
        storage::set_secret(&env, group_id, &member, &secret);
        events::Revealed { group_id, member }.publish(&env);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Taksit ve pot
    // ------------------------------------------------------------------

    /// Üye bu turun taksitini öder. Her tur her üye tam bir taksit öder.
    pub fn pay_installment(env: Env, group_id: u32, member: Address) -> Result<(), Error> {
        member.require_auth();
        let mut group = active_group(&env, group_id)?;
        vault::begin(&env, group_id, &mut group);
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
        // Güven Pasaportu: potu aldıktan sonra vadesinde ödenen borç.
        let due = group.start_ts + (group.round as u64 + 1) * group.params.period_secs;
        if m.has_won && env.ledger().timestamp() <= due {
            let mut rep = storage::reputation(&env, &member);
            rep.on_time_repaid += amount;
            storage::set_reputation(&env, &member, &rep);
        }
        m.paid_rounds += 1;
        group.paid_this_round += 1;

        // Kalan borç azaldı: fazla kalan bekletilen pay üyeye döner.
        let released = collateral::release_withheld(&group, &mut m);
        if released > 0 {
            token::TokenClient::new(&env, &storage::usdc(&env)).transfer(
                &env.current_contract_address(),
                &member,
                &released,
            );
        }
        collateral::assert_rule(&group, &m);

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
        vault::end(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
        Ok(())
    }

    /// Turu kapatır: bütün taksitler ödendiyse potu sıranın sahibine öder,
    /// ücreti havuza ayırır ve bir sonraki tura geçer. Herkes çağırabilir;
    /// sonuç çağıranın kimliğine bağlı değildir.
    pub fn draw(env: Env, group_id: u32) -> Result<(), Error> {
        let mut group = storage::group(&env, group_id)?;
        if group.status == Status::Lottery {
            // Kura: sıraları kesinleştirir ve döngüyü başlatır.
            if !lottery::ready(&env, group_id, &group) {
                return Err(Error::LotteryPending);
            }
            let owners = lottery::resolve(&env, group_id, &group);
            for (slot, owner) in owners.iter().enumerate() {
                let mut m = storage::member(&env, group_id, &owner)?;
                m.slot = slot as u32;
                storage::set_member(&env, group_id, &owner, &m);
                let mut one = Vec::new(&env);
                one.push_back(owner.clone());
                storage::set_slot_claims(&env, group_id, slot as u32, &one);
            }
            events::LotteryDrawn { group_id }.publish(&env);
            start_cycle(&env, group_id, &mut group, &owners);
            storage::set_group(&env, group_id, &group);
            storage::bump_group(&env, group_id, &group);
            return Ok(());
        }
        let mut group = active_group(&env, group_id)?;
        vault::begin(&env, group_id, &mut group);
        let n = group.params.max_members;
        if group.paid_this_round < n {
            return Err(Error::RoundNotFunded);
        }

        let round = group.round;
        let winner = storage::slot_owner(&env, group_id, round).unwrap();
        let pot = economics::pot(&group.params);
        let fee = economics::slot_fee(&group.params, round);
        let mut w = storage::member(&env, group_id, &winner)?;
        // Tampondan karşılanan taksitler potundan geri alınır.
        let arrears = w.arrears;
        group.buffer_used -= arrears;
        w.arrears = 0;
        let payout = pot - fee - arrears;

        // Kalan borç kuralı: kendi kasası + kefiller yetmezse eksik kısım
        // pottan bekletilir.
        w.has_won = true;
        let shortfall = collateral::principal_needed(&group, &w) - collateral::total(&w);
        let withheld = shortfall.clamp(0, payout);
        w.withheld += withheld;
        if collateral::counted(&group, &w) < collateral::required(&group, &w) {
            return Err(Error::InsufficientCollateral);
        }
        collateral::assert_rule(&group, &w);
        storage::set_member(&env, group_id, &winner, &w);

        // Kefiller ücretten, kefil oldukları tutar oranında pay alır.
        let token = token::TokenClient::new(&env, &storage::usdc(&env));
        let debt = collateral::required(&group, &w);
        let to_guarantors = economics::guarantor_fee(&group.params, fee, w.guaranteed, debt);
        if to_guarantors > 0 {
            let mut paid = 0;
            let count = w.guarantors.len();
            for (i, g) in w.guarantors.iter().enumerate() {
                let share = if i as u32 + 1 == count {
                    to_guarantors - paid
                } else {
                    to_guarantors * storage::guarantee(&env, group_id, &winner, &g) / w.guaranteed
                };
                paid += share;
                if share > 0 {
                    token.transfer(&env.current_contract_address(), &g, &share);
                    events::GuarantorRewarded {
                        group_id,
                        borrower: winner.clone(),
                        guarantor: g,
                        amount: share,
                    }
                    .publish(&env);
                }
            }
        }

        group.fee_pool += fee - to_guarantors;
        group.round += 1;
        // Erken kapama yapanlar sonraki turları önceden ödemiştir.
        group.paid_this_round = 0;
        for a in group.members.iter() {
            if storage::member(&env, group_id, &a)?.paid_rounds > group.round {
                group.paid_this_round += 1;
            }
        }
        storage::set_group(&env, group_id, &group);
        storage::bump_group(&env, group_id, &group);

        token.transfer(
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
        vault::end(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
        Ok(())
    }

    /// Son ödeme tarihi ve ek süre geçmiş taksiti güvencelerden tahsil eder,
    /// %10 ceza uygular. Herkes çağırabilir; cezanın bir kısmı `caller`
    /// adresine ödül olarak gider. Grup kesintisiz devam eder.
    pub fn liquidate_missed(
        env: Env,
        group_id: u32,
        member: Address,
        caller: Address,
    ) -> Result<(), Error> {
        let mut group = active_group(&env, group_id)?;
        vault::begin(&env, group_id, &mut group);
        let out = liquidation::liquidate(&env, group_id, &mut group, &member, &caller)?;
        storage::set_group(&env, group_id, &group);
        storage::bump_group(&env, group_id, &group);
        events::Liquidated {
            group_id,
            member,
            round: group.round,
            collected: out.collected,
            arrears: out.arrears,
            penalty: out.penalty,
            caller,
            reward: out.reward,
        }
        .publish(&env);
        vault::end(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
        Ok(())
    }

    /// Erken kapama: potu almış üye kalan bütün taksitlerini tek seferde
    /// öder; kalan borcu sıfırlanır ve güvenceleri serbest kalır.
    pub fn prepay_all(env: Env, group_id: u32, member: Address) -> Result<i128, Error> {
        member.require_auth();
        let mut group = active_group(&env, group_id)?;
        vault::begin(&env, group_id, &mut group);
        let mut m = storage::member(&env, group_id, &member)?;
        if !m.has_won {
            return Err(Error::NotWinner);
        }
        let n = group.params.max_members;
        let amount = (n - m.paid_rounds) as i128 * group.params.installment;
        if amount == 0 {
            return Err(Error::AlreadyPaid);
        }
        if m.paid_rounds == group.round {
            group.paid_this_round += 1;
        }
        m.paid_rounds = n;

        let token = token::TokenClient::new(&env, &storage::usdc(&env));
        token.transfer(&member, env.current_contract_address(), &amount);
        let mut rep = storage::reputation(&env, &member);
        rep.on_time_repaid += amount;
        storage::set_reputation(&env, &member, &rep);
        let released = collateral::release_withheld(&group, &mut m);
        if released > 0 {
            token.transfer(&env.current_contract_address(), &member, &released);
        }
        collateral::assert_rule(&group, &m);
        storage::set_member(&env, group_id, &member, &m);
        storage::set_group(&env, group_id, &group);
        storage::bump_group(&env, group_id, &group);
        events::Prepaid {
            group_id,
            member,
            amount,
        }
        .publish(&env);
        vault::end(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
        Ok(amount)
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

        // Vault hesabı nakde döner; getiri havuzu kesinleşir.
        vault::begin(&env, group_id, &mut group);
        let yields = yield_shares(&env, group_id, &group);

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
        group.yield_pool = 0;
        storage::set_group(&env, group_id, &group);

        let token = token::TokenClient::new(&env, &storage::usdc(&env));
        for slot in 0..n {
            let owner = storage::slot_owner(&env, group_id, slot).unwrap();
            let mut m = storage::member(&env, group_id, &owner)?;
            let reward = shares.get_unchecked(slot) + yields.member(&owner);
            // Depozito ve kalan güvence (kendi kasası + bekletilen pay) döner.
            let refund = m.deposit + m.own_collateral + m.withheld;
            m.deposit = 0;
            m.own_collateral = 0;
            m.withheld = 0;
            storage::set_member(&env, group_id, &owner, &m);
            if m.missed == 0 {
                let mut rep = storage::reputation(&env, &owner);
                rep.cycles_completed += 1;
                storage::set_reputation(&env, &owner, &rep);
            }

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
        // Kefillerin getiri payı doğrudan ödenir; anaparalarını
        // release_guarantee ile alırlar.
        for (guarantor, amount) in yields.guarantors.iter() {
            if amount > 0 {
                token.transfer(&env.current_contract_address(), &guarantor, &amount);
            }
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
        let mut group = storage::group(&env, group_id)?;
        vault::begin(&env, group_id, &mut group);
        if group.status == Status::Completed {
            return Err(Error::NotActive);
        }
        let mut m = storage::member(&env, group_id, &member)?;
        let token = token::TokenClient::new(&env, &storage::usdc(&env));
        token.transfer(&member, env.current_contract_address(), &amount);
        m.own_collateral += amount;

        // Kendi kasası bekletilen payın yerini alabilir.
        let released = collateral::release_withheld(&group, &mut m);
        if released > 0 {
            token.transfer(&env.current_contract_address(), &member, &released);
        }
        collateral::assert_rule(&group, &m);
        storage::set_member(&env, group_id, &member, &m);
        storage::bump_group(&env, group_id, &group);
        events::CollateralDeposited {
            group_id,
            member,
            amount,
        }
        .publish(&env);
        vault::end(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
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
        let mut group = storage::group(&env, group_id)?;
        vault::begin(&env, group_id, &mut group);
        if group.status == Status::Lottery {
            return Err(Error::Frozen);
        }
        let mut m = storage::member(&env, group_id, &member)?;
        if amount > m.own_collateral || amount > collateral::excess(&group, &m) {
            return Err(Error::InsufficientCollateral);
        }
        m.own_collateral -= amount;
        collateral::assert_rule(&group, &m);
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
        vault::end(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Kefillik
    // ------------------------------------------------------------------

    /// `guarantor`, `borrower` için güvence kilitler. Kefil grubun üyesi
    /// olmak zorunda değildir; kendine kefil olamaz.
    pub fn guarantee(
        env: Env,
        group_id: u32,
        guarantor: Address,
        borrower: Address,
        amount: i128,
    ) -> Result<(), Error> {
        guarantor.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if guarantor == borrower {
            return Err(Error::SelfGuarantee);
        }
        let mut group = storage::group(&env, group_id)?;
        vault::begin(&env, group_id, &mut group);
        if group.status == Status::Completed {
            return Err(Error::NotActive);
        }
        let mut m = storage::member(&env, group_id, &borrower)?;

        let current = storage::guarantee(&env, group_id, &borrower, &guarantor);
        if current == 0 {
            if m.guarantors.len() >= MAX_GUARANTORS {
                return Err(Error::TooManyGuarantors);
            }
            m.guarantors.push_back(guarantor.clone());
        }
        let total = storage::guarantee_total(&env, &guarantor) + amount;
        if total > MAX_GUARANTEE_PER_ADDRESS {
            return Err(Error::GuaranteeLimit);
        }

        let token = token::TokenClient::new(&env, &storage::usdc(&env));
        token.transfer(&guarantor, env.current_contract_address(), &amount);
        storage::set_guarantee(&env, group_id, &borrower, &guarantor, current + amount);
        storage::set_guarantee_total(&env, &guarantor, total);
        m.guaranteed += amount;

        // Kefillik bekletilen payın yerini alabilir.
        let released = collateral::release_withheld(&group, &mut m);
        if released > 0 {
            token.transfer(&env.current_contract_address(), &borrower, &released);
        }
        collateral::assert_rule(&group, &m);
        storage::set_member(&env, group_id, &borrower, &m);
        storage::bump_group(&env, group_id, &group);
        events::Guaranteed {
            group_id,
            borrower,
            guarantor,
            amount,
        }
        .publish(&env);
        vault::end(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
        Ok(())
    }

    /// Kefil, kalan borç kuralını bozmayacak kadar güvencesini geri alır.
    /// Döngü kapandıysa tamamını alır. Serbest kalan tutarı döner.
    pub fn release_guarantee(
        env: Env,
        group_id: u32,
        guarantor: Address,
        borrower: Address,
    ) -> Result<i128, Error> {
        guarantor.require_auth();
        let mut group = storage::group(&env, group_id)?;
        vault::begin(&env, group_id, &mut group);
        if group.status == Status::Lottery {
            return Err(Error::Frozen);
        }
        let mut m = storage::member(&env, group_id, &borrower)?;
        let current = storage::guarantee(&env, group_id, &borrower, &guarantor);
        if current == 0 {
            return Err(Error::NoGuarantee);
        }
        let amount = if group.status == Status::Completed {
            current
        } else {
            current.min(collateral::excess(&group, &m))
        };
        if amount == 0 {
            return Err(Error::InsufficientCollateral);
        }

        storage::set_guarantee(&env, group_id, &borrower, &guarantor, current - amount);
        storage::set_guarantee_total(
            &env,
            &guarantor,
            storage::guarantee_total(&env, &guarantor) - amount,
        );
        m.guaranteed -= amount;
        if current == amount {
            if let Some(i) = m.guarantors.first_index_of(&guarantor) {
                m.guarantors.remove(i);
            }
        }
        collateral::assert_rule(&group, &m);
        storage::set_member(&env, group_id, &borrower, &m);

        token::TokenClient::new(&env, &storage::usdc(&env)).transfer(
            &env.current_contract_address(),
            &guarantor,
            &amount,
        );
        events::GuaranteeReleased {
            group_id,
            borrower,
            guarantor,
            amount,
        }
        .publish(&env);
        vault::end(&env, group_id, &mut group);
        storage::set_group(&env, group_id, &group);
        Ok(amount)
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
        let g = storage::group(&env, group_id)?;
        Ok(collateral::required(
            &g,
            &storage::member(&env, group_id, &member)?,
        ))
    }

    /// Üyenin güvence kaynakları ve kalan borcu.
    pub fn coverage(env: Env, group_id: u32, member: Address) -> Result<Coverage, Error> {
        let g = storage::group(&env, group_id)?;
        Ok(collateral::coverage(
            &g,
            &storage::member(&env, group_id, &member)?,
        ))
    }

    /// `guarantor`'ın bu gruptaki `borrower` için kilitli kefilliği.
    pub fn guarantee_of(env: Env, group_id: u32, borrower: Address, guarantor: Address) -> i128 {
        storage::guarantee(&env, group_id, &borrower, &guarantor)
    }

    /// Adresin bütün gruplardaki toplam kefilliği (limit: `MAX_GUARANTEE_PER_ADDRESS`).
    pub fn guarantee_total(env: Env, guarantor: Address) -> i128 {
        storage::guarantee_total(&env, &guarantor)
    }

    /// Güven Pasaportu: tamamlanan döngüler, zamanında ödenen borç ve
    /// temerrüt sayısı.
    pub fn reputation(env: Env, addr: Address) -> Reputation {
        storage::reputation(&env, &addr)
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

fn validate_params(p: &GroupParams, uses_vault: bool) -> Result<(), Error> {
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
            if p.service_fee != 0 || p.guarantor_share_bps as i128 > BPS_DENOMINATOR {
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
            if p.fee_bps.iter().any(|bps| bps != 0)
                || p.reward_weights.iter().any(|w| w != 0)
                || p.guarantor_share_bps != 0
            {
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
        // Vault'taki güvence %95 sayılır: en kötü durumda (potu alanın önceki
        // taksitleri tampondan karşılanmışsa) bile pot kalan borcu karşılamalı.
        if uses_vault {
            let worst_net = pot - economics::slot_fee(p, slot) - slot as i128 * p.installment;
            let debt = economics::remaining_debt(p, slot);
            if worst_net * collateral::VAULT_HAIRCUT_BPS < debt * BPS_DENOMINATOR {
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
            own_collateral: 0,
            guaranteed: 0,
            withheld: 0,
            guarantors: Vec::new(env),
            missed: 0,
            arrears: 0,
            col_ps: 0,
            col_ts: 0,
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

/// Getiri havuzunun dağılımı: üyeler (kendi kasası + bekletilen pay) ve
/// kefiller, anapara × süre birikimleri oranında pay alır.
struct YieldShares {
    members: Map<Address, i128>,
    guarantors: Map<Address, i128>,
}

impl YieldShares {
    fn member(&self, a: &Address) -> i128 {
        self.members.get(a.clone()).unwrap_or(0)
    }
}

fn yield_shares(env: &Env, id: u32, group: &Group) -> YieldShares {
    let mut out = YieldShares {
        members: Map::new(env),
        guarantors: Map::new(env),
    };
    let pool = group.yield_pool;
    if pool <= 0 {
        return out;
    }
    let now = env.ledger().timestamp();
    let mut weights: Vec<(Address, bool, i128)> = Vec::new(env);
    let mut total: i128 = 0;
    for a in group.members.iter() {
        let Ok(m) = storage::member(env, id, &a) else {
            continue;
        };
        let w = m.col_ps + (m.own_collateral + m.withheld) * (now - m.col_ts) as i128;
        total += w;
        weights.push_back((a.clone(), false, w));
        for g in m.guarantors.iter() {
            let pos = storage::guarantee_pos(env, id, &a, &g);
            let w = pos.ps + pos.amount * (now - pos.ts) as i128;
            total += w;
            weights.push_back((g, true, w));
        }
    }
    if total == 0 {
        return out;
    }
    let mut paid = 0;
    let count = weights.len();
    for (i, (a, is_guarantor, w)) in weights.iter().enumerate() {
        // Yuvarlama artığı son pay sahibine.
        let share = if i as u32 + 1 == count {
            pool - paid
        } else {
            pool * w / total
        };
        paid += share;
        let map = if is_guarantor {
            &mut out.guarantors
        } else {
            &mut out.members
        };
        let prev = map.get(a.clone()).unwrap_or(0);
        map.set(a, prev + share);
    }
    out
}

fn lottery_group(env: &Env, id: u32) -> Result<Group, Error> {
    let group = storage::group(env, id)?;
    if group.status != Status::Lottery {
        return Err(Error::NotLottery);
    }
    Ok(group)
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
            // Çakışma var: commit-reveal kurası açılır, güvence çekimi donar.
            group.status = Status::Lottery;
            group.lottery_start = env.ledger().timestamp();
            events::LotteryOpened {
                group_id: id,
                commit_end: lottery::commit_end(group),
                reveal_end: lottery::reveal_end(group),
            }
            .publish(env);
            return;
        }
        owners.push_back(claims.get_unchecked(0));
    }
    start_cycle(env, id, group, &owners);
}

fn start_cycle(env: &Env, id: u32, group: &mut Group, owners: &Vec<Address>) {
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
