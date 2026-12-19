use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, RichText, Stroke, Vec2};

use crate::downloader::{self, DownloadPreset, ProgressEvent};

const BG_WINDOW: Color32 = Color32::from_rgb(17, 18, 20);
const BG_BAR: Color32 = Color32::from_rgb(17, 18, 20);
const BG_CARD: Color32 = Color32::from_rgb(23, 24, 28);
const BG_CHIP: Color32 = Color32::from_rgb(32, 34, 40);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(38, 40, 46);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(236, 238, 242);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(138, 143, 152);
const ACCENT: Color32 = Color32::from_rgb(236, 238, 242);
const SUCCESS: Color32 = Color32::from_rgb(74, 222, 128);
const DANGER: Color32 = Color32::from_rgb(248, 113, 113);
const WARNING: Color32 = Color32::from_rgb(251, 191, 36);

#[derive(Clone, Copy, PartialEq, Eq)]
enum MediaTab {
    Video,
    Audio,
}

enum JobState {
    Downloading {
        percent: f32,
        speed: String,
        eta: String,
        stage: String,
    },
    Done {
        path: PathBuf,
        size: u64,
    },
    Cancelled,
    Failed(String),
}

struct DownloadItem {
    id: u64,
    url: String,
    title: String,
    platform: &'static str,
    platform_rgb: (u8, u8, u8),
    preset: DownloadPreset,
    cancel: Arc<AtomicBool>,
    state: JobState,
}

enum WorkerMsg {
    Event(u64, ProgressEvent),
}

pub struct RustyDownloaderApp {
    url_input: String,
    media_tab: MediaTab,
    preset: DownloadPreset,
    output_dir: PathBuf,
    items: Vec<DownloadItem>,
    next_id: u64,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
    yt_dlp_ok: bool,
    ffmpeg_ok: bool,
    ctx: egui::Context,
}

