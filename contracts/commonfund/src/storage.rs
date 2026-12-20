use soroban_sdk::{contracttype, Address, BytesN, Env, Vec};

use crate::types::{Error, Group, GuaranteePos, Member, Reputation};

/// Ledger kapanış süresi ~5 sn → 1 gün ≈ 17 280 ledger.
pub const DAY_IN_LEDGERS: u32 = 17_280;
pub const TTL_THRESHOLD: u32 = 7 * DAY_IN_LEDGERS;
pub const TTL_EXTEND_TO: u32 = 60 * DAY_IN_LEDGERS;

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// Kabul edilen tek token (USDC). Instance storage.
    Usdc,
    /// Güvencelerin yatırıldığı vault (Blend adaptörü). Instance storage.
    Vault,
    /// Son verilen grup kimliği. Instance storage.
    GroupCount,
    /// Grup durumu. Persistent.
    Group(u32),
    /// (grup, adres) → üye kaydı. Persistent.
    Member(u32, Address),
    /// (grup, sıra) → o sırayı isteyen adresler. Persistent.
    SlotClaims(u32, u32),
    /// (grup, sıra) → döngü başladığında sıranın kesin sahibi. Persistent.
    SlotOwner(u32, u32),
    /// (grup, borçlu, kefil) → kilitli kefillik tutarı. Persistent.
    Guarantee(u32, Address, Address),
    /// Adres → bütün gruplardaki toplam kefillik. Persistent.
    GuaranteeTotal(Address),
    /// (grup, üye) → kura taahhüdü sha256(secret). Persistent.
    Commit(u32, Address),
    /// (grup, üye) → açıklanan sır. Persistent.
    Secret(u32, Address),
    /// Adres → Güven Pasaportu. Persistent.
    Reputation(Address),
}

pub fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn bump(env: &Env, key: &DataKey) {
    if env.storage().persistent().has(key) {
        env.storage()
            .persistent()
            .extend_ttl(key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
}

/// Grubun bütün kalıcı kayıtlarının TTL'ini uzatır.
pub fn bump_group(env: &Env, id: u32, group: &Group) {
    bump_instance(env);
    bump(env, &DataKey::Group(id));
    for m in group.members.iter() {
        if let Some(member) = env
            .storage()
            .persistent()
            .get::<_, Member>(&DataKey::Member(id, m.clone()))
        {
            for g in member.guarantors.iter() {
                bump(env, &DataKey::Guarantee(id, m.clone(), g.clone()));
                bump(env, &DataKey::GuaranteeTotal(g));
            }
        }
        bump(env, &DataKey::Member(id, m));
    }
    for slot in 0..group.params.max_members {
        bump(env, &DataKey::SlotClaims(id, slot));
        bump(env, &DataKey::SlotOwner(id, slot));
    }
}

pub fn set_usdc(env: &Env, usdc: &Address) {
    env.storage().instance().set(&DataKey::Usdc, usdc);
}

pub fn set_vault(env: &Env, vault: &Option<Address>) {
    if let Some(v) = vault {
        env.storage().instance().set(&DataKey::Vault, v);
    }
}

pub fn vault(env: &Env) -> Option<Address> {
    env.storage().instance().get(&DataKey::Vault)
}

pub fn usdc(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Usdc).unwrap()
}

pub fn next_group_id(env: &Env) -> u32 {
    let id: u32 = env
        .storage()
        .instance()
        .get(&DataKey::GroupCount)
        .unwrap_or(0)
        + 1;
    env.storage().instance().set(&DataKey::GroupCount, &id);
    id
}

pub fn group(env: &Env, id: u32) -> Result<Group, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Group(id))
        .ok_or(Error::GroupNotFound)
}

pub fn set_group(env: &Env, id: u32, group: &Group) {
    env.storage().persistent().set(&DataKey::Group(id), group);
}

pub fn member(env: &Env, id: u32, addr: &Address) -> Result<Member, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Member(id, addr.clone()))
        .ok_or(Error::NotMember)
}

pub fn has_member(env: &Env, id: u32, addr: &Address) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Member(id, addr.clone()))
}

