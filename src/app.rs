//! Neobrutalist GUI for the Lenovo battery charge-threshold controller.
//!
//! Design read: single-purpose desktop utility for one user, neobrutalist
//! visual language, dial ENERGY 3 / RHYTHM 2 / MOTION 1.
//! Decisions: hard 0-blur offset shadow and 2.5px black outline carry the
//! identity (that is the whole aesthetic, not decoration); one accent (pink)
//! marks the primary action only; yellow marks the selected preset only.
use std::sync::Arc;

use eframe::egui::style::{HandleShape, WidgetVisuals};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Layout, Margin,
    RichText, ScrollArea, Sense, Slider, Stroke, StrokeKind, Vec2,
};
use eframe::epaint::Shadow;

use crate::backend::{self, Status};

type ApplyResult = Result<String, backend::Error>;

const PRESETS: [u32; 4] = [60, 70, 80, 90];
const START_MIN: u32 = 40;
const STOP_MIN: u32 = 50;

/// Horizontal inset for panel content, so no glyph ever touches the border.
const PAD: i8 = 22;

// ── Neobrutalism palette ──────────────────────────────────────────
const BLACK: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);
const WHITE: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
/// Darkened from #d93069 so white button text clears 4.5:1 (R-25).
const ACCENT: Color32 = Color32::from_rgb(0xc6, 0x2a, 0x5f);
const POP: Color32 = Color32::from_rgb(0xff, 0xd2, 0x33);
const SURFACE: Color32 = WHITE;
const PAGE: Color32 = Color32::from_rgb(0xea, 0xea, 0xe6);
/// Darkened from #0f7b3a so it clears 4.5:1 on the page fill (R-25).
const ON_COLOR: Color32 = Color32::from_rgb(0x0c, 0x6b, 0x32);
const OFF_COLOR: Color32 = Color32::from_rgb(0x9a, 0x2a, 0x2a);
const MUTED: Color32 = Color32::from_rgb(0x50, 0x50, 0x50);
const BORDER: Color32 = BLACK;

/// Hard, unblurred drop shadow: the signature neobrutalist offset block.
const HARD: Shadow = Shadow {
    offset: [5, 5],
    blur: 0,
    spread: 0,
    color: BLACK,
};

fn neo_stroke() -> Stroke {
    Stroke::new(2.5, BORDER)
}

fn heading_family() -> FontFamily {
    FontFamily::Name("neo-heading".into())
}

/// Heavy display + bold body faces pulled from the system, so glyphs never
/// fall back to tofu. Missing files simply leave the built-in fonts in place.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut have_bold = false;
    let mut have_heading = false;

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeuib.ttf") {
        fonts
            .font_data
            .insert("neo-bold".into(), Arc::new(egui::FontData::from_owned(bytes)));
        have_bold = true;
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\ariblk.ttf") {
        fonts
            .font_data
            .insert("neo-heading".into(), Arc::new(egui::FontData::from_owned(bytes)));
        have_heading = true;
    }

    if have_bold {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "neo-bold".into());
    }
    if have_heading {
        fonts
            .families
            .insert(heading_family(), vec!["neo-heading".into()]);
    }

    ctx.set_fonts(fonts);
}

pub fn neo_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::light();
    v.panel_fill = PAGE;
    v.window_fill = PAGE;
    v.window_stroke = neo_stroke();
    v.window_shadow = HARD;
    v.window_corner_radius = CornerRadius::same(0);
    v.menu_corner_radius = CornerRadius::same(0);
    v.popup_shadow = HARD;
    v.extreme_bg_color = PAGE;
    v.faint_bg_color = PAGE;
    v.text_edit_bg_color = Some(WHITE);
    v.code_bg_color = WHITE;
    v.warn_fg_color = ACCENT;
    v.error_fg_color = OFF_COLOR;
    v.override_text_color = Some(BLACK);
    v.button_frame = false;
    v.striped = false;
    v.handle_shape = HandleShape::Rect { aspect_ratio: 0.6 };
    v.widgets.inactive = widget(SURFACE, BLACK);
    v.widgets.noninteractive = widget(BLACK, BLACK);
    v.widgets.hovered = widget(WHITE, BLACK);
    v.widgets.active = widget(ACCENT, BLACK);
    v.widgets.open = widget(ACCENT, BLACK);
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(2.0, BLACK);
    v
}

fn widget(bg: Color32, fg: Color32) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: neo_stroke(),
        corner_radius: CornerRadius::same(0),
        fg_stroke: Stroke::new(2.0, fg),
        expansion: 0.0,
    }
}

