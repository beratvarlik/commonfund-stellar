import { Buffer } from "buffer";
import { Address } from "@stellar/stellar-sdk";
import {
  AssembledTransaction,
  Client as ContractClient,
  ClientOptions as ContractClientOptions,
  MethodOptions,
  Result,
  Spec as ContractSpec,
} from "@stellar/stellar-sdk/contract";
import type {
  u32,
  i32,
  u64,
  i64,
  u128,
  i128,
  u256,
  i256,
  Option,
  Timepoint,
  Duration,
} from "@stellar/stellar-sdk/contract";
export * from "@stellar/stellar-sdk";
export * as contract from "@stellar/stellar-sdk/contract";
export * as rpc from "@stellar/stellar-sdk/rpc";

if (typeof window !== "undefined") {
  //@ts-ignore Buffer exists
  window.Buffer = window.Buffer || Buffer;
}


export const networks = {
  testnet: {
    networkPassphrase: "Test SDF Network ; September 2015",
    contractId: "CCMIXAJ2FH5ZMVWPPYC5G63H2TJXSDK7J5IQURQS62FILIRFVQNKKPCY",
  }
} as const

/**
 * Grubun ekonomik modu; kurulurken seçilir, değiştirilemez.
 */
export type Mode = {tag: "Standard", values: void} | {tag: "InterestFree", values: void};

export const Errors = {
  1: {message:"GroupNotFound"},
  2: {message:"InvalidParams"},
  3: {message:"AlreadyMember"},
  4: {message:"GroupFull"},
  5: {message:"NotMember"},
  6: {message:"InvalidSlot"},
  7: {message:"NotForming"},
  8: {message:"NotActive"},
  9: {message:"AlreadyPaid"},
  10: {message:"RoundNotFunded"},
  11: {message:"CycleNotFinished"},
  12: {message:"InsufficientCollateral"},
  13: {message:"InvalidAmount"},
  14: {message:"SelfGuarantee"},
  15: {message:"TooManyGuarantors"},
  16: {message:"GuaranteeLimit"},
  17: {message:"NoGuarantee"},
  18: {message:"NotLate"},
  19: {message:"InsufficientBuffer"},
  20: {message:"NotWinner"},
  21: {message:"NotLottery"},
  22: {message:"WindowClosed"},
  23: {message:"NotContestant"},
  24: {message:"BadReveal"},
  25: {message:"LotteryPending"},
  26: {message:"Frozen"},
  27: {message:"AlreadyCommitted"}
}


export interface Group {
  /**
 * Potu almamış temerrütçülerin taksitleri için likit tampondan
 * kullanılan tutar; onların potundan geri alınır.
 */
buffer_used: i128;
  /**
 * Sıra seçmiş üye sayısı.
 */
chosen_count: u32;
  creator: string;
  /**
 * Toplanan ücret / hizmet bedeli; döngü sonunda dağıtılır.
 */
fee_pool: i128;
  /**
 * Kuranın açıldığı an (kura yoksa 0).
 */
lottery_start: u64;
  members: Array<string>;
  /**
 * Bu turda taksitini ödemiş üye sayısı.
 */
paid_this_round: u32;
  params: GroupParams;
  /**
 * Şu anki tur (0'dan başlar). `max_members` olduğunda bütün potlar dağıtılmıştır.
 */
round: u32;
  /**
 * Döngünün başladığı an (Forming iken 0).
 */
start_ts: u64;
  status: Status;
  /**
 * Güvenceler vault'ta (Blend) mı tutuluyor? Standart mod + vault varsa.
 */
uses_vault: boolean;
  /**
 * Vault'a yatırılmış güvence anaparası.
 */
vault_principal: i128;
  /**
 * Vault getirisi; döngü sonunda güvence sahiplerine zaman ağırlıklı dağılır.
 */
yield_pool: i128;
}


export interface Member {
  /**
 * Tampondan karşılanan, potundan düşülecek borç.
 */
arrears: i128;
  /**
 * Kendi kasası + bekletilen pay × süre birikimi (getiri payı için).
 */
col_ps: i128;
  col_ts: u64;
  /**
 * Katılım depozitosu (1 taksit). Vault'a gitmez, likit tampon olarak kalır.
 */
deposit: i128;
  /**
 * Başka adreslerin bu üye için kilitlediği güvencelerin toplamı.
 */
guaranteed: i128;
  /**
 * Bu üyeye kefil olan adresler (en fazla `MAX_GUARANTORS`).
 */
guarantors: Array<string>;
  has_won: boolean;
  /**
 * Tahsil edilen (kaçırılan) taksit sayısı.
 */
missed: u32;
  /**
 * Üyenin kendi güvence kasası.
 */
own_collateral: i128;
  /**
 * Ödenmiş taksit sayısı.
 */
paid_rounds: u32;
  /**
 * Seçilen sıra; seçilmediyse `NO_SLOT`.
 */
slot: u32;
  /**
 * Pottan bekletilen pay; her taksitle serbest kalır.
 */
withheld: i128;
}

/**
 * Grubun yaşam döngüsü.
 */
export type Status = {tag: "Forming", values: void} | {tag: "Lottery", values: void} | {tag: "Active", values: void} | {tag: "Completed", values: void};


/**
 * Bir üyenin güvence durumu. Kural: potu almışsa `total >= required`.
 */
export interface Coverage {
  guaranteed: i128;
  own: i128;
  /**
 * Kalan borç: potu almış üyenin ödemesi gereken taksitlerin toplamı.
 */
required: i128;
  total: i128;
  withheld: i128;
}


/**
 * Bir sıranın ekonomisi: "Potu ne zaman almak istiyorsun?" ekranı bunu gösterir.
 */
