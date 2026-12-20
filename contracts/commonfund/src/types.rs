use soroban_sdk::{contracterror, contracttype, Address, Vec};

/// Bir grupta olabilecek en fazla üye (= sıra = tur) sayısı.
pub const MAX_MEMBERS: u32 = 20;
/// Bir sıranın ödeyebileceği en yüksek erken alım ücreti (%20).
pub const MAX_FEE_BPS: u32 = 2_000;
pub const BPS_DENOMINATOR: i128 = 10_000;
/// Henüz sıra seçmemiş üye.
pub const NO_SLOT: u32 = u32::MAX;
/// Bir üyeye kefil olabilecek en fazla adres.
pub const MAX_GUARANTORS: u32 = 5;
/// Bir adresin bütün gruplarda toplam kefillik limiti (10 000 USDC).
pub const MAX_GUARANTEE_PER_ADDRESS: i128 = 10_000 * 10_000_000;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    GroupNotFound = 1,
    InvalidParams = 2,
    AlreadyMember = 3,
    GroupFull = 4,
    NotMember = 5,
    InvalidSlot = 6,
    NotForming = 7,
    NotActive = 8,
    AlreadyPaid = 9,
    RoundNotFunded = 10,
    CycleNotFinished = 11,
    InsufficientCollateral = 12,
    InvalidAmount = 13,
    SelfGuarantee = 14,
    TooManyGuarantors = 15,
    GuaranteeLimit = 16,
    NoGuarantee = 17,
    NotLate = 18,
    InsufficientBuffer = 19,
    NotWinner = 20,
    NotLottery = 21,
    WindowClosed = 22,
    NotContestant = 23,
    BadReveal = 24,
    LotteryPending = 25,
    Frozen = 26,
    AlreadyCommitted = 27,
}

/// Grubun ekonomik modu; kurulurken seçilir, değiştirilemez.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Sıraya göre ücret (`fee_bps`), ücretler `reward_weights` oranında dağılır.
    Standard,
    /// Ücret yok; her pottan sabit `service_fee` kesilir, üyelere eşit dağılır.
    InterestFree,
}

/// Grubun yaşam döngüsü.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// Üyeler katılıyor ve sıra seçiyor.
    Forming,
    /// Sıralar çakışıyor: commit-reveal kurası sürüyor, güvence çekimi donuk.
    Lottery,
    /// Döngü sürüyor: taksitler ödeniyor, pot sırayla dağıtılıyor.
    Active,
    /// Bütün turlar bitti, depozitolar ve ücret havuzu dağıtıldı.
    Completed,
}