/// A neobrutalist button: flat fill, 2.5px black outline, hard offset shadow,
/// and it visibly travels onto its own shadow while pressed.
fn brutal_button(
    ui: &mut egui::Ui,
    text: &str,
    text_color: Color32,
    fill: Color32,
    size: Vec2,
    enabled: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let pressed = enabled && response.is_pointer_button_down_on();
    let shift = if pressed { Vec2::new(3.0, 3.0) } else { Vec2::ZERO };
    let shadow_rect = rect.translate(Vec2::new(4.0, 4.0));
    let face = rect.translate(shift);
    let painter = ui.painter();

    // the offset block, swallowed by the face while held down
    if !pressed {
        painter.rect_filled(shadow_rect, CornerRadius::same(0), BLACK);
    }
    let face_fill = if !enabled {
        PAGE
    } else if pressed {
        fill.gamma_multiply(0.90)
    } else if response.hovered() {
        fill.gamma_multiply(1.10)
    } else {
        fill
    };
    painter.rect_filled(face, CornerRadius::same(0), face_fill);
    painter.rect_stroke(
        face,
        CornerRadius::same(0),
        neo_stroke(),
        StrokeKind::Inside,
    );
    painter.text(
        face.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::new(13.5, heading_family()),
        if enabled {
            text_color
        } else {
            Color32::from_gray(0x6a)
        },
    );

    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    // visible keyboard focus ring, drawn outside so it never eats the border
    if response.has_focus() {
        painter.rect_stroke(
            face.expand(3.0),
            CornerRadius::same(0),
            Stroke::new(2.0, ACCENT),
            StrokeKind::Outside,
        );
    }
    response
}

pub struct App {
    status: Status,
    enabled: bool,
    stop: f32,
    start: f32,
    busy: bool,
    note: String,
    tx: std::sync::mpsc::Sender<ApplyResult>,
    rx: std::sync::mpsc::Receiver<ApplyResult>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(neo_visuals());

        let (tx, rx) = std::sync::mpsc::channel();
        let status = backend::get_status();
        let mut app = Self {
            enabled: status.enabled,
            stop: status.stop as f32,
            start: status.start as f32,
            status,
            busy: false,
            note: String::new(),
            tx,
            rx,
        };
        app.sync_start();
        app.loaded();
        app
    }

    fn loaded(&mut self) {
        self.note = if self.status.battery_key.is_empty() {
            "Baterai tidak terdeteksi".to_owned()
        } else {
            format!("Baterai {} siap diatur", self.status.battery_key)
        };
    }

    fn sync_start(&mut self) {
        self.start = self.start.min((self.stop as u32).saturating_sub(5) as f32);
    }

    fn reload(&mut self) {
        self.status = backend::get_status();
        self.enabled = self.status.enabled;
        self.stop = self.status.stop as f32;
        self.start = self.status.start as f32;
        self.sync_start();
        self.loaded();
    }

    fn apply(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.note = "Menerapkan batasan...".to_owned();
        let (tx, enabled, stop, start) = (
            self.tx.clone(),
            self.enabled,
            self.stop as u32,
            self.start as u32,
        );
        std::thread::spawn(move || {
            let result = if enabled {
                backend::set_on(stop, start)
            } else {
                backend::set_off()
            };
            let _ = tx.send(result);
        });
    }

    fn drain(&mut self, ctx: &egui::Context) {
        let Ok(result) = self.rx.try_recv() else {
            return;
        };
        self.busy = false;
        match result {
            Ok(msg) => {
                self.reload();
                self.note = msg;
            }
            Err(e) => self.note = format!("Gagal: {e}"),
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain(ui.ctx());

        egui::CentralPanel::default().show(ui, |ui| {
            // Panel frame owns the outline and the inset: content can never
            // reach the black edge, which is what made the old layout collide.
            egui::Frame::new()
                .fill(PAGE)
                .stroke(neo_stroke())
                .corner_radius(CornerRadius::same(0))
                .inner_margin(Margin {
                    left: PAD,
                    right: PAD + 6,
                    top: 18,
                    bottom: 18,
                })
                .show(ui, |ui| {
                    // Everything scrolls, so the window stays small and usable
                    // at any height.
                    ScrollArea::vertical()
                        .auto_shrink([false; 2])
                        .show(ui, |ui| {
                            self.body(ui);
                        });
                });
        });
    }
}

