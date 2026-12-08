//! "Leonida dusk": a dark, plain base with a single sunset accent
//! (pink to orange), used only for the brand stripe, the active mode and the
//! primary button. Fonts are Windows' own Segoe UI and Consolas.

use egui::{
    epaint::Shadow, pos2, vec2, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Frame, IconData, Margin, Mesh, Painter, Rect, Response, RichText, Rounding, Sense, Shape,
    Stroke, TextStyle, Ui,
};

pub const BG: Color32 = Color32::from_rgb(0x0C, 0x0A, 0x10);
pub const PANEL: Color32 = Color32::from_rgb(0x11, 0x0E, 0x16);
pub const SURFACE: Color32 = Color32::from_rgb(0x17, 0x13, 0x1D);
pub const SURFACE_HI: Color32 = Color32::from_rgb(0x20, 0x1A, 0x28);
pub const STRIPE: Color32 = Color32::from_rgb(0x1B, 0x16, 0x22);
pub const INPUT: Color32 = Color32::from_rgb(0x0E, 0x0B, 0x13);
pub const HOVER: Color32 = Color32::from_rgb(0x2A, 0x23, 0x34);
pub const ACTIVE: Color32 = Color32::from_rgb(0x32, 0x2A, 0x3E);
pub const BORDER: Color32 = Color32::from_rgb(0x2A, 0x23, 0x33);
pub const BORDER_HI: Color32 = Color32::from_rgb(0x43, 0x39, 0x4F);

pub const TEXT: Color32 = Color32::from_rgb(0xED, 0xE8, 0xF2);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0xCF, 0xC8, 0xD9);
pub const MUTED: Color32 = Color32::from_rgb(0xA0, 0x97, 0xAE);
pub const FAINT: Color32 = Color32::from_rgb(0x6E, 0x66, 0x80);

pub const PINK: Color32 = Color32::from_rgb(0xFF, 0x3D, 0x81);
pub const PINK_DEEP: Color32 = Color32::from_rgb(0xD9, 0x2E, 0x6B);
pub const ORANGE: Color32 = Color32::from_rgb(0xFF, 0x9A, 0x3D);
pub const GREEN: Color32 = Color32::from_rgb(0x3B, 0xD1, 0x8E);
pub const RED: Color32 = Color32::from_rgb(0xFF, 0x5B, 0x6B);
pub const CYAN: Color32 = Color32::from_rgb(0x4F, 0xC3, 0xE8);
pub const AMBER: Color32 = Color32::from_rgb(0xF2, 0xB5, 0x44);

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, apply_style);
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut load = |key: &str, file: &str| -> bool {
        match std::fs::read(format!(r"C:\Windows\Fonts\{file}")) {
            Ok(bytes) => {
                fonts
                    .font_data
                    .insert(key.to_owned(), FontData::from_owned(bytes));
                true
            }
            Err(_) => false,
        }
    };
    let has_ui = load("segoe", "segoeui.ttf");
    let has_sb = load("segoe_sb", "seguisb.ttf");
    let has_mono = load("consolas", "consola.ttf");

    if has_ui {
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe".into());
    }
    if has_mono {
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "consolas".into());
    }
    // Semibold falls back to the regular chain so it always has glyphs.
    let mut sb = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if has_sb {
        sb.insert(0, "segoe_sb".into());
    }
    fonts.families.insert(semibold(), sb);
    ctx.set_fonts(fonts);
}

