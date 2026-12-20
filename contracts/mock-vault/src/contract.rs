//! MockVault sözleşmesi. `commonfund` testleri bu dosyayı doğrudan içerir.
use soroban_sdk::{contract, contracterror, contractimpl, contracttype, token, Address, Env};

pub const YEAR_SECS: i128 = 365 * 24 * 60 * 60;
const BPS: i128 = 10_000;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum VaultError {
    InvalidAmount = 1,
    InsufficientBalance = 2,
}

#[contracttype]
#[derive(Clone)]
enum Key {
    Token,
    Apy,
    Position(Address, u64),
}

#[contracttype]
#[derive(Clone, Default)]
struct Position {
    amount: i128,
    ts: u64,
}

#[contract]
pub struct MockVault;

fn position(env: &Env, owner: &Address, account: u64) -> Position {
    let mut p: Position = env
        .storage()
        .persistent()
        .get(&Key::Position(owner.clone(), account))
        .unwrap_or_default();
    // Biriken getiriyi anaparaya ekle.
    let now = env.ledger().timestamp();
    if p.amount > 0 && now > p.ts {
        let apy: i128 = env.storage().instance().get(&Key::Apy).unwrap();
        p.amount += p.amount * apy * (now - p.ts) as i128 / (BPS * YEAR_SECS);
    }
    p.ts = now;
    p
}

fn save(env: &Env, owner: &Address, account: u64, p: &Position) {
    env.storage()
        .persistent()
        .set(&Key::Position(owner.clone(), account), p);
}

fn usdc(env: &Env) -> token::TokenClient<'_> {
    let addr: Address = env.storage().instance().get(&Key::Token).unwrap();
    token::TokenClient::new(env, &addr)
}

#[contractimpl]
impl MockVault {
    pub fn __constructor(env: Env, token: Address, apy_bps: u32) {
        env.storage().instance().set(&Key::Token, &token);
        env.storage().instance().set(&Key::Apy, &(apy_bps as i128));
    }

    /// `from` adresinden `amount` USDC çeker ve (from, account) hesabına yazar.
    pub fn deposit(env: Env, from: Address, account: u64, amount: i128) -> Result<(), VaultError> {
        from.require_auth();
        if amount <= 0 {
            return Err(VaultError::InvalidAmount);
        }
        usdc(&env).transfer(&from, env.current_contract_address(), &amount);
        let mut p = position(&env, &from, account);
        p.amount += amount;
        save(&env, &from, account, &p);
        Ok(())
    }

    /// (owner, account) hesabından `amount` USDC'yi `owner` adresine öder.
    pub fn withdraw(
        env: Env,
        owner: Address,
        account: u64,
        amount: i128,
    ) -> Result<(), VaultError> {
        owner.require_auth();
        if amount <= 0 {
            return Err(VaultError::InvalidAmount);
        }
        let mut p = position(&env, &owner, account);
        if amount > p.amount {
            return Err(VaultError::InsufficientBalance);
        }
        p.amount -= amount;
        save(&env, &owner, account, &p);
        usdc(&env).transfer(&env.current_contract_address(), &owner, &amount);
        Ok(())
    }

    /// Hesabın getiri dahil güncel değeri.
    pub fn balance(env: Env, owner: Address, account: u64) -> i128 {
        position(&env, &owner, account).amount
    }
}
