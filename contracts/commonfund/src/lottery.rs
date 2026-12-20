//! Sıra çakışmaları için commit-reveal kurası.
//!
//! `env.prng()` kullanılmaz: tohum, çakışan üyelerin açıkladığı sırların
//! özetidir. Sonuç kurayı kimin tetiklediğinden bağımsızdır. Sırrını
//! açıklamayan üye kuradan düşer ve boş kalan sıralara en son yerleşir.
//!
//! Zaman çizelgesi (`lottery_start` = son sıra seçimi):
//! `[lottery_start, +period)` commit, `[+period, +2·period)` reveal.
use soroban_sdk::{xdr::ToXdr, Address, Bytes, BytesN, Env, Vec};

use crate::{
    storage,
    types::{Error, Group},
};

pub fn commit_end(g: &Group) -> u64 {
    g.lottery_start + g.params.period_secs
}

pub fn reveal_end(g: &Group) -> u64 {
    g.lottery_start + 2 * g.params.period_secs
}

/// Sırası başka üyelerle çakışan üye kurada yarışır.
pub fn is_contestant(env: &Env, id: u32, slot: u32) -> bool {
    storage::slot_claims(env, id, slot).len() > 1
}

fn contestants(env: &Env, id: u32, g: &Group) -> Vec<Address> {
    let mut out = Vec::new(env);
    for a in g.members.iter() {
        if let Ok(m) = storage::member(env, id, &a) {
            if is_contestant(env, id, m.slot) {
                out.push_back(a);
            }
        }
    }
    out
}

/// Bütün yarışmacılar açıkladıysa kura süre dolmadan çekilebilir.
pub fn ready(env: &Env, id: u32, g: &Group) -> bool {
    if env.ledger().timestamp() >= reveal_end(g) {
        return true;
    }
    contestants(env, id, g)
        .iter()
        .all(|a| storage::secret(env, id, &a).is_some())
}

fn rank(env: &Env, seed: &BytesN<32>, addr: &Address) -> [u8; 32] {
    let mut b = Bytes::from_array(env, &seed.to_array());
    b.append(&addr.clone().to_xdr(env));
    env.crypto().sha256(&b).to_array()
}

/// Kurayı çeker ve her sıranın sahibini döner (indeks = sıra).
pub fn resolve(env: &Env, id: u32, g: &Group) -> Vec<Address> {
    let n = g.params.max_members;

    // Tohum: açıklanan sırların üye sırasıyla birleşiminin özeti.
    let mut material = Bytes::from_array(env, &id.to_be_bytes());
    for a in contestants(env, id, g).iter() {
        if let Some(secret) = storage::secret(env, id, &a) {
            material.append(&Bytes::from_array(env, &secret.to_array()));
        }
    }
    let seed: BytesN<32> = env.crypto().sha256(&material).into();

    let mut owners: Vec<Option<Address>> = Vec::new(env);
    let mut revealed_losers: Vec<Address> = Vec::new(env);
    let mut silent_losers: Vec<Address> = Vec::new(env);
    for slot in 0..n {
        let claims = storage::slot_claims(env, id, slot);
        if claims.len() == 1 {
            owners.push_back(Some(claims.get_unchecked(0)));
            continue;
        }
        // En küçük sıralama değerine sahip, sırrını açıklamış talip kazanır.
        let mut winner: Option<(Address, [u8; 32])> = None;
        for a in claims.iter() {
            if storage::secret(env, id, &a).is_none() {
                continue;
            }
            let r = rank(env, &seed, &a);
            if winner.as_ref().is_none_or(|(_, best)| r < *best) {
                winner = Some((a, r));
            }
        }
        let winner = winner.map(|(a, _)| a);
        for a in claims.iter() {
            if Some(&a) == winner.as_ref() {
                continue;
            }
            if storage::secret(env, id, &a).is_some() {
                revealed_losers.push_back(a);
            } else {
                silent_losers.push_back(a);
            }
        }
        owners.push_back(winner);
    }

    // Kaybedenler boş sıraları doldurur: önce açıklayanlar (kura sırasıyla),
    // sonra açıklamayanlar (üye sırasıyla).
    let mut losers = sort_by_rank(env, &seed, &revealed_losers);
    for a in g.members.iter() {
        if silent_losers.contains(&a) {
            losers.push_back(a);
        }
    }
    let mut result = Vec::new(env);
    let mut next = 0;
    for slot in 0..n {
        match owners.get_unchecked(slot) {
            Some(a) => result.push_back(a),
            None => {
                result.push_back(losers.get_unchecked(next));
                next += 1;
            }
        }
    }
    result
}

fn sort_by_rank(env: &Env, seed: &BytesN<32>, list: &Vec<Address>) -> Vec<Address> {
    // Küçük listeler (≤ 20): seçmeli sıralama yeterli.
    let mut items: Vec<Address> = list.clone();
    let mut out = Vec::new(env);
    while !items.is_empty() {
        let mut best = 0;
        let mut best_rank = rank(env, seed, &items.get_unchecked(0));
        for i in 1..items.len() {
            let r = rank(env, seed, &items.get_unchecked(i));
            if r < best_rank {
                best = i;
                best_rank = r;
            }
        }
        out.push_back(items.get_unchecked(best));
        items.remove(best);
    }
    out
}

pub fn check_commit(env: &Env, g: &Group) -> Result<(), Error> {
    if env.ledger().timestamp() >= commit_end(g) {
        return Err(Error::WindowClosed);
    }
    Ok(())
}

pub fn check_reveal(env: &Env, g: &Group) -> Result<(), Error> {
    let now = env.ledger().timestamp();
    if now < commit_end(g) || now >= reveal_end(g) {
        return Err(Error::WindowClosed);
    }
    Ok(())
}
