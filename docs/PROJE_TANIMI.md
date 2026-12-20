# CommonFund — Proje Tanımı

Dec 20, 2026 · @beratvarlik

## Özet

CommonFund, Stellar üzerinde çalışan şirketsiz bir **grup birikim ekosistemidir**. Arkadaş grupları, öğrenciler ve küçük topluluklar hayatın büyük anları (telefon, tatil, okul harcı, düğün, bayram) için birlikte biriktirir; parayı bir şirket ya da kişi değil, kimsenin değiştiremeyeceği bir Soroban kontratı tutar.

Ekosistemin çekirdeği **Döngü** modülüdür: üyeler her ay aynı tutarı öder ve potu sırayla alır. Potu erken alan kişinin kalan borcu her zaman bir güvenceyle karşılanır. Bu güvence kişinin kendi kasasından, kefillerinden ya da pottan bekletilen paydan gelebilir.

**Slogan:** Hayatın büyük anları için birlikte biriktir. Güvenini kendin kazan, paranı kod korusun.

**Jüri cümlesi:** Altın gününün gücü sosyal güvendi, zaafı ise o güvenin zorlanamamasıydı. CommonFund sosyal güveni kontrata yazıyor.

## Problem

Grup birikiminde güven ya bir şirkete ya da arkadaşlığa emanet ediliyor ve ikisi de kırılgan. Türkiye’de milyonlarca insan bankadan kredi alamadığı ya da faizden kaçındığı için altın günleri, arkadaş arasında dönen paralar ve Eminevim tipi şirketler gibi yöntemlere başvuruyor.

**Gayriresmi gruplarda (altın günü, arkadaş grubu):**

- Potu erken alan kişi ödemeyi bırakırsa onu zorlayacak bir mekanizma yok; kaybı geride kalanlar üstleniyor.
- Parayı toplayan kişi kaçabilir ya da hata yapabilir.
- Para ve sıra çoğu zaman bir WhatsApp grubunda ve birinin hafızasında takip ediliyor.

**Kurumsal modelde (Eminevim tipi şirketler):**

- Organizasyon ücreti ödeniyor ve para şirketin hesabında duruyor; şirket batarsa birikim riske giriyor.
- Bekleyen para getiri sağlamıyor; enflasyon karşısında en çok, erken alanları finanse eden geç sıradakiler kaybediyor.
- Ürünler ev ve araba gibi büyük, uzun vadeli hedeflere odaklı.

**Tek cümlelik problem:** Grup birikiminde erken alanın ödememesi, organizatörün kötüye kullanması ve geç sıradakilerin karşılıksız risk taşıması sorunlarını çözen, şirketsiz ve güvenilir bir sistem yok.

## Çözüm: Kefilli Güvence Modeli

Kontrat tek bir kuralı uygular: **potu alan kişinin toplam güvencesi, kalan borcundan az olamaz.** Güvencenin kimden geldiği esnektir; böylece parası olmayan kişi de sosyal çevresinin güveniyle erken sıraya geçebilir.

**1. Sıra seçimi.** Her üye potu almak istediği ayı seçer. Aynı ayı birden fazla kişi isterse yalnızca onlar arasında commit-reveal kurası çekilir. Model, kullanıcının ödeme ayını kendisinin seçtiği MoneyFellows’tan esinlenir.

**2. Sıraya göre fiyat.** Erken alan, erken erişimin bedelini öder; bekleyen, borç verme riskinin karşılığını alır.

**3. Güvencenin üç kaynağı.**

| Kaynak | İlham | Nasıl çalışır |
| --- | --- | --- |
| Kendi güvence kasası | Chit fund nakit güvencesi | Kişi kendi parasını kilitler |
| Kefil kasası | Chit fund kefilleri | Arkadaşlar, aile ya da geç sıradakiler güvencenin bir kısmını kilitler |
| Pottan bekletilen pay | MoneyFellows | Potun bir kısmı kasada bekler, her taksitle serbest kalır |

**4. Ücretli kefillik.** Erken alım ücretinin bir kısmı, kefil olunan tutar oranında kefillere gider. Kefil kasası Blend’de getiri de kazanır.

**5. Otomatik tahsilat.** Ödeme süresi ve ek süre dolunca kontratı herkes tetikleyebilir; tetikleyen küçük bir ödül alır. Tahsilat sırası: pottan bekletilen pay, kişinin kendi kasası, kefil kasası. Ödemeyen kişiye %10 ceza uygulanır ve itibarı sıfırlanır; grup kesintisiz devam eder.

