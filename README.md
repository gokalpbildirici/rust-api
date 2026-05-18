# datamakalesite (Data Maka Le Site)

`datamakalesite` Rust ile yazılmış, **Actix-web** tabanlı bir web uygulamasıdır. Uygulama:

- Basit kullanıcı girişi (demo user/pass ile)
- Statik dosyalar ve HTML template’leri
- SQLite veritabanı (CRUD: yerel “items” ve World Bank nüfus verileri silme)
- World Bank API’den son 20 yılın nüfus verisini çekip SQLite’a kaydetme
- Dashboard ve grafik sayfası

> Not: Bu proje örnek/demo amaçlıdır. Gerçek kullanıcı yönetimi, güvenlik ve parola hash’leme dahil edilmemiştir.

---

## Özellikler

- **Authentication**
  - `GET /login_form` → login formunu gösterir.
  - `POST /login` → kullanıcı adı/şifre doğrulayıp başarılıysa dashboard’a yönlendirir.

- **Sayfalar**
  - `GET /` → chart.html render eder, veriyi DB’den alıp template’e gömer.
  - `GET /dashboard` → dashboard.html render eder:
    - Yerel `items` tablosu
    - World Bank `world_bank_population` tablosu

- **CRUD / Silme**
  - `POST /add_item` → `items` tablosuna kayıt ekler.
  - `POST /delete_item` → `items` tablosundan siler.
  - `POST /delete_world_bank_data` → `world_bank_population` tablosundan siler.

- **Harici Veri Toplama**
  - Uygulama açılır açılmaz World Bank API’den `SP.POP.TOTL` göstergesinin
    tüm ülkeler için **son 20 yıl** verisini çeker ve SQLite’a yazar.

---

## Kullandığı Teknolojiler / Bağımlılıklar

`Cargo.toml` içeriğine göre:

- **actix-web**: HTTP server ve routing
- **actix-files**: `/static` servis
- **serde / serde_json**: JSON (World Bank yanıtı) ve struct serileştirme
- **rusqlite** (bundled): SQLite veritabanı
- **reqwest**: World Bank API HTTP çağrıları
- **tokio**: async runtime
- **chrono**: yıl hesapları (Utc.now().year)
- Ek olarak proje içinde template dosyaları:
  - `templates/login.html`
  - `templates/login_failed.html`
  - `templates/dashboard.html`
  - `templates/chart.html`
  - `static/style.css`

---

## Proje Yapısı

- `src/main.rs`
  - Route’lar ve handler fonksiyonları
  - SQLite şema kurulum
  - DB okuma/yazma fonksiyonları
  - World Bank fetch + DB’ye store
- `templates/`
  - HTML template’leri
- `static/`
  - CSS / statik dosyalar
- `datamakale.db`
  - SQLite dosyası (çalıştırıldığında yoksa tablo oluşturulur)

---

## Kurulum ve Çalıştırma

### 1) Gereksinimler
- Rust (stable) ve Cargo

### 2) Çalıştır
```bash
cargo run
```

Sunucu varsayılan olarak:
- `http://127.0.0.1:8080`

### 3) İlk istek
- Uygulama başlarken World Bank nüfus verisini çekmeye çalışır.
- Ağ erişimi yoksa veya World Bank API başarısız olursa hata loglanır.

---

## Kullanıcı Bilgileri (Demo)

Kodda hard-coded olarak şu kullanıcılar var:

- `user1` / `pass1`
- `user2` / `pass2`

---

## Veritabanı Şeması

SQLite dosyası: `datamakale.db`

### 1) `items`
- `id` INTEGER PRIMARY KEY AUTOINCREMENT
- `name` TEXT NOT NULL
- `value` TEXT NOT NULL

### 2) `world_bank_population`
- `id` INTEGER PRIMARY KEY AUTOINCREMENT
- `country_id` TEXT NOT NULL
- `country_name` TEXT NOT NULL
- `date` TEXT NOT NULL
- `value` REAL

---

## World Bank API Detayı

- Endpoint mantığı:
  - Gösterge: `SP.POP.TOTL` (toplam nüfus)
  - Format: `json`
  - Tarih aralığı: `current_year - 20` → `current_year`
  - `per_page=20000` ile sayfa azaltma
- Uygulama JSON response içindeki ikinci elemandan veri dizisini alır.
- Sadece:
  - `value != null`
  - `date` alanı parse edilebiliyorsa
  - DB’ye insert edilir.

---

## Notlar / Dikkat Edilecek Noktalar

- **Güvenlik**: Basit username/password kontrolü var, oturum yönetimi yok.
  - Başarılı login sonrası sadece frontend yönlendirmesi yapılıyor.
- **Performans**: Tüm ülkeler için 20 yıl veriyi çekmek uzun sürebilir ve DB’yi büyütebilir.
- **Template rendering**: Basit string replace ile placeholder değişimi yapılıyor.
- **Hata yönetimi**: Bazı yerlerde `eprintln!` ile loglanıyor.

---

## Lisans

Belirtilmedi (istersen ekleyebilirim).