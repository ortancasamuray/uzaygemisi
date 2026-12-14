# Uzay Gemisi Koordinat Savaşı

*Cartesian coordinate plane battle for two players on touch boards.*

[BacakOS](https://github.com/ortancasamuray/BacakOS) dokunmatik tahtaları (1920×1080 / 4K)
için iki kişilik, bölünmüş ekran eğitsel oyun. Sol yarı 1. oyuncunun (mavi),
sağ yarı 2. oyuncunun (turuncu); iki oyuncu aynı anda kendi yarısına dokunur.

Her oyuncunun kendi radarı (koordinat düzlemi) vardır. Hedef kartındaki noktaya dokunulur, nişangah en yakın tam sayı kesişimine kilitlenir ve gemi ateş eder. Süre bitince en çok hedefi imha eden kazanır.

- Kolay: ilk bölge; Orta/Usta: dört bölge
- Simetri ve öteleme görevleri
- Iskalayınca yol gösteren ipucu ("x doğru, y yanlış…")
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
