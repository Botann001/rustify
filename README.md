# Rustify — Spotify Versi Rust

Aplikasi desktop pemutar musik ala Spotify yang dibangun dengan **Tauri v2**, **Rust**, dan **React + TypeScript**.

## Fitur Utama

- **Rust Native Audio Engine & DSP (`src-tauri/src/audio/`)**
  - Decoder native Symphonia `f32` (`MP3`, `M4A/AAC`, `FLAC`, `WAV`, `OGG`, `OPUS`) + `rodio` dengan pemrosesan audio bebas stutter.
  - **10-Band Biquad Equalizer** real-time di Rust lengkap dengan 8 preset (*Flat, Bass Boost, Vocal, Rock, Electronic, Jazz, Pop, Acoustic*).
  - **Real-Time 32-Band FFT Audio Visualizer** (`rustfft`) dirender mulus di `<canvas>`.
  - Kontrol playback lengkap: Play/Pause, Seek, Next/Previous, Volume, Mute, Shuffle, Repeat (Off/All/One), dan Queue.
- **Free Online Search & Full Streaming (`src-tauri/src/online/`)**
  - Katalog global **Deezer Public API** + **Audius Discovery API** (Trending Charts, Search, Artist Page, Album Page) tanpa perlu login atau Spotify Premium.
  - Streaming lagu penuh via `yt-dlp` / Audius dengan smart local stream cache yang langsung mengalir melalui **Rust DSP** (10-Band EQ + FFT Visualizer + Lirik Sinkron).
- **Import Playlist & Album Spotify (Gratis — Tanpa Premium)**
  - Tempel link playlist atau album Spotify publik (`https://open.spotify.com/playlist/...`) untuk langsung menyinkronkan judul, cover art, dan seluruh daftar lagunya ke Rustify.
  - Juga mendukung integrasi opsional **Spotify OAuth 2.0 PKCE & Spotify Connect** di menu Settings.
- **Neural Instant Search (`src-tauri/src/search/`)**
  - Pencarian sub-milidetik berbasis **Character Trigram Cosine Vector + Levenshtein Fuzzy** (tahan *typo*) dan deteksi **Mood & Vibe** (Bahasa Indonesia & Inggris) dengan kartu *Top Neural Result* dan shortcut `Ctrl + K`.
- **Full-Screen Now Playing Mode & Synced Lyrics (`src-tauri/src/lyrics/`)**
  - Mode layar penuh sinematik dengan backdrop blur ambien cover album, FFT visualizer, dan lirik sinkron ukuran besar (tombol `F` / `F11` atau ikon layar penuh di kanan bawah).
  - Lirik tersinkronisasi otomatis dari file `.lrc` lokal dan **LRCLIB** (auto-scroll + klik baris lirik untuk seek).
- **Manajemen Library & Playlist Lokal (`src-tauri/src/library/`, `db.rs`)**
  - Scan folder rekursif dengan ekstraksi metadata ID3/Vorbis & cover art (`lofty`), disimpan di **SQLite (`rusqlite`)** untuk Liked Songs, custom playlist, dan riwayat pemutaran.

## Cara Menjalankan

```powershell
# 1. Install dependensi frontend
npm install

# 2. Jalankan aplikasi desktop (mode development)
npm run tauri dev

# 3. Build aplikasi produksi
npm run tauri build
```

## Shortcut Keyboard

| Shortcut | Fungsi |
| :--- | :--- |
| `Space` | Play / Pause |
| `←` / `→` | Seek mundur / maju 5 detik |
| `M` | Mute / Unmute |
| `Ctrl + K` atau `/` | Buka Neural Instant Search |
| `F` atau `F11` | Masuk / keluar Full-Screen Now Playing |
| `Esc` | Keluar Full-Screen |

## Pengujian

```powershell
# Uji frontend (TypeScript + Vite build)
npm run build

# Uji backend Rust (DSP EQ, FFT, decoder, SQLite, LRC, PKCE, Neural Search)
cd src-tauri
cargo test
```
