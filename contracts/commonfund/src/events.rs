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
