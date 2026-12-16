# Uzay Gemisi Koordinat Savaşı

*Cartesian coordinate plane battle for two players on touch boards.*

[BacakOS](https://github.com/ortancasamuray/BacakOS) dokunmatik tahtaları (1920×1080 / 4K)
için iki kişilik, bölünmüş ekran eğitsel oyun. Sol yarı 1. oyuncunun (mavi),
sağ yarı 2. oyuncunun (turuncu); iki oyuncu aynı anda kendi yarısına dokunur.

Koordinat düzleminde **Amiral Battı**: her oyuncunun radarında rakibin gizli
filosu vardır. Bir kesişime nişan alınır, parmak kalkınca o noktanın
koordinatı şıklardan seçilir; doğruysa lazer ateşlenir: boş, isabet ya da
battı. Rakip filosunu ilk batıran kazanır; süre biterse en çok gemi batıran.

- Kolay: ilk bölge (0…6), 3 gemi; Orta: dört bölge (−5…5), 4 gemi; Usta: zor şıklar (x/y yer değiştirme, işaret hataları)
- Gemiler birbirine değmez; isabetten sonra devamı yatay ya da dikey komşu noktalarda aranır
- Yanlış koordinatta doğrusu ve yol gösteren ipucu ("x ile y yer değiştirmiş…"), radar 1 sn kilitlenir
- İki oyuncu sıra beklemeden aynı anda oynar; iki filo ayrı yerleşir (kopya çekilemez)
- MENÜ ekranın altında ortada (iki kez dokunma); düğmeler kenarlarda
- Çoklu dokunma: her parmak kendi yarısına yönlendirilir

## Kurulum

BacakOS ve Anadolu Panteri deposunu kullanan sistemlerde:

```sh
sudo apt install uzaygemisi
```

ya da Küme uygulama mağazasında **Anadolu Panteri** rafından.

## Derleme

Rust (2021) gerekir. Çizim CPU'da yapılır (`winit` + `softbuffer` + `tiny-skia`
+ `fontdue`), ses `rodio` ile; GPU sürücüsü ya da oyun motoru gerekmez. Yazı
için sistemde DejaVu Sans Bold (`fonts-dejavu-core`) bulunmalıdır.

```sh
cargo run --release          # çalıştır
cargo test --release         # testler
cargo deb                    # Debian paketi (cargo-deb)
```

Tasarım, durum makinesi, modüller ve kurallar: [TASARIM.md](TASARIM.md).

## Lisans

[GNU Genel Kamu Lisansı 3.0](LICENSE) ya da (isteğe bağlı olarak) daha sonraki bir sürümü
(GPL-3.0-or-later).
