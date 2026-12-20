# CommonFund

Stellar üzerinde şirketsiz bir **grup birikim ekosistemi**. Arkadaş grupları telefon, tatil, okul harcı gibi hedefler için birlikte biriktirir; parayı bir şirket değil, Soroban kontratı tutar.

Bu repo fikrin sıfırdan yeniden yapılmış halidir. Eski CommonFund (Monad) reposuyla kod bağlantısı yoktur; oradan kod kopyalama.

Ürünün tam tanımı: "CommonFund — Proje Tanımı" dokümanı. Mekanizma, ekonomi veya kapsamla ilgili bir karar bu dosyayla çelişirse dokümana bak ve kullanıcıya sor.

## Çekirdek mekanizma: Kefilli Güvence Modeli

MVP'deki tek modül **Döngü**: üyeler her dönem aynı taksiti öder, potu sırayla alır.

Kontratın değişmez kuralı:

> **Potu alan üyenin toplam güvencesi ≥ kalan borcu** (kalan taksit sayısı × taksit tutarı)

Güvence üç kaynaktan toplanır:
1. Üyenin kendi güvence kasası
2. Kefil kasaları (başka adreslerin bu üye için kilitlediği USDC)
3. Pottan bekletilen pay (potun bir kısmı kasada kalır, her taksitle serbest kalır)

Diğer kurallar:
- **Sıra seçimi:** Üye potu almak istediği dönemi seçer. Aynı döneme birden fazla talep varsa yalnızca onlar arasında commit-reveal kurası çekilir.
- **Sıraya göre ücret:** Erken sıralar ücret öder (`fee_bps` grup parametresi), ücret geç sıradakilere ve kefillere dağılır.
- **Kademeli serbest bırakma:** Her ödenen taksitle kalan borç azalır, fazla güvence çekilebilir.
- **Temerrüt:** `due + grace` geçtikten sonra `liquidate_missed` herkes tarafından çağrılabilir, çağırana küçük ödül verilir. Tahsilat sırası: **pottan bekletilen pay → kendi kasası → kefil kasası**. Temerrüde düşene %10 ceza uygulanır, itibarı sıfırlanır.
- **Erken kapama:** Potu almış üye kalan tüm taksitleri tek seferde ödeyip çıkabilir (`prepay_all`).
- **Faizsiz mod:** Grup kurulurken seçilir; Blend kapalı, ücret yerine sabit hizmet bedeli.

## Değiştirilemez güvenlik kuralları

Bu kurallar MVP'nin temelidir. Hiçbir özellik için gevşetme; gevşetmek gerekiyorsa önce kullanıcıya sor.

- Grup parametreleri `create_group` sonrası **değiştirilemez**. Admin, owner veya upgrade fonksiyonu **yoktur**.
- Teminat ve taksit olarak **yalnızca USDC** kabul edilir.
- Kura `env.prng()` ile **yapılmaz**; commit-reveal kullanılır. `draw` herkes tarafından çağrılabilir ve sonucu çağıranın kimliğinden bağımsızdır.
- Katılım depozitosu (1 taksit) **Blend dışında**, likit tampon olarak tutulur.
- Kuradan önceki pencerede güvence çekimi dondurulur.
- Blend'deki varlıklar güvence hesabında **%95** değerle sayılır.
- Adres başına grup başına tek koltuk; kişi başına toplam kefillik limiti vardır.
- Fonların durumu için tek doğru kaynak **zincirdir**. Supabase'e bakiye, borç veya güvence durumu yazılmaz.

## Mimari

```
/contracts/commonfund     Soroban kontratı (Rust)
/contracts/mock-vault     Blend yerine geçen test vault'u (aynı trait)
/apps/web                 Next.js (App Router) web uygulaması → Vercel
/apps/web/app/api/keeper  Bekçi tetikleme endpoint'i
/scripts                  deploy, demo döngüsü hazırlama, yerel keeper
/supabase                 migration'lar (yalnızca gerekirse)
```

### Kontrat

- `soroban-sdk`, Stellar CLI ile build ve deploy; ağ: **testnet**.
- Blend erişimi bir `Vault` trait'i arkasında: `BlendVault` (gerçek) ve `MockVault` (sabit APY simülasyonu). Blend entegrasyonu yetişmezse demo `MockVault` ile çalışır.
- Persistent storage TTL'i her `pay_installment` ve `draw` çağrısında `extend_ttl` ile uzatılır.
- Dönem uzunluğu `period_secs` parametresidir. Demo: `60` saniye.

Fonksiyonlar:
```
create_group(params)        join()                    choose_slot(slot)
deposit_collateral(amt)     withdraw_collateral(amt)
guarantee(borrower, amt)    release_guarantee(borrower)
pay_installment()           prepay_all()
commit(hash)                reveal(secret)            draw()
liquidate_missed(member)    complete_cycle()
// okuma
required_collateral(member) status()                 reputation(addr)
```

### Web

- Next.js App Router, TypeScript, Tailwind.
- `@stellar/stellar-sdk` ve Stellar Wallets Kit; birincil cüzdan **Freighter**. Passkey girişi ayrı bir dalda, çalışmazsa Freighter'a düşer.
- Kontrat istemcisi `stellar contract bindings typescript` ile üretilir; elle ABI yazma.
- USDC trustline'ı yoksa onboarding'de "trustline ekle" adımı gösterilir.

