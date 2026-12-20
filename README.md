# CommonFund

Stellar üzerinde şirketsiz grup birikimi. Arkadaş grupları her dönem aynı taksiti öder, potu sırayla alır; parayı bir şirket değil Soroban kontratı tutar. Potu erken alanın kalan borcu her zaman bir güvenceyle karşılanır: kendi kasası, kefilleri ya da pottan bekletilen pay.

Ayrıntılı tanım: [docs/PROJE_TANIMI.md](docs/PROJE_TANIMI.md)

## Yapı

```
contracts/commonfund   Soroban kontratı (Rust)
contracts/mock-vault   Blend yerine geçen test vault'u (aynı arayüz)
packages/commonfund-client  stellar contract bindings typescript çıktısı
apps/web               Next.js arayüzü + /api/keeper (Bekçi)
scripts                testnet deploy ve demo kurulum
deployments            testnet kontrat adresleri
```

## Testnet

| | Adres |
|---|---|
| CommonFund | `CCMIXAJ2FH5ZMVWPPYC5G63H2TJXSDK7J5IQURQS62FILIRFVQNKKPCY` |
| USDC (test varlığı) | `CBET2U6FUPNOIAODJ2D62H3T6KHDVONWNLMKCLGJG5WNEGRFD6B2OHCY` |
| MockVault (%6) | `CBPTRJ33AFVW7GSAVC5UX5VS56O5BPQDQRL7ADXJSZKITKOXQC2T3KC5` |

Testnet'te Circle USDC basılamadığı için demo, kendi çıkardığımız `USDC` test varlığını kullanır.

## Komutlar

```bash
# kontrat
cargo test                    # 85 + 1 test
stellar contract build

# testnet
pnpm deploy:testnet           # USDC, MockVault, CommonFund; .env.local yazar
pnpm demo:seed                # 5 cüzdanla 60 sn dönemli demo döngüsü

# web
pnpm install
pnpm client:build
pnpm dev
pnpm keeper                   # yerel Bekçi (KEEPER_SECRET_KEY .env.local'da)
```

## Kontrat özeti

- `create_group`, `join` (1 taksit depozito), `choose_slot`; çakışmada commit-reveal kurası (`commit`, `reveal`, `draw`)
- `pay_installment`, `draw` (pot dağıtımı, herkes çağırabilir), `prepay_all`, `complete_cycle`
- `deposit_collateral`, `withdraw_collateral`, `guarantee`, `release_guarantee`
- `liquidate_missed`: vade + ek süre sonrası tahsilat (bekletilen pay → kendi kasası → kefiller), %10 ceza, çağırana ödül
- Güvenceler vault'ta getiri kazanır ve %95 değerle sayılır; katılım depozitosu likit tampon olarak dışarıda kalır
- `reputation`: Güven Pasaportu (tamamlanan döngü, zamanında ödenen borç, temerrüt)
- Admin, owner ya da upgrade fonksiyonu yoktur.
