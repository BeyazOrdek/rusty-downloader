use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadPreset {
    BestMp4,
    P1080,
    P720,
    P480,
    Mp3,
    M4a,
}

impl DownloadPreset {
    pub const VIDEO: &[DownloadPreset] = &[Self::BestMp4, Self::P1080, Self::P720, Self::P480];
    pub const AUDIO: &[DownloadPreset] = &[Self::Mp3, Self::M4a];

    pub fn label(self) -> &'static str {
        match self {
            Self::BestMp4 => "En İyi MP4",
            Self::P1080 => "1080p MP4",
            Self::P720 => "720p MP4",
            Self::P480 => "480p MP4",
            Self::Mp3 => "MP3 (320k)",
            Self::M4a => "M4A (Orijinal)",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::BestMp4 => "MP4 MAX",
            Self::P1080 => "1080p",
            Self::P720 => "720p",
            Self::P480 => "480p",
            Self::Mp3 => "MP3",
            Self::M4a => "M4A",
        }
    }
}

pub fn detect_platform(url: &str) -> (&'static str, (u8, u8, u8)) {
    let lower = url.to_ascii_lowercase();
    if lower.contains("youtube.com") || lower.contains("youtu.be") {
        ("YouTube", (255, 68, 68))
    } else if lower.contains("tiktok.com") {
        ("TikTok", (0, 242, 234))
    } else if lower.contains("instagram.com") {
        ("Instagram", (228, 64, 95))
    } else if lower.contains("twitter.com") || lower.contains("x.com") {
        ("X", (200, 200, 210))
    } else if lower.contains("twitch.tv") {
        ("Twitch", (145, 70, 255))
    } else if lower.contains("reddit.com") {
        ("Reddit", (255, 69, 0))
    } else {
        ("Web", (96, 205, 255))
    }
}

#[derive(Clone, Debug)]
pub enum ProgressEvent {
    Title(String),
    Progress {
        percent: f32,
        speed: String,
        eta: String,
        stage: String,
    },
    Finished(PathBuf, u64),
    Cancelled,
    Failed(String),
}

pub fn find_tool(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(target_os = "windows") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(&exe);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if name == "ffmpeg" {
            for p in [
                r"C:\msys64\ucrt64\bin\ffmpeg.exe",
                r"C:\msys64\mingw64\bin\ffmpeg.exe",
                r"C:\ffmpeg\bin\ffmpeg.exe",
                r"C:\Program Files\ffmpeg\bin\ffmpeg.exe",
            ] {
                let pb = PathBuf::from(p);
                if pb.is_file() {
                    return Some(pb);
                }
            }
        } else if name == "yt-dlp" {
            if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                let base = PathBuf::from(local).join("Programs").join("Python");
                if let Ok(entries) = std::fs::read_dir(base) {
                    for entry in entries.flatten() {
                        let candidate = entry.path().join("Scripts").join("yt-dlp.exe");
                        if candidate.is_file() {
                            return Some(candidate);
                        }
                    }
                }
            }
        }
    }

    None
}

pub fn default_download_dir() -> PathBuf {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let base = PathBuf::from(profile);
        let dl = base.join("Downloads");
        if dl.is_dir() {
            return dl;
        }
        return base;
    }
    PathBuf::from(".")
}