### Bekçi (keeper)

- Ödeme tarihlerini izler, gecikmede `liquidate_missed`, dönem sonunda `draw` çağırır.
- Kontrat permissionless olduğu için Bekçi bir kolaylıktır, güvenlik ona bağlı değildir. Arayüzde de "Tahsil et" butonu herkese açıktır.
- **Demo (60 sn dönem):** `pnpm keeper` ile yerel script olarak çalışır.
- **Canlı:** `/api/keeper` Vercel Cron ile tetiklenir. Vercel Hobby planında cron günde bir kez çalışır; daha sık tetikleme Pro plan veya harici tetikleyici gerektirir.
- Keeper'ın imzalama anahtarı yalnızca ödül alabilen, fon tutmayan ayrı bir testnet hesabıdır.

## Canlıya alma

- **Vercel:** `apps/web` deploy edilir. Ortam değişkenleri Vercel panelinde tutulur.
- **Supabase (yalnızca ihtiyaç olursa):** Zincirde tutulması gereksiz ya da gizli kalması gereken off-chain veriler için:
  - `profiles`: adres → takma ad, avatar
  - `invites`: grup davet kodları
  - `guarantee_requests`: kefil davetleri (kabul edilince işlem zincirde yapılır)
  - `push_subscriptions`: bildirim abonelikleri
  - Tüm tablolarda RLS açık. Fon durumu asla burada tutulmaz.

Ortam değişkenleri (`.env.example` güncel tutulur, `.env` commit edilmez):
```
NEXT_PUBLIC_STELLAR_NETWORK=testnet
NEXT_PUBLIC_RPC_URL=
NEXT_PUBLIC_COMMONFUND_CONTRACT_ID=
NEXT_PUBLIC_USDC_CONTRACT_ID=
NEXT_PUBLIC_SUPABASE_URL=
NEXT_PUBLIC_SUPABASE_ANON_KEY=
SUPABASE_SERVICE_ROLE_KEY=
KEEPER_SECRET_KEY=
CRON_SECRET=
```

## Komutlar

```
# kontrat
cd contracts/commonfund
cargo test
stellar contract build
./scripts/deploy-testnet.sh

# web
pnpm install
pnpm dev
pnpm build
pnpm lint

# demo
pnpm demo:seed      # 5 cüzdanla hazır döngü kurar
pnpm keeper         # yerel Bekçi
```

## Test kuralları

- İlk yazılacak test: **temerrüt senaryosu** (2. dönemde potu alan üye ödemeyi bırakır, taksit tahsil edilir, grup devam eder).
- Her tahsilat kaynağı (bekletilen pay, kendi kasa, kefil) ayrı testle doğrulanır.
- Kalan borç kuralı her durum değişikliğinden sonra assert edilir.
- Commit-reveal: açıklamayan üyenin kuradan düşmesi test edilir.
- Kontrat testleri GitHub Actions'ta çalışır; kırmızı test varken merge yok.

## Arayüz kuralları

- Arayüz dili **Türkçe**. Kod, değişken ve commit mesajları İngilizce anahtar kelimelerle, açıklamalar Türkçe olabilir.
- Kelime seçimi: "teminat" değil **güvence**, "faiz" değil **kazanç**. "Blend", "kontrat", "blockchain" kelimeleri arayüzde neredeyse hiç geçmez.
- Cüzdan adresi yerine takma ad ve avatar gösterilir.
- Getiri her zaman "~ tahmini" olarak gösterilir, kesin oran vaat edilmez.
- Renkler (kulüp renkleri, açık tema):
  - Zemin `#FFFFFF`, yüzey `#F4F7FB`
  - Ana mavi `#1F5FD1`, lacivert `#0A2A66`, açık mavi `#DCE8FB`
  - Çizgi `#D5DEEA`, ikincil metin `#5B6B82`
  - Durum: ödendi `#1E8E5A`, bekliyor `#C77700`, gecikti `#C2362F`
- Gradyan, mor ton, neon parıltı ve glassmorphism kullanılmaz.
- Yılbaşı teması ayrı bir katmandır (`theme/seasonal`); kapatıldığında temel tasarım bozulmaz.
- Tasarımlar Stitch'ten gelir; ekranları uygularken tasarımı esas al, renkleri yukarıdaki token'lardan kullan.

## Git ve commit

- Conventional Commits: `feat(contract): ...`, `feat(web): ...`, `test(contract): ...`, `fix: ...`, `docs: ...`, `chore: ...`, `ci: ...`
- Her anlamlı adım ayrı commit. Tek dev commit atma; jüri commit geçmişine bakıyor.
- `main` dalına doğrudan büyük değişiklik yapma; özellik dallarıyla çalış.

## Kapsam dışı (MVP'de yapma)

Ortak kasa, kişisel kumbara, itibara göre azalan güvence, açık artırmalı ücret, SEP-24 TL giriş/çıkışı, koltuk devri, erteleme hakkı. Bunlar yol haritasında; istenmedikçe kod yazma.