fn apply_style(s: &mut egui::Style) {
    s.text_styles = [
        (TextStyle::Heading, FontId::new(20.0, semibold())),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(13.5, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();

    let sp = &mut s.spacing;
    sp.item_spacing = vec2(8.0, 8.0);
    sp.button_padding = vec2(12.0, 5.0);
    sp.interact_size = vec2(40.0, 28.0);
    sp.slider_width = 220.0;
    sp.text_edit_width = 240.0;

    let v = &mut s.visuals;
    v.dark_mode = true;
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.extreme_bg_color = INPUT;
    v.faint_bg_color = STRIPE;
    v.code_bg_color = SURFACE_HI;
    v.hyperlink_color = ORANGE;
    v.warn_fg_color = AMBER;
    v.error_fg_color = RED;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(0xFF, 0x3D, 0x81, 60);
    v.selection.stroke = Stroke::new(1.0_f32, PINK);
    v.window_rounding = Rounding::same(10.0);
    v.menu_rounding = Rounding::same(8.0);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow {
        offset: vec2(0.0, 6.0),
        blur: 16.0,
        spread: 0.0,
        color: Color32::from_black_alpha(110),
    };
    v.slider_trailing_fill = true;

    let round = Rounding::same(6.0);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = SURFACE;
    w.noninteractive.weak_bg_fill = SURFACE;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.noninteractive.rounding = round;
    for (wv, bg, border) in [
        (&mut w.inactive, SURFACE_HI, BORDER),
        (&mut w.hovered, HOVER, BORDER_HI),
        (&mut w.active, ACTIVE, PINK),
        (&mut w.open, ACTIVE, BORDER_HI),
    ] {
        wv.bg_fill = bg;
        wv.weak_bg_fill = bg;
        wv.bg_stroke = Stroke::new(1.0_f32, border);
        wv.fg_stroke = Stroke::new(1.5_f32, TEXT);
        wv.rounding = round;
        wv.expansion = 0.0;
    }
}

/// Fills `rect` with a two-colour linear gradient.
pub fn gradient_rect(painter: &Painter, rect: Rect, a: Color32, b: Color32, horizontal: bool) {
    let (tl, tr, bl, br) = if horizontal {
        (a, b, a, b)
    } else {
        (a, a, b, b)
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(Shape::mesh(mesh));
}

pub fn section_label(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text.to_uppercase())
            .size(11.0)
            .color(FAINT)
            .extra_letter_spacing(0.8),
    );
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .family(semibold())
            .size(18.0)
            .color(TEXT),
    );
    ui.label(RichText::new(subtitle).size(13.0).color(MUTED));
    ui.add_space(6.0);
}

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(8.0)
        .inner_margin(Margin::same(14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let resp = ui.add(
        egui::Button::new(RichText::new(text).family(semibold()).color(Color32::WHITE))
            .fill(PINK_DEEP)
            .stroke(Stroke::NONE)
            .rounding(6.0)
            .min_size(vec2(0.0, 32.0)),
    );
    if resp.hovered() {
        ui.painter()
            .rect_filled(resp.rect, 6.0, Color32::from_white_alpha(16));
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn secondary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(TEXT))
            .rounding(6.0)
            .min_size(vec2(0.0, 32.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

pub fn small_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(12.0).color(TEXT_DIM))
            .rounding(5.0)
            .min_size(vec2(0.0, 24.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

pub fn chip(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let (fill, stroke, color) = if selected {
        (SURFACE_HI, Stroke::new(1.0_f32, BORDER_HI), TEXT)
    } else {
        (Color32::TRANSPARENT, Stroke::new(1.0_f32, BORDER), MUTED)
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(12.5).color(color))
            .fill(fill)
            .stroke(stroke)
            .rounding(13.0)
            .min_size(vec2(0.0, 26.0)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
}

/// Status pill with a coloured dot. Painted directly so it lays out the same
/// in left-to-right and right-to-left rows.
pub fn pill(ui: &mut Ui, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(12.5), color);
    let text_size = galley.size();
    let (rect, _) = ui.allocate_exact_size(vec2(text_size.x + 36.0, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 13.0, color.gamma_multiply(0.14));
    p.circle_filled(pos2(rect.left() + 14.0, rect.center().y), 3.5, color);
    p.galley(
        pos2(rect.left() + 25.0, rect.center().y - text_size.y / 2.0),
        galley,
        color,
    );
}

/// A selectable card in the mode list.
pub fn mode_card(ui: &mut Ui, selected: bool, title: &str, desc: &str) -> Response {
    let width = ui.available_width();
    let pad = vec2(14.0, 10.0);
    let title_color = if selected { TEXT } else { TEXT_DIM };
    let title_g =
        ui.painter()
            .layout_no_wrap(title.to_owned(), FontId::new(14.0, semibold()), title_color);
    let desc_g = ui.painter().layout(
        desc.to_owned(),
        FontId::proportional(12.0),
        MUTED,
        width - pad.x * 2.0,
    );
    let title_h = title_g.size().y;
    let height = pad.y * 2.0 + title_h + 2.0 + desc_g.size().y;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if selected {
            p.rect(rect, 8.0, SURFACE_HI, Stroke::new(1.0_f32, BORDER_HI));
            let bar =
                Rect::from_min_size(rect.min + vec2(0.0, 10.0), vec2(3.0, rect.height() - 20.0));
            gradient_rect(p, bar, PINK, ORANGE, false);
        } else if resp.hovered() {
            p.rect_filled(rect, 8.0, SURFACE);
        }
        p.galley(rect.min + pad, title_g, title_color);
        p.galley(rect.min + pad + vec2(0.0, title_h + 2.0), desc_g, MUTED);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

pub fn stat_tile(ui: &mut Ui, label: &str, value: String, color: Color32) {
    Frame::none()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(8.0)
        .inner_margin(Margin::symmetric(12.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).size(11.5).color(FAINT));
            ui.label(
                RichText::new(value)
                    .family(semibold())
                    .size(20.0)
                    .color(color),
            );
        });
}

/// Coloured notice box. Returns true if its dismiss link was clicked.
pub fn notice(ui: &mut Ui, color: Color32, title: &str, body: &str, dismissable: bool) -> bool {
    let mut dismissed = false;
    Frame::none()
        .fill(color.gamma_multiply(0.10))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.45)))
        .rounding(8.0)
        .inner_margin(Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).family(semibold()).color(color));
                if dismissable {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.link(RichText::new("Dismiss").size(12.0)).clicked() {
                            dismissed = true;
                        }
                    });
                }
            });
            ui.label(RichText::new(body).size(13.0).color(TEXT_DIM));
        });
    dismissed
}