impl RustyDownloaderApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_theme(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();
        Self {
            url_input: String::new(),
            media_tab: MediaTab::Video,
            preset: DownloadPreset::BestMp4,
            output_dir: downloader::default_download_dir(),
            items: Vec::new(),
            next_id: 1,
            tx,
            rx,
            yt_dlp_ok: downloader::find_tool("yt-dlp").is_some(),
            ffmpeg_ok: downloader::find_tool("ffmpeg").is_some(),
            ctx: cc.egui_ctx.clone(),
        }
    }

    fn is_valid_url(s: &str) -> bool {
        let t = s.trim();
        t.starts_with("http://") || t.starts_with("https://")
    }

    fn paste_from_clipboard(&mut self) -> Option<String> {
        let mut cb = arboard::Clipboard::new().ok()?;
        let text = cb.get_text().ok()?;
        let trimmed = text.trim().to_string();
        if !trimmed.is_empty() {
            self.url_input = trimmed.clone();
            return Some(trimmed);
        }
        None
    }

    fn start_download_url(&mut self, url: String, preset: DownloadPreset) {
        let url = url.trim().to_string();
        if !Self::is_valid_url(&url) || !self.yt_dlp_ok {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let output_dir = self.output_dir.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let (platform, platform_rgb) = downloader::detect_platform(&url);

        self.items.insert(
            0,
            DownloadItem {
                id,
                url: url.clone(),
                title: url.clone(),
                platform,
                platform_rgb,
                preset,
                cancel: cancel.clone(),
                state: JobState::Downloading {
                    percent: 0.0,
                    speed: String::new(),
                    eta: String::new(),
                    stage: "Bağlanıyor...".to_string(),
                },
            },
        );

        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        thread::spawn(move || {
            downloader::run_download(&url, preset, &output_dir, cancel, |ev| {
                let _ = tx.send(WorkerMsg::Event(id, ev));
                ctx.request_repaint();
            });
        });
    }

    fn start_from_input(&mut self) {
        let url = self.url_input.trim().to_string();
        if Self::is_valid_url(&url) {
            let preset = self.preset;
            self.url_input.clear();
            self.start_download_url(url, preset);
        }
    }

    fn poll_messages(&mut self) {
        while let Ok(WorkerMsg::Event(id, ev)) = self.rx.try_recv() {
            let Some(item) = self.items.iter_mut().find(|i| i.id == id) else {
                continue;
            };
            match ev {
                ProgressEvent::Title(t) => item.title = t,
                ProgressEvent::Progress {
                    percent,
                    speed,
                    eta,
                    stage,
                } => {
                    item.state = JobState::Downloading {
                        percent,
                        speed,
                        eta,
                        stage,
                    };
                }
                ProgressEvent::Finished(path, size) => {
                    item.state = JobState::Done { path, size };
                }
                ProgressEvent::Cancelled => {
                    item.state = JobState::Cancelled;
                }
                ProgressEvent::Failed(err) => {
                    item.state = JobState::Failed(err);
                }
            }
        }
    }

    fn pick_output_dir(&mut self) {
        if let Some(dir) = rfd::FileDialog::new()
            .set_title("İndirme Klasörünü Seç")
            .set_directory(&self.output_dir)
            .pick_folder()
        {
            self.output_dir = dir;
        }
    }

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::NONE
            .fill(BG_BAR)
            .inner_margin(egui::Margin::symmetric(16, 11))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE));

        egui::TopBottomPanel::top("top")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("⬇")
                            .color(ACCENT)
                            .size(18.0)
                            .strong(),
                    );
                    ui.label(
                        RichText::new("Rusty Downloader")
                            .color(TEXT_PRIMARY)
                            .size(17.0)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let out = self.output_dir.clone();
                        if pill_button(ui, "📁 Klasörü Aç", false).clicked() {
                            open_path(&out);
                        }
                        status_badge(ui, "ffmpeg", self.ffmpeg_ok);
                        status_badge(ui, "yt-dlp", self.yt_dlp_ok);
                    });
                });
            });
    }

    fn render_input_card(&mut self, ui: &mut egui::Ui) {
        egui::Frame::NONE
            .fill(BG_CARD)
            .inner_margin(egui::Margin::same(16))
            .corner_radius(CornerRadius::same(12))
            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
            .show(ui, |ui| {
                // Header row with detected platform badge
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Video veya Ses Linki")
                            .color(TEXT_PRIMARY)
                            .size(13.5)
                            .strong(),
                    );
                    if Self::is_valid_url(&self.url_input) {
                        let (plat, (r, g, b)) = downloader::detect_platform(&self.url_input);
                        badge(ui, plat, Color32::from_rgb(r, g, b));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let folder_name = self
                            .output_dir
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Klasör");
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(format!("📂 {folder_name}"))
                                        .color(TEXT_SECONDARY)
                                        .size(12.0),
                                )
                                .fill(BG_CHIP)
                                .corner_radius(CornerRadius::same(6)),
                            )
                            .on_hover_text(self.output_dir.display().to_string())
                            .clicked()
                        {
                            self.pick_output_dir();
                        }
                    });
                });

                ui.add_space(10.0);

                // URL Input + Action Buttons
                ui.horizontal(|ui| {
                    let buttons_w = 278.0;
                    let input_w = (ui.available_width() - buttons_w).max(160.0);
                    let resp = ui.add_sized(
                        [input_w, 36.0],
                        egui::TextEdit::singleline(&mut self.url_input)
                            .margin(egui::Margin::symmetric(10, 8))
                            .hint_text("https://youtube.com/watch?v=...  •  TikTok  •  Instagram  •  X"),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.start_from_input();
                    }

                    if ui
                        .add_sized(
                            [78.0, 36.0],
                            egui::Button::new(RichText::new("Yapıştır").size(12.5))
                                .fill(BG_CHIP)
                                .corner_radius(CornerRadius::same(8)),
                        )
                        .clicked()
                    {
                        self.paste_from_clipboard();
                    }

                    if ui
                        .add_sized(
                            [106.0, 36.0],
                            egui::Button::new(RichText::new("⚡ Hızlı İndir").size(12.5))
                                .fill(Color32::from_rgb(48, 72, 92))
                                .corner_radius(CornerRadius::same(8)),
                        )
                        .on_hover_text("Panodaki linki yapıştırıp anında indir")
                        .clicked()
                    {
                        if self.paste_from_clipboard().is_some() {
                            self.start_from_input();
                        }
                    }

                    let valid = Self::is_valid_url(&self.url_input) && self.yt_dlp_ok;
                    let dl_btn = egui::Button::new(
                        RichText::new("İndir")
                            .color(Color32::from_rgb(12, 16, 20))
                            .size(13.5)
                            .strong(),
                    )
                    .fill(if valid {
                        ACCENT
                    } else {
                        Color32::from_rgb(70, 82, 92)
                    })
                    .corner_radius(CornerRadius::same(8));
                    if ui
                        .add_enabled_ui(valid, |ui| ui.add_sized([76.0, 36.0], dl_btn))
                        .inner
                        .clicked()
                    {
                        self.start_from_input();
                    }
                });

                ui.add_space(12.0);

                // Video / Audio Tabs + Format Pills
                ui.horizontal_wrapped(|ui| {
                    let v_sel = self.media_tab == MediaTab::Video;
                    if pill_button(ui, "🎬 Video", v_sel).clicked() {
                        self.media_tab = MediaTab::Video;
                        if !DownloadPreset::VIDEO.contains(&self.preset) {
                            self.preset = DownloadPreset::BestMp4;
                        }
                    }
                    let a_sel = self.media_tab == MediaTab::Audio;
                    if pill_button(ui, "🎵 Ses", a_sel).clicked() {
                        self.media_tab = MediaTab::Audio;
                        if !DownloadPreset::AUDIO.contains(&self.preset) {
                            self.preset = DownloadPreset::Mp3;
                        }
                    }

                    ui.separator();

                    let list = match self.media_tab {
                        MediaTab::Video => DownloadPreset::VIDEO,
                        MediaTab::Audio => DownloadPreset::AUDIO,
                    };
                    for &p in list {
                        let selected = self.preset == p;
                        if format_chip(ui, p.label(), selected).clicked() {
                            self.preset = p;
                        }
                    }
                });
            });
    }

    fn render_queue(&mut self, ui: &mut egui::Ui) {
        let active_count = self
            .items
            .iter()
            .filter(|i| matches!(i.state, JobState::Downloading { .. }))
            .count();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if active_count > 0 {
                    format!("İndirmeler ({active_count} aktif)")
                } else {
                    format!("İndirmeler ({})", self.items.len())
                })
                .color(TEXT_SECONDARY)
                .size(12.5)
                .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let has_finished = self
                    .items
                    .iter()
                    .any(|i| !matches!(i.state, JobState::Downloading { .. }));
                if has_finished && ui.small_button("Bitenleri Temizle").clicked() {
                    self.items
                        .retain(|i| matches!(i.state, JobState::Downloading { .. }));
                }
            });
        });

        ui.add_space(6.0);

        if self.items.is_empty() {
            egui::Frame::NONE
                .fill(BG_CARD.linear_multiply(0.75))
                .inner_margin(egui::Margin::symmetric(20, 42))
                .corner_radius(CornerRadius::same(12))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("⬇").color(ACCENT).size(32.0));
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Hazır — bir link yapıştırıp indirmeye başla")
                                .color(TEXT_PRIMARY)
                                .size(15.5)
                                .strong(),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("İpucu: Linki kopyalayıp doğrudan '⚡ Hızlı İndir' butonuna basabilirsin.")
                                .color(TEXT_SECONDARY)
                                .size(12.0),
                        );
                    });
                });
            return;
        }

        let mut remove_id: Option<u64> = None;
        let mut retry: Option<(String, DownloadPreset)> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for item in &self.items {
                    let (r, g, b) = item.platform_rgb;
                    let plat_color = Color32::from_rgb(r, g, b);

                    egui::Frame::NONE
                        .fill(BG_CARD)
                        .inner_margin(egui::Margin::same(14))
                        .corner_radius(CornerRadius::same(10))
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                badge(ui, item.platform, plat_color);
                                badge(ui, item.preset.badge(), ACCENT);

                                ui.label(
                                    RichText::new(&item.title)
                                        .color(TEXT_PRIMARY)
                                        .size(13.0)
                                        .strong(),
                                );

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    match &item.state {
                                        JobState::Downloading { .. } => {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("■ İptal")
                                                            .color(DANGER)
                                                            .size(11.5),
                                                    )
                                                    .fill(BG_CHIP)
                                                    .corner_radius(CornerRadius::same(6)),
                                                )
                                                .clicked()
                                            {
                                                item.cancel.store(true, Ordering::Relaxed);
                                            }
                                        }
                                        JobState::Done { path, .. } => {
                                            if ui.small_button("✕").clicked() {
                                                remove_id = Some(item.id);
                                            }
                                            if ui.small_button("📁 Göster").clicked() {
                                                reveal(path);
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("▶ Aç")
                                                            .color(SUCCESS)
                                                            .size(11.5),
                                                    )
                                                    .fill(BG_CHIP)
                                                    .corner_radius(CornerRadius::same(6)),
                                                )
                                                .clicked()
                                            {
                                                open_path(path);
                                            }
                                        }
                                        JobState::Failed(_) | JobState::Cancelled => {
                                            if ui.small_button("✕").clicked() {
                                                remove_id = Some(item.id);
                                            }
                                            if ui.small_button("↻ Tekrar").clicked() {
                                                retry = Some((item.url.clone(), item.preset));
                                                remove_id = Some(item.id);
                                            }
                                        }
                                    }
                                });
                            });

                            ui.add_space(8.0);

                            match &item.state {
                                JobState::Downloading {
                                    percent,
                                    speed,
                                    eta,
                                    stage,
                                } => {
                                    let pct_num = (*percent * 100.0).round() as i32;
                                    let mut text = format!("{stage}  •  %{pct_num}");
                                    if !speed.is_empty() {
                                        text.push_str(&format!("  •  {speed}"));
                                    }
                                    if !eta.is_empty() {
                                        text.push_str(&format!("  •  ETA {eta}"));
                                    }
                                    ui.add(
                                        egui::ProgressBar::new(*percent)
                                            .desired_height(16.0)
                                            .corner_radius(CornerRadius::same(6))
                                            .fill(ACCENT)
                                            .text(RichText::new(text).size(11.0).color(Color32::from_rgb(15, 18, 22))),
                                    );
                                }
                                JobState::Done { path, size } => {
                                    let file = path
                                        .file_name()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("dosya");
                                    let size_text = if *size > 0 {
                                        format!("  •  {}", downloader::format_bytes(*size))
                                    } else {
                                        String::new()
                                    };
                                    ui.label(
                                        RichText::new(format!("✓ Tamamlandı: {file}{size_text}"))
                                            .color(SUCCESS)
                                            .size(12.0),
                                    );
                                }
                                JobState::Cancelled => {
                                    ui.label(
                                        RichText::new("⊘ İptal edildi")
                                            .color(WARNING)
                                            .size(12.0),
                                    );
                                }
                                JobState::Failed(err) => {
                                    ui.label(
                                        RichText::new(format!("✕ Hata: {err}"))
                                            .color(DANGER)
                                            .size(11.5),
                                    );
                                }
                            }
                        });
                    ui.add_space(8.0);
                }
            });

        if let Some(id) = remove_id {
            self.items.retain(|i| i.id != id);
        }
        if let Some((url, preset)) = retry {
            self.start_download_url(url, preset);
        }
    }
}

