# Uzay Gemisi Koordinat Savaşı: tasarım

Dokunmatik tahtalar (1920×1080 / 4K) için iki kişilik, bölünmüş ekran analitik
geometri oyunu; kurallar **Amiral Battı** gibidir. Her oyuncunun radarında
(kartezyen koordinat düzleminde) rakibin gizli filosu vardır. Oyuncu bir
noktaya nişan alır, o noktanın koordinatını şıklardan seçer ve doğruysa lazer
ateşlenir: boş, isabet ya da battı. Rakip filosunu ilk batıran kazanır.

Altyapı Pizza Ustası / Alan Savunması ile aynıdır: `winit` + `softbuffer` +
`tiny-skia` + `fontdue` (CPU'da çizim, GPU sürücüsü gerekmez), ses `rodio`.
Harici oyun motoru yoktur.

## Ekran yerleşimi

Ekran dikey olarak ikiye bölünür: sol yarı 1. oyuncu radarı (kobalt
`#0077FF`), sağ yarı 2. oyuncu radarı (mercan `#FF5722`); zemin derin uzay
laciverti `#0F172A`, ızgara `#334155`, eksenler açık gri `#E2E8F0`.

| Bölge | y | İçerik |
|---|---|---|
| Üst radar paneli (%18) | 0–194 | gemi + puan + isabet sayısı, **Düşman Filosu kartı** (her gemi uzunluğu kadar kutucuk ve adı; batan kırmızı, üstü çizili); ortada iki yarıya ortak süre (`2:45`). 2. oyuncuda aynalı |
| Koordinat düzlemi (%82) | 194–1080 | düzlemler dış kenarlara yaslıdır; altta ortada MENÜ (iki dokunuş). Her düzlemde: tam sayı ızgarası, her kesişimde nokta, okları ve `X`/`Y` etiketleriyle eksenler, eksen sayıları, sarı `0` orijin; Orta/Usta'da soluk bölge numaraları I–IV; atış izleri (boş: gri halka, isabet: yanan ✕), batan gemiler (kırmızı çerçeveli kapsül) |

Izgara aralığı Kolay'da 122 px (0…6), Orta/Usta'da 78 px (−5…5); 65"
tahtada parmak ucundan geniştir.

## Durum makinesi

```text
 Menu ──mod seç──► Countdown (3-2-1, 3 sn) ──► Combat (3/5 dk) ──► MatchOver ── TEKRAR OYNA / ANA MENÜ
  ▲                                              │ MENÜ (iki dokunuş) / Esc
  └──────────────────────────────────────────────┘
```

`Combat`, bir oyuncu rakip filosunun son gemisini batırınca hemen ya da süre
dolunca biter. İki oyuncu sıra beklemez, aynı anda ateş eder; birbirinden
bağımsızdır: kendi radarı, avladığı filo, puanı, sorusu ve kilidi.

## Filo

| Mod | Gemiler (nokta sayısı) |
|---|---|
| Kolay (0…6, 49 nokta) | KRUVAZÖR 3, AVCI 2, AVCI 2 |
| Orta / Usta (−5…5, 121 nokta) | ANA GEMİ 4, KRUVAZÖR 3, AVCI 2, AVCI 2 |

* Gemiler tam sayı kesişimlerine yatay ya da dikey ardışık noktalar olarak
  rastgele yerleşir; iki gemi birbirine değmez (çapraz komşuluk dahil).
* İki oyuncunun avladığı filolar ayrı ayrı üretilir: tahta ortak olduğundan
  rakibin radarına bakıp kopya çekilemez; kimse kendi gemisini yerleştirmez
  (yerleştirirken rakip görürdü).

## Nişan, koordinat sorusu, ateş

* Parmak radara inince nişangah en yakın kesişime kilitlenir; o kesişimden
  geçen dikey ve yatay çizgi oyuncu renginde parlar, sayı yazılmaz.
* Parmak sürüklendikçe nişangah kesişimden kesişime atlar (her atlamada tık
  sesi). **Parmak kalkınca koordinat sorusu açılır:** nişan noktasının
  üstünde (yer yoksa altında) "Bu noktanın koordinatı? Seç ve ateş et!" kutusu
  ve büyük şık düğmeleri (en az 170×96 px). Kutu nişan noktasını örtmez.
* Doğru şık lazeri ateşler. Yeni bir kesişime dokunmak soruyu kapatıp yeniden
  nişan aldırır. Parmak radarın dışında kalkarsa soru açılmaz.
* Aynı noktaya ikinci kez ateş edilmez ("zaten ateş ettin" iletisi).
* Bir oyuncunun aynı anda tek nişanı olur; ikinci parmağı yok sayılır.

Şıklar (`cartesian::choices`) doğru cevap ve tipik hatalardan oluşur: x ile
y'nin yer değiştirmesi, işaret hatası (−x, y), (x, −y), (−x, −y), bir birim
kayma. Kolay/Orta'da 3 şık (bir zor çeldirici + komşu), Usta'da 4 şık (üçü
de yer/işaret çeldiricisi). Hepsi düzlemin içindedir ve birbirinden farklıdır.

## Sonuçlar ve puan

* **Boş:** gri halka ve `(x, y) boş`.
* **İsabet:** patlama, kalıcı yanan ✕, `+100`, övgü (her üç isabette bir
  sesli) ve "Geminin devamı yatay ya da dikey komşu noktada!".
* **Battı:** büyük patlama, gemi radarda görünür olur, filo kartında üstü
  çizilir, `+300`, "KRUVAZÖR BATTI! · 2 gemi kaldı", anons "Gemi batırıldı!".
* **Yanlış koordinat:** atış yapılmaz; "Hatalı koordinat! Bu nokta (−3, 4)"
  ve öğretici ipucu (x ile y yer değiştirmiş / x doğru, y yanlış / işaretlere
  dikkat…), doğru nokta sarı halka ve koordinatıyla gösterilir; radar kırmızı
  yanıp söner, **1 sn kilitli**.
* **Kazanma:** rakip filosunu ilk batıran ("Filo yok edildi!"). Süre dolarsa
  en çok gemi batıran, o da eşitse en çok isabet ettiren; yine eşitse
  berabere. Sonuç penceresinde batan gemi, puan, isabet, boş, koordinat
  hatası; öğüt (kaybedene "daha hızlı", hata yapana "daha dikkatli") ve son 3
  koordinat hatası ("(−3, 4) noktası → (4, −3) seçildi").

## Zorluk modları

| Mod | Düzlem | Filo | Şıklar |
|---|---|---|---|
| **Kolay** | 0…6 (1. bölge) | 3 gemi | 3 |
| **Orta** | −5…5 (4 bölge) | 4 gemi | 3 |
| **Usta** | −5…5 | 4 gemi | 4, hepsi yer/işaret çeldiricisi |

## Modüller (`src/`)

| Dosya | Sorumluluk |
|---|---|
| `cartesian.rs` | **Ekran ↔ koordinat dönüşümü**, zorluk ayarları, koordinat şıkları. `window_to_virtual` (gerçek pencere pikseli → 1920×1080 sanal düzlem, siyah kenar boşlukları dahil), `Plane` (`to_screen`, `to_logical`, `snap`: en yakın tam sayı kesişimi, düzlemin yarım birim dışı `None`), `choices`, `miss_hint` |
| `fleet.rs` | Gizli filo: rastgele, birbirine değmeyen yerleşim; `shoot` → boş / isabet / battı |
| `game.rs` | Durum makinesi, `Player` (avlanan filo, atış izleri, puan, kilit, nişan, soru), kurallar, dokunma olayları |
| `input.rs` | `TouchRouter`: Wayland `touch_id` → oyuncu (indiği yarıya göre, kalkana kadar) |
| `render.rs` | Yerleşim (`plane`, `pick_layout`), radar/eksen çizimi, filo kartı, atış izleri, batan gemi, nişangah, soru kutusu, lazer, patlama, menü, geri sayım, maç sonu |
| `canvas.rs` | tiny-skia tuvali, yazı, önbellekli arka plan, tek yuvalı durağan sahne (`layer`) |
| `sound.rs` | Program içinde üretilen efektler (lazer, boş, patlama, batış…) + EMA Lightning anonsları (yoksa espeak-ng) |

Dönüşüm zinciri çözünürlükten bağımsızdır: aynı fiziksel dokunuş 1080p, 4K,
1280×1024 ve 1440p'de aynı kesişime düşer (`cartesian::tests::cozunurlukten_bagimsiz`).

## Başarım

Durağan sahne (zemin, ızgara, panel, filo kartı, atış izleri, batan gemiler)
`Canvas::layer` ile tek yuvalı tam ekran önbellekte tutulur; yalnız puan ya da
atış değişince yeniden çizilir. Her karede yalnız nişangah, soru kutusu,
lazer, patlama, süre ve iletiler çizilir.

## Kullanım

```text
uzaygemisi                        tam ekran
UZAY_PENCERE=1 uzaygemisi         1600×900 pencere
uzaygemisi --onizleme DİZİN       örnek kareleri PNG olarak yazar (UZAY_OLCUM=1 ile ms/kare)
UZAY_SESSIZ=1 uzaygemisi          ses aygıtını açmaz
```

Klavye: menüde `1 2 3` mod, `S` süre (3/5 dk); `M` ses, `Enter` tekrar oyna, `Esc`
menü/çıkış, `F11` tam ekran.