**Örnek:** Ayşe’nin parası yok ama potu 1. ayda alması gerekiyor (5 kişi, ayda 100 USDC; kalan borç 400 USDC). Üç arkadaşı 100’er USDC kefil olur, potun 100 USDC’si kasada bekler. Ayşe hemen 400 USDC alır; toplam güvence 400 USDC olduğu için kontrat onaylar.

## Ekosistem modülleri

CommonFund dört modülden oluşur ve hepsini ortak bir itibar katmanı, **Güven Pasaportu** bağlar: bir modülde kazanılan güven diğerlerinde işe yarar.

| Modül | Ne yapar | Örnek | Durum |
| --- | --- | --- | --- |
| Döngü | Sırayla pot alma, kefilli güvence modeliyle | 5 arkadaş ayda 50 USDC öder, sırayla telefon alır | MVP |
| Güven Pasaportu | Tamamlanan döngülerin ve zamanında ödemelerin on-chain kaydı | “2 döngü, 0 gecikme” rozeti | MVP (basit hali) |
| Ortak kasa | Rotasyon yok, herkes aynı hedefe biriktirir | Ev arkadaşları yaz tatili için biriktirir | Yol haritası |
| Kişisel kumbara | Hedefe kilitli bireysel birikim, Blend getirisiyle | Haziran’a kadar 300 USDC | Yol haritası |

Kefil bulamayan kişi önce kumbarada düzenli birikim yaparak itibar kazanır, sonra bu itibarla döngüde erken sıraya geçer. Ev ve araç gibi büyük ve uzun vadeli hedefler bilinçli olarak kapsam dışıdır; kısa döngüler kur riskini küçültür.

## Nasıl çalışır

Bir döngü, grubun kurulmasından son taksite kadar altı aşamadan geçer; potu alan kişi son taksiti ödeyene kadar döngüde kalır.

1. **Grup kurulur.** Kurucu tutarı, kişi sayısını ve dönem uzunluğunu belirler. Parametreler bu andan sonra değiştirilemez; admin yetkisi yoktur.
2. **Üyeler katılır.** Her üye davet linkiyle girer ve 1 taksitlik katılım depozitosu yatırır.
3. **Sıralar seçilir.** Kullanıcıya tek soru sorulur: “Potu ne zaman almak istiyorsun?” Ekran, seçilen sıranın gerektirdiği güvenceyi ve ücreti ya da kazancı gösterir. Erken sıra isteyen güvencesini kendi kasası, kefilleri ve pottan bekletilen payla tamamlar.
4. **Her ay taksitler ödenir ve pot dağıtılır.** Sırada olan kişi potu alır; çakışma varsa commit-reveal kurası çekilir. Kuradan önce kasalardan çekim dondurulur.
5. **Güvence kademeli olarak serbest kalır.** Ödenen her taksitle kalan borç azalır ve aradaki fark kasadan geri çekilebilir.
6. **Döngü kapanır.** Son taksitten sonra kalan güvenceler ve Blend getirisi sahiplerine döner, Güven Pasaportu’na kayıt düşülür. Grup tek tıkla yeni bir döngü başlatabilir.

**Pot alındığında** kişi parayı cüzdanına çekebilir, kumbaraya aktarabilir ya da bekletebilir.

**Erken çıkış.** Potu almış kişi kalan bütün taksitlerini tek seferde ödeyerek (erken kapama) güvencesini serbest bırakır ve çıkar. Potu henüz almamış kişi için koltuk devri yol haritasındadır.

**Temerrüt.** Ödeme süresi ve ek süre dolunca `liquidate_missed` çağrılır. Taksit sırasıyla pottan bekletilen paydan, kişinin kendi kasasından ve kefil kasasından kesilir; grup kesintisiz devam eder.

## Ekonomik model

Erken alan erken erişimin bedelini öder, bekleyen ve kefil olan bu riskin karşılığını alır. Aşağıdaki örnek 5 kişi ve ayda 100 USDC içindir; oranlar başlangıç değerleridir.

| Sıra | Gereken güvence (kalan borç) | Ücret / kazanç |
| --- | --- | --- |
| 1. ay | 400 USDC | %4 ücret öder |
| 2. ay | 300 USDC | %2 ücret öder |
| 3. ay | 200 USDC | Ücretsiz |
| 4. ay | 100 USDC | Ücretlerden pay alır |
| 5. ay | 0 | Ücretlerden en büyük payı alır |