impl eframe::App for RustyDownloaderApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_messages();
        self.render_top_bar(ctx);

        let frame = egui::Frame::NONE
            .fill(BG_WINDOW)
            .inner_margin(egui::Margin::same(16));

        egui::CentralPanel::default()
            .frame(frame)
            .show(ctx, |ui| {
                self.render_input_card(ui);
                ui.add_space(14.0);
                self.render_queue(ui);
            });
    }
}

fn configure_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_WINDOW;
    visuals.panel_fill = BG_BAR;
    visuals.widgets.inactive.bg_fill = BG_CHIP;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(56, 60, 72);
    visuals.widgets.active.bg_fill = Color32::from_rgb(68, 74, 88);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
    visuals.selection.bg_fill = ACCENT.linear_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    ctx.set_visuals(visuals);
}

fn status_badge(ui: &mut egui::Ui, name: &str, ok: bool) {
    let color = if ok { SUCCESS } else { DANGER };
    egui::Frame::NONE
        .fill(color.linear_multiply(0.14))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .stroke(Stroke::new(1.0_f32, color.linear_multiply(0.45)))
        .show(ui, |ui| {
            ui.label(RichText::new(format!("● {name}")).color(color).size(11.0));
        });
}

fn badge(ui: &mut egui::Ui, label: &str, color: Color32) {
    egui::Frame::NONE
        .fill(color.linear_multiply(0.18))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(label).color(color).size(10.5).strong());
        });
}