pub fn empty_state(ui: &mut Ui, title: &str, body: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(40.0);
        ui.label(
            RichText::new(title)
                .family(semibold())
                .size(15.0)
                .color(TEXT),
        );
        ui.label(RichText::new(body).size(13.0).color(MUTED));
        ui.add_space(40.0);
    });
}

/// 64x64 window icon: rounded square in the accent gradient with a ring.
pub fn app_icon() -> IconData {
    const N: u32 = 64;
    let lerp = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let r = 14.0;
            let cx = fx.clamp(r, N as f32 - r);
            let cy = fy.clamp(r, N as f32 - r);
            let corner = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let alpha = (r - corner + 0.5).clamp(0.0, 1.0);

            let t = (fx + fy) / (2.0 * N as f32);
            let mut c = [
                lerp(PINK.r(), ORANGE.r(), t),
                lerp(PINK.g(), ORANGE.g(), t),
                lerp(PINK.b(), ORANGE.b(), t),
            ];
            let ring = ((fx - 32.0).powi(2) + (fy - 32.0).powi(2)).sqrt();
            let ring_cov = (4.0 - (ring - 15.0).abs()).clamp(0.0, 1.0);
            for (ch, bg) in c.iter_mut().zip([BG.r(), BG.g(), BG.b()]) {
                *ch = lerp(*ch, bg, ring_cov);
            }
            rgba.extend_from_slice(&[c[0], c[1], c[2], (alpha * 255.0) as u8]);
        }
    }
    IconData {
        rgba,
        width: N,
        height: N,
    }
}