**Ücretlerin dağılımı.** Kefil kullanılan sıralarda ücretin bir kısmı kefillere, kalanı geç sıradakilere gider.

**Blend getirisi.** Yalnızca bekleyen para Blend’e gider ve getirisini parayı kilitleyen alır.

| Para | Blend’e gider mi? | Getiri kime gider? |
| --- | --- | --- |
| Güvence kasası | Evet | Kasanın sahibine |
| Kefil kasası | Evet | Kefile |
| Pottan bekletilen pay | Evet | Potu alan kişiye |
| Kişisel kumbara ve ortak kasa | Evet | Sahibine ya da gruba, katkı oranında |
| Aylık taksitler | Hayır, hemen pot olarak ödenir | — |
| Katılım depozitosu | Hayır, likit tampon olarak dışarıda tutulur | — |

Getiri küçüktür: %6 yıllık varsayımla 4 ay kilitli 400 USDC yaklaşık 8 USDC kazanır. Bu yüzden getiri ana vaat değil, “paran boşta beklemiyor” bonusudur. Arayüz kesin oran yerine tahmini oran gösterir.

**Faizsiz mod.** Grup kurulurken seçilebilir. Blend kapalı olur ve erken alım ücreti yerine sabit bir hizmet bedeli alınır; bu bedel gider paylaşımı olarak gruba dağıtılır.

## Güvenlik garantileri

MVP, kırmızı takım analizinde bulunan kritik açıkların hepsini kapatır.

| Risk | Önlem |
| --- | --- |
| Potu alan ödemeyi bırakır | Güvence her zaman kalan borcu karşılar; otomatik tahsilat ve %10 ceza |
| Kurucu kuralları değiştirir ya da parayı çeker | Parametreler değiştirilemez, admin ve upgrade yetkisi yok |
| Kura manipüle edilir | Commit-reveal kurası; `draw` herkes tarafından tetiklenebilir, sonucu tetikleyen etkileyemez |
| Volatil teminat çöker | Teminat olarak yalnızca USDC kabul edilir |
| Blend’den para çekilemez ya da kötü borç oluşur | 1 taksitlik likit tampon Blend dışında tutulur; Blend’deki varlıklar güvence hesabında %95 değerle sayılır; yalnızca muhafazakâr USDC havuzu |
| Tahsilatı kimse tetiklemez | `liquidate_missed` herkese açık ve ödüllü; Bekçi agent yedek tetikleyici |
| Koltuk alıp ödememe (grief) | Katılım depozitosu; kuradan önce çekim dondurma |
| Sahte hesaplarla kurayı ele geçirme | Davetle katılım, adres başına tek koltuk |
| Kefil riskinin yığılması | Kişi başına toplam kefillik limiti |

## Teknik mimari ve neden Stellar

Stellar, düşük ücretli USDC ödemeleri, TL’ye dönüşüm için SEP-24 anchor altyapısı ve teminat getirisi için Blend gibi hazır yapı taşları sunduğu için seçildi.

**Bileşenler**

- **Soroban kontratı (Rust):** grup, üyelik, kasalar, kura, tahsilat ve itibar kaydı.
- **Blend adapter:** güvence ve kefil kasalarını Blend USDC havuzuna yatırır ve çeker. Aynı arayüzü uygulayan bir mock vault ile test edilir.
- **Web uygulaması:** Next.js veya Vite + React, Stellar Wallets Kit ile Freighter bağlantısı. Passkey girişi paralel bir kolda geliştirilir.
- **Bekçi agent:** ödeme tarihlerini izler, kullanıcıları uyarır, gerektiğinde `liquidate_missed` ve `draw` çağırır.

**Veri yapıları (taslak)**

```rust
Group { token, installment, members: Vec<Address>, slots: Map<u32, Address>,
        period_secs, grace_secs, start_ts, round: u32, mode: Mode, fee_bps: Vec<u32> }
Member { paid_rounds: u32, slot: u32, own_collateral: i128,
         withheld_from_pot: i128, has_won: bool, deposit: i128 }
Guarantee { guarantor: Address, borrower: Address, amount: i128 }
Reputation { cycles_completed: u32, on_time_repaid: i128, defaults: u32 }
```

**Fonksiyonlar**