fn pill_button(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active {
        ACCENT.linear_multiply(0.22)
    } else {
        BG_CHIP
    };
    let fg = if active { ACCENT } else { TEXT_PRIMARY };
    let stroke = if active {
        Stroke::new(1.0_f32, ACCENT.linear_multiply(0.6))
    } else {
        Stroke::new(1.0_f32, BORDER_SUBTLE)
    };
    ui.add(
        egui::Button::new(RichText::new(label).color(fg).size(12.0))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(72.0, 28.0)),
    )
}

fn format_chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let fill = if selected { ACCENT } else { BG_CHIP };
    let fg = if selected {
        Color32::from_rgb(12, 16, 20)
    } else {
        TEXT_PRIMARY
    };
    ui.add(
        egui::Button::new(RichText::new(label).color(fg).size(12.0).strong())
            .fill(fill)
            .corner_radius(CornerRadius::same(7))
            .min_size(Vec2::new(0.0, 28.0)),
    )
}

fn reveal(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        if path.is_file() {
            let _ = Command::new("explorer")
                .arg(format!("/select,{}", path.display()))
                .spawn();
        } else {
            let _ = Command::new("explorer").arg(path).spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let dir = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        let _ = Command::new("xdg-open").arg(dir).spawn();
    }
}

fn open_path(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}