/// `create_group` ile verilen, sonradan değiştirilemeyen parametreler.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupParams {
    /// Her turda her üyenin ödediği taksit (USDC, 7 ondalık).
    pub installment: i128,
    /// Üye sayısı; aynı zamanda sıra ve tur sayısı.
    pub max_members: u32,
    /// Bir dönemin (turun) uzunluğu, saniye.
    pub period_secs: u64,
    /// Son ödeme tarihinden sonra tanınan ek süre, saniye.
    pub grace_secs: u64,
    pub mode: Mode,
    /// Sıra başına erken alım ücreti (baz puan, pottan kesilir). Uzunluk = `max_members`.
    pub fee_bps: Vec<u32>,
    /// Ücret havuzunun sıralara dağılım ağırlıkları. Uzunluk = `max_members`.
    pub reward_weights: Vec<u32>,
    /// Faizsiz modda her pottan kesilen sabit hizmet bedeli.
    pub service_fee: i128,
    /// Kefil kullanılan sıralarda ücretin kefillere giden oranı (baz puan).
    /// Kefillerin kalan borcu karşılama oranıyla ölçeklenir.
    pub guarantor_share_bps: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub params: GroupParams,
    pub creator: Address,
    pub status: Status,
    pub members: Vec<Address>,
    /// Sıra seçmiş üye sayısı.
    pub chosen_count: u32,
    /// Döngünün başladığı an (Forming iken 0).
    pub start_ts: u64,
    /// Kuranın açıldığı an (kura yoksa 0).
    pub lottery_start: u64,
    /// Şu anki tur (0'dan başlar). `max_members` olduğunda bütün potlar dağıtılmıştır.
    pub round: u32,
    /// Bu turda taksitini ödemiş üye sayısı.
    pub paid_this_round: u32,
    /// Toplanan ücret / hizmet bedeli; döngü sonunda dağıtılır.
    pub fee_pool: i128,
    /// Potu almamış temerrütçülerin taksitleri için likit tampondan
    /// kullanılan tutar; onların potundan geri alınır.
    pub buffer_used: i128,
    /// Güvenceler vault'ta (Blend) mı tutuluyor? Standart mod + vault varsa.
    pub uses_vault: bool,
    /// Vault'a yatırılmış güvence anaparası.
    pub vault_principal: i128,
    /// Vault getirisi; döngü sonunda güvence sahiplerine zaman ağırlıklı dağılır.
    pub yield_pool: i128,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Member {
    /// Katılım depozitosu (1 taksit). Vault'a gitmez, likit tampon olarak kalır.
    pub deposit: i128,
    /// Seçilen sıra; seçilmediyse `NO_SLOT`.
    pub slot: u32,
    /// Ödenmiş taksit sayısı.
    pub paid_rounds: u32,
    pub has_won: bool,
    /// Üyenin kendi güvence kasası.
    pub own_collateral: i128,
    /// Başka adreslerin bu üye için kilitlediği güvencelerin toplamı.
    pub guaranteed: i128,
    /// Pottan bekletilen pay; her taksitle serbest kalır.
    pub withheld: i128,
    /// Bu üyeye kefil olan adresler (en fazla `MAX_GUARANTORS`).
    pub guarantors: Vec<Address>,
    /// Tahsil edilen (kaçırılan) taksit sayısı.
    pub missed: u32,
    /// Tampondan karşılanan, potundan düşülecek borç.
    pub arrears: i128,
    /// Kendi kasası + bekletilen pay × süre birikimi (getiri payı için).
    pub col_ps: i128,
    pub col_ts: u64,
}

/// Kefillik pozisyonu: tutar ve tutar × süre birikimi.
#[contracttype]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GuaranteePos {
    pub amount: i128,
    pub ps: i128,
    pub ts: u64,
}

/// Bir üyenin güvence durumu. Kural: potu almışsa `total >= required`.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Coverage {
    pub own: i128,
    pub guaranteed: i128,
    pub withheld: i128,
    pub total: i128,
    /// Kalan borç: potu almış üyenin ödemesi gereken taksitlerin toplamı.
    pub required: i128,
}

/// Bir sıranın ekonomisi: "Potu ne zaman almak istiyorsun?" ekranı bunu gösterir.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SlotQuote {
    pub slot: u32,
    /// Brüt pot (üye sayısı × taksit).
    pub pot: i128,
    /// Pot alınırken kesilecek ücret ya da hizmet bedeli.
    pub fee: i128,
    /// Üyenin cüzdanına geçecek net tutar (`pot - fee`).
    pub net_payout: i128,
    /// Pot alındıktan sonra kalan borç; gereken güvencenin tabanı.
    pub remaining_debt: i128,
    /// Döngü sonunda ücret havuzundan bu sıraya düşecek pay.
    pub expected_reward: i128,
}

/// Güven Pasaportu: adrese bağlı, devredilemez itibar kaydı.
#[contracttype]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Reputation {
    /// Temerrütsüz tamamlanan döngü sayısı.
    pub cycles_completed: u32,
    /// Pot alındıktan sonra zamanında ödenen borç hacmi.
    pub on_time_repaid: i128,
    /// Toplam temerrüt sayısı (sıfırlanmaz).
    pub defaults: u32,
}