- `create_group(params)`, `join()`, `choose_slot(slot)`
- `deposit_collateral(amount)`, `withdraw_collateral(amount)`
- `guarantee(borrower, amount)`, `release_guarantee(borrower)`
- `pay_installment()`, `prepay_all()`
- `commit(hash)`, `reveal(secret)`, `draw()`
- `liquidate_missed(member)`, `complete_cycle()`
- Okuma: `required_collateral(member)`, `status()`, `reputation(addr)`

**Teknik notlar**

- Soroban’da zamanlayıcı yoktur; tahsilat ve kura herkesin çağırabileceği fonksiyonlarla tetiklenir.
- Kalıcı verilerin TTL’i her `pay_installment` ve `draw` çağrısında uzatılır.
- Dönem uzunluğu parametredir; demoda 1 ay = 60 saniye.
- USDC classic asset olduğu için onboarding’de trustline kontrolü yapılır.

## MVP kapsamı

MVP, Döngü modülünü kefilli güvence modeliyle uçtan uca çalışır hâle getirir ve temerrüt senaryosunu canlı gösterir.

**Gerçekten yapılacaklar**

- Grup kurma, davetle katılım, katılım depozitosu
- Sıra seçimi ve sıraya göre ücret
- Üç kaynaklı güvence: kendi kasası, kefil kasası, pottan bekletilen pay
- Kalan borç kuralı ve kademeli serbest bırakma
- Çakışmada commit-reveal kurası
- `liquidate_missed` ile otomatik tahsilat, %10 ceza
- Güven Pasaportu’nun basit hali (tamamlanan döngü ve gecikme sayısı)
- Temerrüt senaryosu testleri
- Web arayüzü ve Freighter ile cüzdan bağlantısı

**Yarı gerçek olabilecekler**

- Blend entegrasyonu: gerçek deposit/withdraw tercih edilir, yetişmezse aynı arayüzü uygulayan mock vault
- Passkey girişi: tek bir ekranda çalışan akış, çalışmazsa Freighter
- Bekçi agent: uyarı ve tetikleme scripti

**Kapsam dışı**

- Ortak kasa ve kişisel kumbara (ekosistem vizyonu slaytında gösterilir)
- İtibara göre azalan güvence, açık artırma, TL giriş/çıkışı

## Geliştirme planı

Geliştirme dört fazda ilerler; her faz bir sonrakinin ön koşuludur ve her anlamlı adım ayrı bir commit’tir.

1. **Faz 1 — Kontrat çekirdeği:** grup, üyelik, depozito, sıra seçimi, taksit ödeme, pot dağıtımı.
2. **Faz 2 — Güvence ve temerrüt:** üç kaynaklı güvence, kalan borç kuralı, `liquidate_missed`, ceza, testler. Feedback’e doğrudan cevap veren faz budur; ilk yazılacak test temerrüt senaryosudur.
3. **Faz 3 — Kura, Blend ve itibar:** commit-reveal, Blend adapter (ya da mock vault), Güven Pasaportu kaydı.
4. **Faz 4 — Arayüz ve demo:** web uygulaması, Freighter, Bekçi agent, 60 saniyelik dönemle hazır demo döngüsü, README ve demo videosu.

**Commit planı (Conventional Commits)**

```
chore: proje iskeleti ve Soroban workspace
feat(contract): grup oluşturma, katılım ve depozito
feat(contract): sıra seçimi ve sıraya göre ücret
feat(contract): taksit ödeme ve pot dağıtımı
feat(contract): güvence kasası ve kalan borç kuralı
feat(contract): kefillik ve pottan bekletilen pay
feat(contract): gecikmede otomatik tahsilat ve ceza
test(contract): temerrüt senaryosu testleri
feat(contract): commit-reveal kurası
feat(contract): Blend adapter ve mock vault
feat(contract): Güven Pasaportu kaydı
feat(web): cüzdan bağlantısı ve grup ekranları
feat(web): sıra seçimi ve güvence ekranı
feat(agent): Bekçi uyarı ve tetikleme
ci: GitHub Actions ile kontrat testleri
docs: README, mimari diyagram ve demo videosu
```

## Yol haritası

MVP sonrası geliştirme, ekosistemi tamamlamaya ve güvenin teminat yerine geçmesine odaklanır.

