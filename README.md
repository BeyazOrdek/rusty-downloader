# Rusty Downloader

YouTube, TikTok, Instagram, X ve yüzlerce siteden video (`MP4`) veya ses (`MP3` / `M4A`) indirmek için ultra hızlı Rust masaüstü uygulaması (`yt-dlp` + `ffmpeg`).

## Özellikler

- **Panodan Yapıştır** ve tek tıkla **İndir**
- **Format / Kalite:** `En İyi MP4`, `1080p MP4`, `720p MP4`, `480p MP4`, `MP3 (Ses)`, `M4A (Ses)`
- **Canlı ilerleme çubuğu:** Yüzde, hız ve ETA göstergesi
- **İndirme kuyruğu:** Birden fazla linki aynı anda indirebilme ve **"Klasörde Göster"**
- Arka planda CMD penceresi açılmaz (`CREATE_NO_WINDOW`)

## Derleme

```bash
cargo build --release
```

Çıktı: `target/release/rusty-downloader.exe`

## Gereksinimler

- `yt-dlp` (`winget install yt-dlp.yt-dlp`)
- `ffmpeg` (`winget install Gyan.FFmpeg`)