/// Üyeyi yazar; kendi kasası + bekletilen pay × süre birikimini, saklı
/// önceki duruma göre günceller.
pub fn set_member(env: &Env, id: u32, addr: &Address, member: &Member) {
    let key = DataKey::Member(id, addr.clone());
    let now = env.ledger().timestamp();
    let mut m = member.clone();
    if let Some(old) = env.storage().persistent().get::<_, Member>(&key) {
        m.col_ps = old.col_ps + (old.own_collateral + old.withheld) * (now - old.col_ts) as i128;
    }
    m.col_ts = now;
    env.storage().persistent().set(&key, &m);
}

pub fn slot_claims(env: &Env, id: u32, slot: u32) -> Vec<Address> {
    env.storage()
        .persistent()
        .get(&DataKey::SlotClaims(id, slot))
        .unwrap_or(Vec::new(env))
}

pub fn set_slot_claims(env: &Env, id: u32, slot: u32, claims: &Vec<Address>) {
    env.storage()
        .persistent()
        .set(&DataKey::SlotClaims(id, slot), claims);
}

pub fn slot_owner(env: &Env, id: u32, slot: u32) -> Option<Address> {
    env.storage()
        .persistent()
        .get(&DataKey::SlotOwner(id, slot))
}

pub fn set_slot_owner(env: &Env, id: u32, slot: u32, owner: &Address) {
    env.storage()
        .persistent()
        .set(&DataKey::SlotOwner(id, slot), owner);
}

pub fn guarantee_pos(env: &Env, id: u32, borrower: &Address, guarantor: &Address) -> GuaranteePos {
    env.storage()
        .persistent()
        .get(&DataKey::Guarantee(id, borrower.clone(), guarantor.clone()))
        .unwrap_or_default()
}

pub fn guarantee(env: &Env, id: u32, borrower: &Address, guarantor: &Address) -> i128 {
    guarantee_pos(env, id, borrower, guarantor).amount
}

/// Kefillik tutarını yazar ve tutar × süre birikimini günceller. Tutar
/// sıfırlanınca kayıt (ve biriken getiri hakkı) silinir.
pub fn set_guarantee(env: &Env, id: u32, borrower: &Address, guarantor: &Address, amount: i128) {
    let key = DataKey::Guarantee(id, borrower.clone(), guarantor.clone());
    if amount == 0 {
        env.storage().persistent().remove(&key);
        return;
    }
    let now = env.ledger().timestamp();
    let old = guarantee_pos(env, id, borrower, guarantor);
    let pos = GuaranteePos {
        amount,
        ps: old.ps + old.amount * (now - old.ts) as i128,
        ts: now,
    };
    env.storage().persistent().set(&key, &pos);
}

pub fn guarantee_total(env: &Env, addr: &Address) -> i128 {
    env.storage()
        .persistent()
        .get(&DataKey::GuaranteeTotal(addr.clone()))
        .unwrap_or(0)
}

pub fn set_guarantee_total(env: &Env, addr: &Address, amount: i128) {
    let key = DataKey::GuaranteeTotal(addr.clone());
    if amount == 0 {
        env.storage().persistent().remove(&key);
    } else {
        env.storage().persistent().set(&key, &amount);
        env.storage()
            .persistent()
            .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }
}

pub fn commitment(env: &Env, id: u32, addr: &Address) -> Option<BytesN<32>> {
    env.storage()
        .persistent()
        .get(&DataKey::Commit(id, addr.clone()))
}

pub fn set_commitment(env: &Env, id: u32, addr: &Address, hash: &BytesN<32>) {
    env.storage()
        .persistent()
        .set(&DataKey::Commit(id, addr.clone()), hash);
}

pub fn secret(env: &Env, id: u32, addr: &Address) -> Option<BytesN<32>> {
    env.storage()
        .persistent()
        .get(&DataKey::Secret(id, addr.clone()))
}

pub fn set_secret(env: &Env, id: u32, addr: &Address, secret: &BytesN<32>) {
    env.storage()
        .persistent()
        .set(&DataKey::Secret(id, addr.clone()), secret);
}

pub fn reputation(env: &Env, addr: &Address) -> Reputation {
    env.storage()
        .persistent()
        .get(&DataKey::Reputation(addr.clone()))
        .unwrap_or_default()
}

pub fn set_reputation(env: &Env, addr: &Address, rep: &Reputation) {
    let key = DataKey::Reputation(addr.clone());
    env.storage().persistent().set(&key, rep);
    env.storage()
        .persistent()
        .extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}