1. **Ekosistem modülleri:** kişisel kumbara ve ortak kasa.
2. **İtibara göre azalan güvence:** itibar yalnızca pot alındıktan sonra zamanında ödenen borç hacmiyle kazanılır ve devredilemez. Teminatsız açıkların toplamı hiçbir zaman risk fonunu aşamaz.
3. **Esneklik:** döngü başına bir kez kullanılabilen erteleme hakkı, koltuk devri, kefillik pozisyonunun devri.
4. **Erişilebilirlik:** passkey ile giriş, SEP-24 anchor ile TL giriş/çıkışı, TRY stablecoin ile TL bazlı gruplar.
5. **Fiyatlama:** erken sıra ücretinin kapalı zarf açık artırmasıyla ya da talebe göre belirlenmesi.
6. **Ticari ölçek:** hukuki görüş, gerekirse lisanslı bir partnerle çalışma; SCF Build Award başvurusu.

## Bilinen sınırlar ve riskler

Çevresinde güvence koyabilecek kimse olmayan kişi MVP’de erken sıraya geçemez; bu kişi geç sırada kazanç sağlar ve itibar biriktirir.

| Sınır | Açıklama | Yaklaşım |
| --- | --- | --- |
| Kur riski | Taksitler USDC, gelir TL; TL değer kaybederse taksitlerin TL karşılığı büyür | Kısa döngüler (3–6 ay), riskin açıkça gösterilmesi, ileride TRY stablecoin |
| Faiz algısı | Faizden kaçınan kullanıcı Blend getirisini ve ücreti faiz sayabilir | Faizsiz mod |
| Regülasyon | Türkiye’de tasarruf finansmanı BDDK lisansına tabi | Konut ve araç hedefleri yok; arkadaş grupları için şirketsiz araç; para kontratta; ticari ölçekte hukuki görüş |
| Gizlilik | Kim ne zaman pot aldı, kim kime kefil oldu zincirde görünür | Arayüzde takma adlar |
| Sıraların dolmaması | Herkes erken sıra isterse grup başlayamaz | MVP’de grup ancak bütün sıralar dolunca başlar |
| Blend bağımlılığı | Getiri değişkendir, havuz riski vardır | Blend isteğe bağlı katman, %95 değerleme, likit tampon |
| Kötü niyetsiz temerrüt | Hastalık ya da iş kaybında ceza sert kalabilir | Yol haritasında erteleme hakkı |

## Sunum ve jüri hazırlığı

Sunumun omurgası canlı temerrüt demosudur: potu alan kişi ödemeyi bırakır, kontrat tahsilatı yapar ve grup devam eder.

**Demo akışı**

1. 5 cüzdanla önceden hazırlanmış bir döngü (1 ay = 60 saniye).
2. Ayşe kefil ve pottan bekletilen payla 1. ayda potu alır.
3. 2\. ayda ödemeyi bırakır; Bekçi uyarır, ek süre dolar.
4. `liquidate_missed` çağrılır; taksit sırayla kasalardan kesilir.
5. Döngü kapanır, güvenceler getirisiyle geri döner, Güven Pasaportu güncellenir.

**Olması gereken slaytlar**

- Problem ve tek cümlelik çözüm
- “Aldığımız feedback → yaptığımız değişiklik” tablosu (2. slayt)
- Kefilli Güvence Modeli ve gerçek dünya ilhamları (chit fund, MoneyFellows, Mission Asset Fund)
- Ekosistem vizyonu ve yol haritası
- Bilinen sınırlar
- Kullanıcı görüşmelerinden çıkan bulgular

**Jürinin soracağı sorular**

- *Parası olmayan erken sıraya nasıl geçer?* Kefilleri ve pottan bekletilen payla; hiçbiri yoksa geç sırada kazanç sağlar ve itibar biriktirir.
- *Bu lisanssız tasarruf finansmanı değil mi?* Konut ve araç hedefi yok, para şirkette değil kontratta duruyor ve ürün arkadaş grupları için tasarlandı. Ticari ölçekte hukuki görüş alınacak.
- *Neden Stellar?* Düşük ücretli USDC ödemeleri, SEP-24 anchor altyapısı ve Blend.

**Hackathon öncesi yapılacaklar**

- [ ] Altın günü yapan, Eminevim kullanan ve öğrenci 10–15 kişiyle kısa görüşme
- [ ] Hackathon tarihleri, süresi ve ekip dağılımının netleştirilmesi
- [ ] Arayüz tasarımının hazırlanması