impl App {
    /// One vertical stack, one decision per block: status, on/off, limits,
    /// presets, commit.
    fn body(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("CHARGE")
                    .family(heading_family())
                    .size(24.0)
                    .color(BLACK),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("LIMIT")
                    .family(heading_family())
                    .size(24.0)
                    .color(ACCENT),
            );
        });
        ui.add_space(7.0);
        let (bar, _) = ui.allocate_exact_size(Vec2::new(54.0, 5.0), Sense::hover());
        ui.painter().rect_filled(bar, CornerRadius::same(0), POP);
        ui.add_space(9.0);
        ui.label(
            RichText::new("Batas pengisian baterai Lenovo, menjaga usia sel.")
                .size(11.5)
                .color(MUTED),
        );
        ui.add_space(18.0);

        self.status_card(ui);
        ui.add_space(18.0);

        ui.checkbox(&mut self.enabled, " Aktifkan batas pengisian");
        ui.add_space(12.0);

        let interactive = self.enabled && !self.busy;
        let start_max = (self.stop as u32).saturating_sub(5) as f32;
        ui.add_enabled_ui(interactive, |ui| {
            Self::slider_row(ui, "Berhenti mengisi di", &mut self.stop, STOP_MIN as f32, 100.0);
            ui.add_space(16.0);
            Self::slider_row(
                ui,
                "Mulai mengisi lagi di bawah",
                &mut self.start,
                START_MIN as f32,
                start_max,
            );
            ui.add_space(20.0);

            ui.label(RichText::new("PRESET CEPAT").size(11.0).color(MUTED));
            ui.add_space(8.0);
            // Two rows of two: each button is sized from the real available
            // width minus its own shadow, so nothing can clip at the edge.
            let gap = 10.0;
            let shadow = 5.0;
            let btn_w = ((ui.available_width() - gap - shadow) / 2.0).clamp(70.0, 150.0);
            for row in PRESETS.chunks(2) {
                ui.horizontal(|ui| {
                    for p in row {
                        let selected = self.stop as u32 == *p;
                        if brutal_button(
                            ui,
                            &format!("{p}%"),
                            BLACK,
                            if selected { POP } else { SURFACE },
                            Vec2::new(btn_w, 38.0),
                            true,
                        )
                        .clicked()
                        {
                            self.stop = *p as f32;
                            self.sync_start();
                        }
                        ui.add_space(gap);
                    }
                });
                ui.add_space(8.0);
            }
        });
        ui.add_space(20.0);

        ui.horizontal(|ui| {
            if brutal_button(
                ui,
                if self.busy { "MENYIMPAN" } else { "SIMPAN" },
                WHITE,
                ACCENT,
                Vec2::new(140.0, 42.0),
                !self.busy,
            )
            .clicked()
            {
                self.apply();
            }
            ui.add_space(10.0);
            if brutal_button(ui, "MUAT ULANG", BLACK, SURFACE, Vec2::new(120.0, 42.0), true).clicked()
            {
                self.reload();
            }
        });

        ui.add_space(16.0);
        // Square state mark: filled = limit enforced, hollow = not enforced.
        let on = !self.status.battery_key.is_empty() && self.enabled;
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(11.0, 11.0), Sense::hover());
            if on {
                ui.painter().rect_filled(rect, CornerRadius::same(0), ON_COLOR);
            } else {
                ui.painter()
                    .rect_stroke(rect, CornerRadius::same(0), Stroke::new(2.0, MUTED), StrokeKind::Inside);
            }
            ui.add_space(6.0);
            ui.label(RichText::new(&self.note).size(11.5).color(MUTED));
        });
        ui.add_space(8.0);
    }

    fn status_card(&mut self, ui: &mut egui::Ui) {
        let (dot, title, detail) = match &self.status.error {
            Some(e) => (OFF_COLOR, "Tidak terdeteksi".to_owned(), e.clone()),
            None if self.enabled => {
                let (s, t) = (self.start as u32, self.stop as u32);
                (
                    ON_COLOR,
                    format!("Aktif, mulai {s}%, berhenti {t}%"),
                    format!("Mengisi lagi di {s}%, berhenti di {t}%."),
                )
            }
            None => (
                OFF_COLOR,
                "Tidak aktif".to_owned(),
                "Baterai mengisi sampai penuh seperti biasa.".to_owned(),
            ),
        };

        egui::Frame::new()
            .fill(SURFACE)
            .stroke(neo_stroke())
            .corner_radius(CornerRadius::same(0))
            .inner_margin(Margin::symmetric(14, 13))
            .outer_margin(Margin {
                left: 0,
                right: 5,
                top: 0,
                bottom: 5,
            })
            .shadow(HARD)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(0), dot);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(title)
                                .family(heading_family())
                                .size(14.0)
                                .color(BLACK),
                        );
                        ui.label(RichText::new(detail).size(11.5).color(MUTED));
                    });
                });
            });
    }

    fn slider_row(ui: &mut egui::Ui, caption: &str, value: &mut f32, min: f32, max: f32) {
        ui.label(RichText::new(caption).size(11.5).color(MUTED));
        ui.add_space(4.0);
        // Reserve the readout width before drawing, so the rail and the number
        // always fit and never overlap on a narrow window.
        let readout_w = 52.0;
        ui.spacing_mut().slider_width = (ui.available_width() - readout_w - 8.0).max(80.0);
        ui.horizontal(|ui| {
            ui.add(
                Slider::new(value, min..=max)
                    .show_value(false)
                    .trailing_fill(true)
                    .handle_shape(HandleShape::Rect { aspect_ratio: 0.6 }),
            );
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(
                Vec2::new(readout_w, 20.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new(format!("{:.0}%", value))
                            .family(heading_family())
                            .size(15.0)
                            .color(BLACK),
                    );
                },
            );
        });
    }
}