pub fn run_download(
    url: &str,
    preset: DownloadPreset,
    output_dir: &Path,
    cancel: Arc<AtomicBool>,
    mut on_event: impl FnMut(ProgressEvent),
) {
    let Some(yt_dlp) = find_tool("yt-dlp") else {
        on_event(ProgressEvent::Failed(
            "yt-dlp bulunamadı. Kurmak için: winget install yt-dlp.yt-dlp".to_string(),
        ));
        return;
    };

    let ffmpeg_dir = find_tool("ffmpeg").and_then(|p| p.parent().map(|d| d.to_path_buf()));

    let mut cmd = Command::new(&yt_dlp);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    cmd.env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .args([
            "--newline",
            "--no-quiet",
            "--progress",
            "--no-playlist",
            "--encoding",
            "utf-8",
            "--no-colors",
            "--progress-template",
            "download:RUSTY_PROG|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s",
            "--print",
            "before_dl:RUSTY_TITLE|%(title)s",
            "--print",
            "after_move:RUSTY_FILE|%(filepath)s",
            "-o",
            "%(title).150B.%(ext)s",
            "-P",
        ])
        .arg(output_dir);

    if let Some(dir) = ffmpeg_dir {
        cmd.arg("--ffmpeg-location").arg(dir);
    }

    match preset {
        DownloadPreset::BestMp4 => {
            cmd.args([
                "-f",
                "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/bv*+ba/b",
                "--merge-output-format",
                "mp4",
            ]);
        }
        DownloadPreset::P1080 => {
            cmd.args([
                "-f",
                "bv*[height<=1080][ext=mp4]+ba[ext=m4a]/b[height<=1080][ext=mp4]/bv*[height<=1080]+ba/b",
                "--merge-output-format",
                "mp4",
            ]);
        }
        DownloadPreset::P720 => {
            cmd.args([
                "-f",
                "bv*[height<=720][ext=mp4]+ba[ext=m4a]/b[height<=720][ext=mp4]/bv*[height<=720]+ba/b",
                "--merge-output-format",
                "mp4",
            ]);
        }
        DownloadPreset::P480 => {
            cmd.args([
                "-f",
                "bv*[height<=480][ext=mp4]+ba[ext=m4a]/b[height<=480][ext=mp4]/bv*[height<=480]+ba/b",
                "--merge-output-format",
                "mp4",
            ]);
        }
        DownloadPreset::Mp3 => {
            cmd.args(["-x", "--audio-format", "mp3", "--audio-quality", "0"]);
        }
        DownloadPreset::M4a => {
            cmd.args(["-x", "--audio-format", "m4a", "--audio-quality", "0"]);
        }
    }

    cmd.arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            on_event(ProgressEvent::Failed(format!("yt-dlp başlatılamadı: {e}")));
            return;
        }
    };

    let stderr_handle = child.stderr.take().map(|err| {
        std::thread::spawn(move || {
            let mut last_err = String::new();
            let reader = BufReader::new(err);
            for line in reader.lines().map_while(Result::ok) {
                let t = line.trim();
                if !t.is_empty() && !t.starts_with("WARNING:") {
                    last_err = t.to_string();
                } else if last_err.is_empty() && !t.is_empty() {
                    last_err = t.to_string();
                }
            }
            last_err
        })
    });

    let mut final_path: Option<PathBuf> = None;
    let mut last_pct = 0.0_f32;

    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        for line in reader.lines().map_while(Result::ok) {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                on_event(ProgressEvent::Cancelled);
                return;
            }

            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Some(title) = trimmed.strip_prefix("RUSTY_TITLE|") {
                on_event(ProgressEvent::Title(title.trim().to_string()));
            } else if let Some(file) = trimmed.strip_prefix("RUSTY_FILE|") {
                final_path = Some(PathBuf::from(file.trim()));
            } else if let Some(prog) = trimmed.strip_prefix("RUSTY_PROG|") {
                let mut parts = prog.split('|');
                let pct_str = parts.next().unwrap_or("0").trim().trim_end_matches('%').trim();
                let speed = parts.next().unwrap_or("").trim().to_string();
                let eta = parts.next().unwrap_or("").trim().to_string();
                if let Ok(val) = pct_str.parse::<f32>() {
                    last_pct = (val / 100.0).clamp(0.0, 1.0);
                }
                on_event(ProgressEvent::Progress {
                    percent: last_pct,
                    speed,
                    eta,
                    stage: "İndiriliyor".to_string(),
                });
            } else if trimmed.contains("[Merger]") || trimmed.contains("[ExtractAudio]") {
                on_event(ProgressEvent::Progress {
                    percent: 0.98,
                    speed: String::new(),
                    eta: String::new(),
                    stage: "Birleştiriliyor / dönüştürülüyor...".to_string(),
                });
            }
        }
    }

    if cancel.load(Ordering::Relaxed) {
        let _ = child.kill();
        let _ = child.wait();
        on_event(ProgressEvent::Cancelled);
        return;
    }

    let stderr_msg = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    // Small settle delay to ensure filesystem flushes final file metadata.
    std::thread::sleep(Duration::from_millis(80));

    match child.wait() {
        Ok(status) if status.success() => {
            let path = final_path.unwrap_or_else(|| output_dir.to_path_buf());
            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            on_event(ProgressEvent::Finished(path, size));
        }
        Ok(_) => {
            let msg = if stderr_msg.is_empty() {
                "İndirme başarısız oldu (linki veya ağ bağlantısını kontrol edin).".to_string()
            } else {
                stderr_msg
            };
            on_event(ProgressEvent::Failed(msg));
        }
        Err(e) => on_event(ProgressEvent::Failed(format!("Süreç hatası: {e}"))),
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
