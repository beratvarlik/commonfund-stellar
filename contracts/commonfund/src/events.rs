//! Arayüz ve Bekçi'nin izlediği kontrat olayları.
use soroban_sdk::{contractevent, Address};

#[contractevent]
pub struct GroupCreated {
    #[topic]
    pub group_id: u32,
    pub creator: Address,
}

#[contractevent]
pub struct Joined {
    #[topic]
    pub group_id: u32,
    pub member: Address,
    pub deposit: i128,
}

#[contractevent]
pub struct SlotChosen {
    #[topic]
    pub group_id: u32,
    pub member: Address,
    pub slot: u32,
}

#[contractevent]
pub struct CycleStarted {
    #[topic]
    pub group_id: u32,
    pub start_ts: u64,
}

#[contractevent]
pub struct InstallmentPaid {
    #[topic]
    pub group_id: u32,
    pub round: u32,
    pub member: Address,
    pub amount: i128,
}

#[contractevent]
pub struct PotPaid {
    #[topic]
    pub group_id: u32,
    pub round: u32,
    pub winner: Address,
    pub payout: i128,
    pub fee: i128,
    /// Pottan güvence olarak bekletilen kısım.
    pub withheld: i128,
}

#[contractevent]
pub struct Settled {
    #[topic]
    pub group_id: u32,
    pub member: Address,
    pub reward: i128,
    pub refund: i128,
}

#[contractevent]
pub struct CycleCompleted {
    #[topic]
    pub group_id: u32,
    pub fee_pool: i128,
}

#[contractevent]
pub struct CollateralDeposited {
    #[topic]
    pub group_id: u32,
    pub member: Address,
    pub amount: i128,
}

#[contractevent]
pub struct CollateralWithdrawn {
    #[topic]
    pub group_id: u32,
    pub member: Address,
    pub amount: i128,
}

#[contractevent]
pub struct Guaranteed {
    #[topic]
    pub group_id: u32,
    pub borrower: Address,
    pub guarantor: Address,
    pub amount: i128,
}

#[contractevent]
pub struct GuaranteeReleased {
    #[topic]
    pub group_id: u32,
    pub borrower: Address,
    pub guarantor: Address,
    pub amount: i128,
}

#[contractevent]
pub struct GuarantorRewarded {
    #[topic]
    pub group_id: u32,
    pub borrower: Address,
    pub guarantor: Address,
    pub amount: i128,
}

#[contractevent]
pub struct GuarantorCharged {
    #[topic]
    pub group_id: u32,
    pub borrower: Address,
    pub guarantor: Address,
    pub amount: i128,
}

#[contractevent]
pub struct Liquidated {
    #[topic]
    pub group_id: u32,
    pub member: Address,
    pub round: u32,
    /// Güvencelerden ya da depozitodan tahsil edilen.
    pub collected: i128,
    /// Tampondan karşılanan, üyenin potundan düşülecek kısım.
    pub arrears: i128,
    pub penalty: i128,
    pub caller: Address,
    pub reward: i128,
}

#[contractevent]
pub struct Prepaid {
    #[topic]
    pub group_id: u32,
    pub member: Address,
    pub amount: i128,
}

#[contractevent]
pub struct LotteryOpened {
    #[topic]
    pub group_id: u32,
    pub commit_end: u64,
    pub reveal_end: u64,
}

#[contractevent]
pub struct Committed {
    #[topic]
    pub group_id: u32,
    pub member: Address,
}

#[contractevent]
pub struct Revealed {
    #[topic]
    pub group_id: u32,
    pub member: Address,
}

#[contractevent]
pub struct LotteryDrawn {
    #[topic]
    pub group_id: u32,
}
