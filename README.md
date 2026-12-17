# HOK Rank Tracker

Aplikasi desktop Windows untuk mencatat progres rank **Honor of Kings (HoK / 王者荣耀)** mode Ranked dan **Peak Tournament (巅峰赛)**, sekaligus menyajikan overlay web untuk OBS Browser Source.

## Fitur

- Mode **Ranked Biasa** (Bronze–Legend + bintang + win rate) dan **Peak Rank** (poin + milestone), bisa dipilih lewat tab di aplikasi.
- Input poin Peak **manual** (misalnya `+11`, `+13`, `−15`) dan **poin awal** absolut (misalnya langsung set ke `1200`).
- Riwayat perubahan terpisah untuk tiap mode; tombol reset riwayat tidak mengubah poin.
- Shortcut global **F1–F6** untuk mencatat hasil tanpa klik (F6 reset statistik rank).
- Overlay OBS memakai **satu URL** yang sama: otomatis menampilkan mode yang sedang aktif.
- State tersimpan di `state.json` di folder tempat `.exe` berada.

## Menjalankan (tanpa build)

Unduh `hok-rank-tracker.exe` dari halaman **Releases**, lalu jalankan di Windows 10/11. Tidak perlu install Rust.

Aplikasi menyalakan server lokal di `http://127.0.0.1:3030`.

## Build dari source

Butuh Rust toolchain edition 2024 (disarankan Rust 1.85+) dan linker C++ untuk Windows (MSVC Build Tools atau MinGW-w64). Repository sudah menyertakan `.cso` shader GPUI di folder `shaders/`, dan `.cargo/config.toml` mengatur `GPUI_SHADERS_DIR` ke folder tersebut. Jadi build release **tidak memerlukan fxc.exe / Windows SDK**.

```bash
cargo build --release
```

Binary ada di `target/release/hok-rank-tracker.exe`.

Jika ingin memakai shader hasil kompilasi sendiri, timpa variabel tersebut sebelum build:

```bash
set GPUI_SHADERS_DIR=E:\path\ke\folder\shaders
cargo build --release
```

## Pakai di OBS

1. Tambah source **Browser**.
2. URL: `http://127.0.0.1:3030`
3. Width `520`, height `200` (bisa disesuaikan).
4. Overlay refresh tiap 500 ms.

Overlay otomatis menampilkan Ranked saat mode `ranked`, atau badge + poin Peak saat mode `peak`.

## Shortcut

| Tombol | Fungsi |
| --- | --- |
| F1 | Menang +1 star |
| F2 | Menang +2 star |
| F3 | Menang +3 star |
| F4 | Kalah −1 star |
| F5 | Kalah 0 (proteksi) |
| F6 | Reset statistik rank (poin Peak tidak ikut) |
| F7 | Salin URL OBS (saat jendela fokus) |

## API lokal

| Endpoint | Keterangan |
| --- | --- |
| `GET /api/state` | State publik (mode, rank, poin, riwayat) |
| `POST /api/result` | `{"win":true,"delta":2}` |
| `POST /api/peak` | `{"delta":11}` atau `{"points":1200}` |
| `POST /api/mode` | `{"mode":"peak"}` atau `{"mode":"ranked"}` |
| `POST /api/reset` | Reset statistik rank |

## Lisensi & aset

Kode sumber dilisensikan MIT (lihat `LICENSE`).

Gambar badge rank di `assets/ranks/` berasal dari aset pihak ketiga (Tencent / Honor of Kings) dan **tidak** termasuk dalam lisensi MIT. Gambar `peak.png` dibuat dengan bantuan AI. Gunakan sesuai hukum dan kebijakan pihak terkait.