export interface SlotQuote {
  /**
 * Döngü sonunda ücret havuzundan bu sıraya düşecek pay.
 */
expected_reward: i128;
  /**
 * Pot alınırken kesilecek ücret ya da hizmet bedeli.
 */
fee: i128;
  /**
 * Üyenin cüzdanına geçecek net tutar (`pot - fee`).
 */
net_payout: i128;
  /**
 * Brüt pot (üye sayısı × taksit).
 */
pot: i128;
  /**
 * Pot alındıktan sonra kalan borç; gereken güvencenin tabanı.
 */
remaining_debt: i128;
  slot: u32;
}


/**
 * Güven Pasaportu: adrese bağlı, devredilemez itibar kaydı.
 */
export interface Reputation {
  /**
 * Temerrütsüz tamamlanan döngü sayısı.
 */
cycles_completed: u32;
  /**
 * Toplam temerrüt sayısı (sıfırlanmaz).
 */
defaults: u32;
  /**
 * Pot alındıktan sonra zamanında ödenen borç hacmi.
 */
on_time_repaid: i128;
}


/**
 * `create_group` ile verilen, sonradan değiştirilemeyen parametreler.
 */
export interface GroupParams {
  /**
 * Sıra başına erken alım ücreti (baz puan, pottan kesilir). Uzunluk = `max_members`.
 */
fee_bps: Array<u32>;
  /**
 * Son ödeme tarihinden sonra tanınan ek süre, saniye.
 */
grace_secs: u64;
  /**
 * Kefil kullanılan sıralarda ücretin kefillere giden oranı (baz puan).
 * Kefillerin kalan borcu karşılama oranıyla ölçeklenir.
 */
guarantor_share_bps: u32;
  /**
 * Her turda her üyenin ödediği taksit (USDC, 7 ondalık).
 */
installment: i128;
  /**
 * Üye sayısı; aynı zamanda sıra ve tur sayısı.
 */
max_members: u32;
  mode: Mode;
  /**
 * Bir dönemin (turun) uzunluğu, saniye.
 */
period_secs: u64;
  /**
 * Ücret havuzunun sıralara dağılım ağırlıkları. Uzunluk = `max_members`.
 */
reward_weights: Array<u32>;
  /**
 * Faizsiz modda her pottan kesilen sabit hizmet bedeli.
 */
service_fee: i128;
}





















export interface Client {
  /**
   * Construct and simulate a draw transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Turu kapatır: bütün taksitler ödendiyse potu sıranın sahibine öder,
   * ücreti havuza ayırır ve bir sonraki tura geçer. Herkes çağırabilir;
   * sonuç çağıranın kimliğine bağlı değildir.
   */
  draw: ({group_id}: {group_id: u32}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a join transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Gruba katılır ve 1 taksitlik depozitoyu yatırır. Adres başına tek koltuk.
   */
  join: ({group_id, member}: {group_id: u32, member: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a usdc transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Kontratın kabul ettiği USDC token adresi.
   */
  usdc: (options?: MethodOptions) => Promise<AssembledTransaction<string>>

  /**
   * Construct and simulate a quote transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Sıranın ücreti, net potu, kalan borcu ve tahmini kazancı.
   */
  quote: ({group_id, slot}: {group_id: u32, slot: u32}, options?: MethodOptions) => Promise<AssembledTransaction<Result<SlotQuote>>>

  /**
   * Construct and simulate a vault transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Güvencelerin yatırıldığı vault (yoksa `None`).
   */
  vault: (options?: MethodOptions) => Promise<AssembledTransaction<Option<string>>>

  /**
   * Construct and simulate a commit transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Sırası çakışan üye `sha256(secret)` taahhüdünü verir.
   */
  commit: ({group_id, member, hash}: {group_id: u32, member: string, hash: Buffer}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a member transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   */
  member: ({group_id, addr}: {group_id: u32, addr: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<Member>>>

  /**
   * Construct and simulate a reveal transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Commit penceresi kapandıktan sonra sır açıklanır.
   */
  reveal: ({group_id, member, secret}: {group_id: u32, member: string, secret: Buffer}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a status transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   */
  status: ({group_id}: {group_id: u32}, options?: MethodOptions) => Promise<AssembledTransaction<Result<Group>>>

  /**
   * Construct and simulate a coverage transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Üyenin güvence kaynakları ve kalan borcu.
   */
  coverage: ({group_id, member}: {group_id: u32, member: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<Coverage>>>

  /**
   * Construct and simulate a guarantee transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * `guarantor`, `borrower` için güvence kilitler. Kefil grubun üyesi
   * olmak zorunda değildir; kendine kefil olamaz.
   */
  guarantee: ({group_id, guarantor, borrower, amount}: {group_id: u32, guarantor: string, borrower: string, amount: i128}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a round_due transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Şu anki turun son ödeme anı: `start_ts + (round + 1) × period_secs`.
   * Ek süre (`grace_secs`) bunun üzerine eklenir.
   */
  round_due: ({group_id}: {group_id: u32}, options?: MethodOptions) => Promise<AssembledTransaction<Result<u64>>>

  /**
   * Construct and simulate a prepay_all transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Erken kapama: potu almış üye kalan bütün taksitlerini tek seferde
   * öder; kalan borcu sıfırlanır ve güvenceleri serbest kalır.
   */
  prepay_all: ({group_id, member}: {group_id: u32, member: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<i128>>>

  /**
   * Construct and simulate a reputation transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Güven Pasaportu: tamamlanan döngüler, zamanında ödenen borç ve
   * temerrüt sayısı.
   */
  reputation: ({addr}: {addr: string}, options?: MethodOptions) => Promise<AssembledTransaction<Reputation>>

  /**
   * Construct and simulate a slot_owner transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Döngü başladıktan sonra sıranın kesin sahibi.
   */
  slot_owner: ({group_id, slot}: {group_id: u32, slot: u32}, options?: MethodOptions) => Promise<AssembledTransaction<Result<Option<string>>>>

  /**
   * Construct and simulate a choose_slot transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Üye potu almak istediği sırayı (0 = ilk tur) seçer ya da seçimini
   * değiştirir. Aynı sırayı birden fazla üye isteyebilir; bütün üyeler
   * katılıp her sıranın tek sahibi olduğunda döngü kendiliğinden başlar.
   */
  choose_slot: ({group_id, member, slot}: {group_id: u32, member: string, slot: u32}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a slot_claims transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Bir sırayı isteyen üyeler (döngü başlamadan önce çakışmaları gösterir).
   */
  slot_claims: ({group_id, slot}: {group_id: u32, slot: u32}, options?: MethodOptions) => Promise<AssembledTransaction<Result<Array<string>>>>

  /**
   * Construct and simulate a create_group transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Yeni bir grup kurar. Kurucu otomatik olarak ilk üye olur ve 1 taksitlik
   * katılım depozitosunu yatırır. Parametreler bir daha değiştirilemez.
   */
  create_group: ({creator, params}: {creator: string, params: GroupParams}, options?: MethodOptions) => Promise<AssembledTransaction<Result<u32>>>

  /**
   * Construct and simulate a guarantee_of transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * `guarantor`'ın bu gruptaki `borrower` için kilitli kefilliği.
   */
  guarantee_of: ({group_id, borrower, guarantor}: {group_id: u32, borrower: string, guarantor: string}, options?: MethodOptions) => Promise<AssembledTransaction<i128>>

  /**
   * Construct and simulate a complete_cycle transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Bütün potlar dağıtıldıktan sonra döngüyü kapatır: ücret havuzunu
   * sıralara dağıtır ve katılım depozitolarını iade eder. Herkes çağırabilir.
   */
  complete_cycle: ({group_id}: {group_id: u32}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a guarantee_total transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Adresin bütün gruplardaki toplam kefilliği (limit: `MAX_GUARANTEE_PER_ADDRESS`).
   */
  guarantee_total: ({guarantor}: {guarantor: string}, options?: MethodOptions) => Promise<AssembledTransaction<i128>>

  /**
   * Construct and simulate a pay_installment transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Üye bu turun taksitini öder. Her tur her üye tam bir taksit öder.
   */
  pay_installment: ({group_id, member}: {group_id: u32, member: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a liquidate_missed transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Son ödeme tarihi ve ek süre geçmiş taksiti güvencelerden tahsil eder,
   * %10 ceza uygular. Herkes çağırabilir; cezanın bir kısmı `caller`
   * adresine ödül olarak gider. Grup kesintisiz devam eder.
   */
  liquidate_missed: ({group_id, member, caller}: {group_id: u32, member: string, caller: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a release_guarantee transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Kefil, kalan borç kuralını bozmayacak kadar güvencesini geri alır.
   * Döngü kapandıysa tamamını alır. Serbest kalan tutarı döner.
   */
  release_guarantee: ({group_id, guarantor, borrower}: {group_id: u32, guarantor: string, borrower: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<i128>>>

  /**
   * Construct and simulate a deposit_collateral transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Üye kendi güvence kasasına USDC yatırır.
   */
  deposit_collateral: ({group_id, member, amount}: {group_id: u32, member: string, amount: i128}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

  /**
   * Construct and simulate a required_collateral transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Üyenin kalan borcu, yani tutması gereken asgari güvence.
   */
  required_collateral: ({group_id, member}: {group_id: u32, member: string}, options?: MethodOptions) => Promise<AssembledTransaction<Result<i128>>>

  /**
   * Construct and simulate a withdraw_collateral transaction. Returns an `AssembledTransaction` object which will have a `result` field containing the result of the simulation. If this transaction changes contract state, you will need to call `signAndSend()` on the returned object.
   * Üye kendi kasasından, kalan borç kuralını bozmayacak kadarını çeker.
   */
  withdraw_collateral: ({group_id, member, amount}: {group_id: u32, member: string, amount: i128}, options?: MethodOptions) => Promise<AssembledTransaction<Result<void>>>

}
export class Client extends ContractClient {
  static async deploy<T = Client>(
        /** Constructor/Initialization Args for the contract's `__constructor` method */
        {usdc, vault}: {usdc: string, vault: Option<string>},
    /** Options for initializing a Client as well as for calling a method, with extras specific to deploying. */
    options: MethodOptions &
      Omit<ContractClientOptions, "contractId"> & {
        /** The hash of the Wasm blob, which must already be installed on-chain. */
        wasmHash: Buffer | string;
        /** Salt used to generate the contract's ID. Passed through to {@link Operation.createCustomContract}. Default: random. */
        salt?: Buffer | Uint8Array;
        /** The format used to decode `wasmHash`, if it's provided as a string. */
        format?: "hex" | "base64";
      }
  ): Promise<AssembledTransaction<T>> {
    return ContractClient.deploy({usdc, vault}, options)
  }
  constructor(public readonly options: ContractClientOptions) {
    super(
      new ContractSpec([ "AAAAAAAAAMhUdXJ1IGthcGF0xLFyOiBiw7x0w7xuIHRha3NpdGxlciDDtmRlbmRpeXNlIHBvdHUgc8SxcmFuxLFuIHNhaGliaW5lIMO2ZGVyLArDvGNyZXRpIGhhdnV6YSBhecSxcsSxciB2ZSBiaXIgc29ucmFraSB0dXJhIGdlw6dlci4gSGVya2VzIMOnYcSfxLFyYWJpbGlyOwpzb251w6cgw6dhxJ/EsXJhbsSxbiBraW1sacSfaW5lIGJhxJ9sxLEgZGXEn2lsZGlyLgAAAARkcmF3AAAAAQAAAAAAAAAIZ3JvdXBfaWQAAAAEAAAAAQAAA+kAAAACAAAAAw==",
        "AAAAAAAAAE9HcnViYSBrYXTEsWzEsXIgdmUgMSB0YWtzaXRsaWsgZGVwb3ppdG95dSB5YXTEsXLEsXIuIEFkcmVzIGJhxZ/EsW5hIHRlayBrb2x0dWsuAAAAAARqb2luAAAAAgAAAAAAAAAIZ3JvdXBfaWQAAAAEAAAAAAAAAAZtZW1iZXIAAAAAABMAAAABAAAD6QAAAAIAAAAD",
        "AAAAAAAAACtLb250cmF0xLFuIGthYnVsIGV0dGnEn2kgVVNEQyB0b2tlbiBhZHJlc2kuAAAAAAR1c2RjAAAAAAAAAAEAAAAT",
        "AAAAAAAAAD1TxLFyYW7EsW4gw7xjcmV0aSwgbmV0IHBvdHUsIGthbGFuIGJvcmN1IHZlIHRhaG1pbmkga2F6YW5jxLEuAAAAAAAABXF1b3RlAAAAAAAAAgAAAAAAAAAIZ3JvdXBfaWQAAAAEAAAAAAAAAARzbG90AAAABAAAAAEAAAPpAAAH0AAAAAlTbG90UXVvdGUAAAAAAAAD",
        "AAAAAAAAADRHw7x2ZW5jZWxlcmluIHlhdMSxcsSxbGTEscSfxLEgdmF1bHQgKHlva3NhIGBOb25lYCkuAAAABXZhdWx0AAAAAAAAAAAAAAEAAAPoAAAAEw==",
        "AAAAAAAAAD5TxLFyYXPEsSDDp2FrxLHFn2FuIMO8eWUgYHNoYTI1NihzZWNyZXQpYCB0YWFoaMO8ZMO8bsO8IHZlcmlyLgAAAAAABmNvbW1pdAAAAAAAAwAAAAAAAAAIZ3JvdXBfaWQAAAAEAAAAAAAAAAZtZW1iZXIAAAAAABMAAAAAAAAABGhhc2gAAAPuAAAAIAAAAAEAAAPpAAAAAgAAAAM=",
        "AAAAAAAAAAAAAAAGbWVtYmVyAAAAAAACAAAAAAAAAAhncm91cF9pZAAAAAQAAAAAAAAABGFkZHIAAAATAAAAAQAAA+kAAAfQAAAABk1lbWJlcgAAAAAAAw==",
        "AAAAAAAAADZDb21taXQgcGVuY2VyZXNpIGthcGFuZMSxa3RhbiBzb25yYSBzxLFyIGHDp8Sxa2xhbsSxci4AAAAAAAZyZXZlYWwAAAAAAAMAAAAAAAAACGdyb3VwX2lkAAAABAAAAAAAAAAGbWVtYmVyAAAAAAATAAAAAAAAAAZzZWNyZXQAAAAAA+4AAAAgAAAAAQAAA+kAAAACAAAAAw==",
        "AAAAAAAAAAAAAAAGc3RhdHVzAAAAAAABAAAAAAAAAAhncm91cF9pZAAAAAQAAAABAAAD6QAAB9AAAAAFR3JvdXAAAAAAAAAD",
        "AAAAAAAAACzDnHllbmluIGfDvHZlbmNlIGtheW5ha2xhcsSxIHZlIGthbGFuIGJvcmN1LgAAAAhjb3ZlcmFnZQAAAAIAAAAAAAAACGdyb3VwX2lkAAAABAAAAAAAAAAGbWVtYmVyAAAAAAATAAAAAQAAA+kAAAfQAAAACENvdmVyYWdlAAAAAw==",
        "AAAAAAAAAHNgZ3VhcmFudG9yYCwgYGJvcnJvd2VyYCBpw6dpbiBnw7x2ZW5jZSBraWxpdGxlci4gS2VmaWwgZ3J1YnVuIMO8eWVzaQpvbG1hayB6b3J1bmRhIGRlxJ9pbGRpcjsga2VuZGluZSBrZWZpbCBvbGFtYXouAAAAAAlndWFyYW50ZWUAAAAAAAAEAAAAAAAAAAhncm91cF9pZAAAAAQAAAAAAAAACWd1YXJhbnRvcgAAAAAAABMAAAAAAAAACGJvcnJvd2VyAAAAEwAAAAAAAAAGYW1vdW50AAAAAAALAAAAAQAAA+kAAAACAAAAAw==",
        "AAAAAAAAAHjFnnUgYW5raSB0dXJ1biBzb24gw7ZkZW1lIGFuxLE6IGBzdGFydF90cyArIChyb3VuZCArIDEpIMOXIHBlcmlvZF9zZWNzYC4KRWsgc8O8cmUgKGBncmFjZV9zZWNzYCkgYnVudW4gw7x6ZXJpbmUgZWtsZW5pci4AAAAJcm91bmRfZHVlAAAAAAAAAQAAAAAAAAAIZ3JvdXBfaWQAAAAEAAAAAQAAA+kAAAAGAAAAAw==",
        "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",
        "AAAAAAAAAFNBZHJlc2luIGLDvHTDvG4gZ3J1cGxhcmRha2kgdG9wbGFtIGtlZmlsbGnEn2kgKGxpbWl0OiBgTUFYX0dVQVJBTlRFRV9QRVJfQUREUkVTU2ApLgAAAAAPZ3VhcmFudGVlX3RvdGFsAAAAAAEAAAAAAAAACWd1YXJhbnRvcgAAAAAAABMAAAABAAAACw==",
        "AAAAAAAAAEXDnHllIGJ1IHR1cnVuIHRha3NpdGluaSDDtmRlci4gSGVyIHR1ciBoZXIgw7x5ZSB0YW0gYmlyIHRha3NpdCDDtmRlci4AAAAAAAAPcGF5X2luc3RhbGxtZW50AAAAAAIAAAAAAAAACGdyb3VwX2lkAAAABAAAAAAAAAAGbWVtYmVyAAAAAAATAAAAAQAAA+kAAAACAAAAAw==",
        "AAAAAAAAAMtTb24gw7ZkZW1lIHRhcmloaSB2ZSBlayBzw7xyZSBnZcOnbWnFnyB0YWtzaXRpIGfDvHZlbmNlbGVyZGVuIHRhaHNpbCBlZGVyLAolMTAgY2V6YSB1eWd1bGFyLiBIZXJrZXMgw6dhxJ/EsXJhYmlsaXI7IGNlemFuxLFuIGJpciBrxLFzbcSxIGBjYWxsZXJgCmFkcmVzaW5lIMO2ZMO8bCBvbGFyYWsgZ2lkZXIuIEdydXAga2VzaW50aXNpeiBkZXZhbSBlZGVyLgAAAAAQbGlxdWlkYXRlX21pc3NlZAAAAAMAAAAAAAAACGdyb3VwX2lkAAAABAAAAAAAAAAGbWVtYmVyAAAAAAATAAAAAAAAAAZjYWxsZXIAAAAAABMAAAABAAAD6QAAAAIAAAAD",
        "AAAAAAAAAItLZWZpbCwga2FsYW4gYm9yw6cga3VyYWzEsW7EsSBib3ptYXlhY2FrIGthZGFyIGfDvHZlbmNlc2luaSBnZXJpIGFsxLFyLgpEw7ZuZ8O8IGthcGFuZMSxeXNhIHRhbWFtxLFuxLEgYWzEsXIuIFNlcmJlc3Qga2FsYW4gdHV0YXLEsSBkw7ZuZXIuAAAAABFyZWxlYXNlX2d1YXJhbnRlZQAAAAAAAAMAAAAAAAAACGdyb3VwX2lkAAAABAAAAAAAAAAJZ3VhcmFudG9yAAAAAAAAEwAAAAAAAAAIYm9ycm93ZXIAAAATAAAAAQAAA+kAAAALAAAAAw==",
        "AAAAAAAAAC3DnHllIGtlbmRpIGfDvHZlbmNlIGthc2FzxLFuYSBVU0RDIHlhdMSxcsSxci4AAAAAAAASZGVwb3NpdF9jb2xsYXRlcmFsAAAAAAADAAAAAAAAAAhncm91cF9pZAAAAAQAAAAAAAAABm1lbWJlcgAAAAAAEwAAAAAAAAAGYW1vdW50AAAAAAALAAAAAQAAA+kAAAACAAAAAw==",
        "AAAAAAAAADvDnHllbmluIGthbGFuIGJvcmN1LCB5YW5pIHR1dG1hc8SxIGdlcmVrZW4gYXNnYXJpIGfDvHZlbmNlLgAAAAATcmVxdWlyZWRfY29sbGF0ZXJhbAAAAAACAAAAAAAAAAhncm91cF9pZAAAAAQAAAAAAAAABm1lbWJlcgAAAAAAEwAAAAEAAAPpAAAACwAAAAM=",
        "AAAAAAAAAEzDnHllIGtlbmRpIGthc2FzxLFuZGFuLCBrYWxhbiBib3LDpyBrdXJhbMSxbsSxIGJvem1heWFjYWsga2FkYXLEsW7EsSDDp2VrZXIuAAAAE3dpdGhkcmF3X2NvbGxhdGVyYWwAAAAAAwAAAAAAAAAIZ3JvdXBfaWQAAAAEAAAAAAAAAAZtZW1iZXIAAAAAABMAAAAAAAAABmFtb3VudAAAAAAACwAAAAEAAAPpAAAAAgAAAAM=",
        "AAAAAgAAADxHcnVidW4gZWtvbm9taWsgbW9kdTsga3VydWx1cmtlbiBzZcOnaWxpciwgZGXEn2nFn3RpcmlsZW1lei4AAAAAAAAABE1vZGUAAAACAAAAAAAAAFJTxLFyYXlhIGfDtnJlIMO8Y3JldCAoYGZlZV9icHNgKSwgw7xjcmV0bGVyIGByZXdhcmRfd2VpZ2h0c2Agb3JhbsSxbmRhIGRhxJ/EsWzEsXIuAAAAAAAIU3RhbmRhcmQAAAAAAAAATsOcY3JldCB5b2s7IGhlciBwb3R0YW4gc2FiaXQgYHNlcnZpY2VfZmVlYCBrZXNpbGlyLCDDvHllbGVyZSBlxZ9pdCBkYcSfxLFsxLFyLgAAAAAADEludGVyZXN0RnJlZQ==",
        "AAAABAAAAAAAAAAAAAAABUVycm9yAAAAAAAAGwAAAAAAAAANR3JvdXBOb3RGb3VuZAAAAAAAAAEAAAAAAAAADUludmFsaWRQYXJhbXMAAAAAAAACAAAAAAAAAA1BbHJlYWR5TWVtYmVyAAAAAAAAAwAAAAAAAAAJR3JvdXBGdWxsAAAAAAAABAAAAAAAAAAJTm90TWVtYmVyAAAAAAAABQAAAAAAAAALSW52YWxpZFNsb3QAAAAABgAAAAAAAAAKTm90Rm9ybWluZwAAAAAABwAAAAAAAAAJTm90QWN0aXZlAAAAAAAACAAAAAAAAAALQWxyZWFkeVBhaWQAAAAACQAAAAAAAAAOUm91bmROb3RGdW5kZWQAAAAAAAoAAAAAAAAAEEN5Y2xlTm90RmluaXNoZWQAAAALAAAAAAAAABZJbnN1ZmZpY2llbnRDb2xsYXRlcmFsAAAAAAAMAAAAAAAAAA1JbnZhbGlkQW1vdW50AAAAAAAADQAAAAAAAAANU2VsZkd1YXJhbnRlZQAAAAAAAA4AAAAAAAAAEVRvb01hbnlHdWFyYW50b3JzAAAAAAAADwAAAAAAAAAOR3VhcmFudGVlTGltaXQAAAAAABAAAAAAAAAAC05vR3VhcmFudGVlAAAAABEAAAAAAAAAB05vdExhdGUAAAAAEgAAAAAAAAASSW5zdWZmaWNpZW50QnVmZmVyAAAAAAATAAAAAAAAAAlOb3RXaW5uZXIAAAAAAAAUAAAAAAAAAApOb3RMb3R0ZXJ5AAAAAAAVAAAAAAAAAAxXaW5kb3dDbG9zZWQAAAAWAAAAAAAAAA1Ob3RDb250ZXN0YW50AAAAAAAAFwAAAAAAAAAJQmFkUmV2ZWFsAAAAAAAAGAAAAAAAAAAOTG90dGVyeVBlbmRpbmcAAAAAABkAAAAAAAAABkZyb3plbgAAAAAAGgAAAAAAAAAQQWxyZWFkeUNvbW1pdHRlZAAAABs=",
        "AAAAAQAAAAAAAAAAAAAABUdyb3VwAAAAAAAADgAAAHZQb3R1IGFsbWFtxLHFnyB0ZW1lcnLDvHTDp8O8bGVyaW4gdGFrc2l0bGVyaSBpw6dpbiBsaWtpdCB0YW1wb25kYW4Ka3VsbGFuxLFsYW4gdHV0YXI7IG9ubGFyxLFuIHBvdHVuZGFuIGdlcmkgYWzEsW7EsXIuAAAAAAALYnVmZmVyX3VzZWQAAAAACwAAAB1TxLFyYSBzZcOnbWnFnyDDvHllIHNhecSxc8SxLgAAAAAAAAxjaG9zZW5fY291bnQAAAAEAAAAAAAAAAdjcmVhdG9yAAAAABMAAAA/VG9wbGFuYW4gw7xjcmV0IC8gaGl6bWV0IGJlZGVsaTsgZMO2bmfDvCBzb251bmRhIGRhxJ/EsXTEsWzEsXIuAAAAAAhmZWVfcG9vbAAAAAsAAAApS3VyYW7EsW4gYcOnxLFsZMSxxJ/EsSBhbiAoa3VyYSB5b2tzYSAwKS4AAAAAAAANbG90dGVyeV9zdGFydAAAAAAAAAYAAAAAAAAAB21lbWJlcnMAAAAD6gAAABMAAAAqQnUgdHVyZGEgdGFrc2l0aW5pIMO2ZGVtacWfIMO8eWUgc2F5xLFzxLEuAAAAAAAPcGFpZF90aGlzX3JvdW5kAAAAAAQAAAAAAAAABnBhcmFtcwAAAAAH0AAAAAtHcm91cFBhcmFtcwAAAABaxZ51IGFua2kgdHVyICgwJ2RhbiBiYcWfbGFyKS4gYG1heF9tZW1iZXJzYCBvbGR1xJ91bmRhIGLDvHTDvG4gcG90bGFyIGRhxJ/EsXTEsWxtxLHFn3TEsXIuAAAAAAAFcm91bmQAAAAAAAAEAAAALkTDtm5nw7xuw7xuIGJhxZ9sYWTEscSfxLEgYW4gKEZvcm1pbmcgaWtlbiAwKS4AAAAAAAhzdGFydF90cwAAAAYAAAAAAAAABnN0YXR1cwAAAAAH0AAAAAZTdGF0dXMAAAAAAEdHw7x2ZW5jZWxlciB2YXVsdCd0YSAoQmxlbmQpIG3EsSB0dXR1bHV5b3I/IFN0YW5kYXJ0IG1vZCArIHZhdWx0IHZhcnNhLgAAAAAKdXNlc192YXVsdAAAAAAAAQAAACtWYXVsdCdhIHlhdMSxcsSxbG3EscWfIGfDvHZlbmNlIGFuYXBhcmFzxLEuAAAAAA92YXVsdF9wcmluY2lwYWwAAAAACwAAAFRWYXVsdCBnZXRpcmlzaTsgZMO2bmfDvCBzb251bmRhIGfDvHZlbmNlIHNhaGlwbGVyaW5lIHphbWFuIGHEn8SxcmzEsWtsxLEgZGHEn8SxbMSxci4AAAAKeWllbGRfcG9vbAAAAAAACw==",
        "AAAAAQAAAAAAAAAAAAAABk1lbWJlcgAAAAAADAAAADRUYW1wb25kYW4ga2FyxZ/EsWxhbmFuLCBwb3R1bmRhbiBkw7zFn8O8bGVjZWsgYm9yw6cuAAAAB2FycmVhcnMAAAAACwAAAEZLZW5kaSBrYXNhc8SxICsgYmVrbGV0aWxlbiBwYXkgw5cgc8O8cmUgYmlyaWtpbWkgKGdldGlyaSBwYXnEsSBpw6dpbikuAAAAAAAGY29sX3BzAAAAAAALAAAAAAAAAAZjb2xfdHMAAAAAAAYAAABMS2F0xLFsxLFtIGRlcG96aXRvc3UgKDEgdGFrc2l0KS4gVmF1bHQnYSBnaXRtZXosIGxpa2l0IHRhbXBvbiBvbGFyYWsga2FsxLFyLgAAAAdkZXBvc2l0AAAAAAsAAABEQmHFn2thIGFkcmVzbGVyaW4gYnUgw7x5ZSBpw6dpbiBraWxpdGxlZGnEn2kgZ8O8dmVuY2VsZXJpbiB0b3BsYW3EsS4AAAAKZ3VhcmFudGVlZAAAAAAACwAAADpCdSDDvHlleWUga2VmaWwgb2xhbiBhZHJlc2xlciAoZW4gZmF6bGEgYE1BWF9HVUFSQU5UT1JTYCkuAAAAAAAKZ3VhcmFudG9ycwAAAAAD6gAAABMAAAAAAAAAB2hhc193b24AAAAAAQAAAC1UYWhzaWwgZWRpbGVuIChrYcOnxLFyxLFsYW4pIHRha3NpdCBzYXnEsXPEsS4AAAAAAAAGbWlzc2VkAAAAAAAEAAAAH8OceWVuaW4ga2VuZGkgZ8O8dmVuY2Uga2FzYXPEsS4AAAAADm93bl9jb2xsYXRlcmFsAAAAAAALAAAAGsOWZGVubWnFnyB0YWtzaXQgc2F5xLFzxLEuAAAAAAALcGFpZF9yb3VuZHMAAAAABAAAAChTZcOnaWxlbiBzxLFyYTsgc2XDp2lsbWVkaXlzZSBgTk9fU0xPVGAuAAAABHNsb3QAAAAEAAAAM1BvdHRhbiBiZWtsZXRpbGVuIHBheTsgaGVyIHRha3NpdGxlIHNlcmJlc3Qga2FsxLFyLgAAAAAId2l0aGhlbGQAAAAL",
        "AAAAAgAAABlHcnVidW4geWHFn2FtIGTDtm5nw7xzw7wuAAAAAAAAAAAAAAZTdGF0dXMAAAAAAAQAAAAAAAAAJsOceWVsZXIga2F0xLFsxLF5b3IgdmUgc8SxcmEgc2XDp2l5b3IuAAAAAAAHRm9ybWluZwAAAAAAAAAAUFPEsXJhbGFyIMOnYWvEscWfxLF5b3I6IGNvbW1pdC1yZXZlYWwga3VyYXPEsSBzw7xyw7x5b3IsIGfDvHZlbmNlIMOnZWtpbWkgZG9udWsuAAAAB0xvdHRlcnkAAAAAAAAAAEVEw7ZuZ8O8IHPDvHLDvHlvcjogdGFrc2l0bGVyIMO2ZGVuaXlvciwgcG90IHPEsXJheWxhIGRhxJ/EsXTEsWzEsXlvci4AAAAAAAAGQWN0aXZlAAAAAAAAAAAAQULDvHTDvG4gdHVybGFyIGJpdHRpLCBkZXBveml0b2xhciB2ZSDDvGNyZXQgaGF2dXp1IGRhxJ/EsXTEsWxkxLEuAAAAAAAACUNvbXBsZXRlZAAAAA==",
        "AAAAAQAAAEdCaXIgw7x5ZW5pbiBnw7x2ZW5jZSBkdXJ1bXUuIEt1cmFsOiBwb3R1IGFsbcSxxZ9zYSBgdG90YWwgPj0gcmVxdWlyZWRgLgAAAAAAAAAACENvdmVyYWdlAAAABQAAAAAAAAAKZ3VhcmFudGVlZAAAAAAACwAAAAAAAAADb3duAAAAAAsAAABIS2FsYW4gYm9yw6c6IHBvdHUgYWxtxLHFnyDDvHllbmluIMO2ZGVtZXNpIGdlcmVrZW4gdGFrc2l0bGVyaW4gdG9wbGFtxLEuAAAACHJlcXVpcmVkAAAACwAAAAAAAAAFdG90YWwAAAAAAAALAAAAAAAAAAh3aXRoaGVsZAAAAAs=",
        "AAAAAQAAAFJCaXIgc8SxcmFuxLFuIGVrb25vbWlzaTogIlBvdHUgbmUgemFtYW4gYWxtYWsgaXN0aXlvcnN1bj8iIGVrcmFuxLEgYnVudSBnw7ZzdGVyaXIuAAAAAAAAAAAACVNsb3RRdW90ZQAAAAAAAAYAAAA7RMO2bmfDvCBzb251bmRhIMO8Y3JldCBoYXZ1enVuZGFuIGJ1IHPEsXJheWEgZMO8xZ9lY2VrIHBheS4AAAAAD2V4cGVjdGVkX3Jld2FyZAAAAAALAAAANVBvdCBhbMSxbsSxcmtlbiBrZXNpbGVjZWsgw7xjcmV0IHlhIGRhIGhpem1ldCBiZWRlbGkuAAAAAAAAA2ZlZQAAAAALAAAANcOceWVuaW4gY8O8emRhbsSxbmEgZ2XDp2VjZWsgbmV0IHR1dGFyIChgcG90IC0gZmVlYCkuAAAAAAAACm5ldF9wYXlvdXQAAAAAAAsAAAAkQnLDvHQgcG90ICjDvHllIHNhecSxc8SxIMOXIHRha3NpdCkuAAAAA3BvdAAAAAALAAAAQFBvdCBhbMSxbmTEsWt0YW4gc29ucmEga2FsYW4gYm9yw6c7IGdlcmVrZW4gZ8O8dmVuY2VuaW4gdGFiYW7EsS4AAAAOcmVtYWluaW5nX2RlYnQAAAAAAAsAAAAAAAAABHNsb3QAAAAE",
        "AAAAAQAAAD1Hw7x2ZW4gUGFzYXBvcnR1OiBhZHJlc2UgYmHEn2zEsSwgZGV2cmVkaWxlbWV6IGl0aWJhciBrYXlkxLEuAAAAAAAAAAAAAApSZXB1dGF0aW9uAAAAAAADAAAAKlRlbWVycsO8dHPDvHogdGFtYW1sYW5hbiBkw7ZuZ8O8IHNhecSxc8SxLgAAAAAAEGN5Y2xlc19jb21wbGV0ZWQAAAAEAAAAKlRvcGxhbSB0ZW1lcnLDvHQgc2F5xLFzxLEgKHPEsWbEsXJsYW5tYXopLgAAAAAACGRlZmF1bHRzAAAABAAAADZQb3QgYWzEsW5kxLFrdGFuIHNvbnJhIHphbWFuxLFuZGEgw7ZkZW5lbiBib3LDpyBoYWNtaS4AAAAAAA5vbl90aW1lX3JlcGFpZAAAAAAACw==",
        "AAAAAQAAAEVgY3JlYXRlX2dyb3VwYCBpbGUgdmVyaWxlbiwgc29ucmFkYW4gZGXEn2nFn3RpcmlsZW1leWVuIHBhcmFtZXRyZWxlci4AAAAAAAAAAAAAC0dyb3VwUGFyYW1zAAAAAAkAAABXU8SxcmEgYmHFn8SxbmEgZXJrZW4gYWzEsW0gw7xjcmV0aSAoYmF6IHB1YW4sIHBvdHRhbiBrZXNpbGlyKS4gVXp1bmx1ayA9IGBtYXhfbWVtYmVyc2AuAAAAAAdmZWVfYnBzAAAAA+oAAAAEAAAANlNvbiDDtmRlbWUgdGFyaWhpbmRlbiBzb25yYSB0YW7EsW5hbiBlayBzw7xyZSwgc2FuaXllLgAAAAAACmdyYWNlX3NlY3MAAAAAAAYAAACDS2VmaWwga3VsbGFuxLFsYW4gc8SxcmFsYXJkYSDDvGNyZXRpbiBrZWZpbGxlcmUgZ2lkZW4gb3JhbsSxIChiYXogcHVhbikuCktlZmlsbGVyaW4ga2FsYW4gYm9yY3Uga2FyxZ/EsWxhbWEgb3JhbsSxeWxhIMO2bMOnZWtsZW5pci4AAAAAE2d1YXJhbnRvcl9zaGFyZV9icHMAAAAABAAAADpIZXIgdHVyZGEgaGVyIMO8eWVuaW4gw7ZkZWRpxJ9pIHRha3NpdCAoVVNEQywgNyBvbmRhbMSxaykuAAAAAAALaW5zdGFsbG1lbnQAAAAACwAAADPDnHllIHNhecSxc8SxOyBheW7EsSB6YW1hbmRhIHPEsXJhIHZlIHR1ciBzYXnEsXPEsS4AAAAAC21heF9tZW1iZXJzAAAAAAQAAAAAAAAABG1vZGUAAAfQAAAABE1vZGUAAAAnQmlyIGTDtm5lbWluICh0dXJ1bikgdXp1bmx1xJ91LCBzYW5peWUuAAAAAAtwZXJpb2Rfc2VjcwAAAAAGAAAAT8OcY3JldCBoYXZ1enVudW4gc8SxcmFsYXJhIGRhxJ/EsWzEsW0gYcSfxLFybMSxa2xhcsSxLiBVenVubHVrID0gYG1heF9tZW1iZXJzYC4AAAAADnJld2FyZF93ZWlnaHRzAAAAAAPqAAAABAAAADVGYWl6c2l6IG1vZGRhIGhlciBwb3R0YW4ga2VzaWxlbiBzYWJpdCBoaXptZXQgYmVkZWxpLgAAAAAAAAtzZXJ2aWNlX2ZlZQAAAAAL",
        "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" ]),
      options
    )
  }
  public readonly fromJSON = {
    draw: this.txFromJSON<Result<void>>,
        join: this.txFromJSON<Result<void>>,
        usdc: this.txFromJSON<string>,
        quote: this.txFromJSON<Result<SlotQuote>>,
        vault: this.txFromJSON<Option<string>>,
        commit: this.txFromJSON<Result<void>>,
        member: this.txFromJSON<Result<Member>>,
        reveal: this.txFromJSON<Result<void>>,
        status: this.txFromJSON<Result<Group>>,
        coverage: this.txFromJSON<Result<Coverage>>,
        guarantee: this.txFromJSON<Result<void>>,
        round_due: this.txFromJSON<Result<u64>>,
        prepay_all: this.txFromJSON<Result<i128>>,
        reputation: this.txFromJSON<Reputation>,
        slot_owner: this.txFromJSON<Result<Option<string>>>,
        choose_slot: this.txFromJSON<Result<void>>,
        slot_claims: this.txFromJSON<Result<Array<string>>>,
        create_group: this.txFromJSON<Result<u32>>,
        guarantee_of: this.txFromJSON<i128>,
        complete_cycle: this.txFromJSON<Result<void>>,
        guarantee_total: this.txFromJSON<i128>,
        pay_installment: this.txFromJSON<Result<void>>,
        liquidate_missed: this.txFromJSON<Result<void>>,
        release_guarantee: this.txFromJSON<Result<i128>>,
        deposit_collateral: this.txFromJSON<Result<void>>,
        required_collateral: this.txFromJSON<Result<i128>>,
        withdraw_collateral: this.txFromJSON<Result<void>>
  }
}