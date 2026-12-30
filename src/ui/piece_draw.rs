use crate::game::PieceKind;
use gtk::graphene;
use gtk::prelude::*;
use gtk::{Snapshot, gdk, gsk, pango};
use gtk4 as gtk;

/// 駒の文字表示。`piece_theme` が "labeled" のときは成り駒も省略しない。
pub fn piece_glyph(kind: PieceKind, piece_theme: &str) -> &'static str {
    if piece_theme == "labeled" {
        return match kind {
            PieceKind::Pawn => "歩",
            PieceKind::Lance => "香",
            PieceKind::Knight => "桂",
            PieceKind::Silver => "銀",
            PieceKind::Gold => "金",
            PieceKind::Bishop => "角",
            PieceKind::Rook => "飛",
            PieceKind::King => "玉",
            PieceKind::PromotedPawn => "と金",
            PieceKind::PromotedLance => "成香",
            PieceKind::PromotedKnight => "成桂",
            PieceKind::PromotedSilver => "成銀",
            PieceKind::PromotedBishop => "馬",
            PieceKind::PromotedRook => "龍",
        };
    }
    match kind {
        PieceKind::Pawn => "歩",
        PieceKind::Lance => "香",
        PieceKind::Knight => "桂",
        PieceKind::Silver => "銀",
        PieceKind::Gold => "金",
        PieceKind::Bishop => "角",
        PieceKind::Rook => "飛",
        PieceKind::King => "玉",
        PieceKind::PromotedPawn => "と",
        PieceKind::PromotedLance => "杏",
        PieceKind::PromotedKnight => "圭",
        PieceKind::PromotedSilver => "全",
        PieceKind::PromotedBishop => "馬",
        PieceKind::PromotedRook => "龍",
    }
}

pub fn color_from_hex(hex: &str) -> gdk::RGBA {
    hex.parse::<gdk::RGBA>()
        .unwrap_or_else(|_| gdk::RGBA::new(0.0, 0.0, 0.0, 1.0))
}

pub struct BoardPalette {
    pub board_top: gdk::RGBA,
    pub board_bottom: gdk::RGBA,
    pub grain: gdk::RGBA,
    pub frame_top: gdk::RGBA,
    pub frame_bottom: gdk::RGBA,
    pub frame_highlight: gdk::RGBA,
    pub frame_border: gdk::RGBA,
    pub line: gdk::RGBA,
    pub star: gdk::RGBA,
    pub coordinate: gdk::RGBA,
    pub shadow: gdk::RGBA,
    pub last_move_fill: gdk::RGBA,
    pub last_move_stroke: gdk::RGBA,
    pub selected_fill: gdk::RGBA,
    pub selected_stroke: gdk::RGBA,
    pub check_fill: gdk::RGBA,
    pub check_stroke: gdk::RGBA,
    pub panel_top: gdk::RGBA,
    pub panel_bottom: gdk::RGBA,
    pub panel_border: gdk::RGBA,
    pub label_bg: gdk::RGBA,
    pub label_fg: gdk::RGBA,
    pub piece_top: gdk::RGBA,
    pub piece_bottom: gdk::RGBA,
    pub piece_highlight_top: gdk::RGBA,
    pub piece_highlight_bottom: gdk::RGBA,
    pub piece_border: gdk::RGBA,
    pub piece_highlight_border: gdk::RGBA,
    pub piece_shadow: gdk::RGBA,
    pub piece_ink: gdk::RGBA,
    pub piece_promoted_ink: gdk::RGBA,
    pub count_fg: gdk::RGBA,
}

pub fn board_palette(theme: &str) -> BoardPalette {
    match theme {
        "light" => BoardPalette {
            board_top: color_from_hex("#fff8e9"),
            board_bottom: color_from_hex("#efddb9"),
            grain: color_from_hex("rgba(150, 115, 65, 0.07)"),
            frame_top: color_from_hex("#d6b07b"),
            frame_bottom: color_from_hex("#a87b45"),
            frame_highlight: color_from_hex("rgba(255, 255, 255, 0.50)"),
            frame_border: color_from_hex("rgba(70, 45, 15, 0.45)"),
            line: color_from_hex("#7b5c32"),
            star: color_from_hex("#5a4020"),
            coordinate: color_from_hex("#8a6a3d"),
            shadow: color_from_hex("rgba(30, 18, 5, 0.22)"),
            last_move_fill: color_from_hex("rgba(255, 190, 60, 0.28)"),
            last_move_stroke: color_from_hex("rgba(220, 140, 20, 0.70)"),
            selected_fill: color_from_hex("rgba(45, 130, 255, 0.20)"),
            selected_stroke: color_from_hex("#1f7ae0"),
            check_fill: color_from_hex("rgba(235, 55, 55, 0.26)"),
            check_stroke: color_from_hex("#d93a3a"),
            panel_top: color_from_hex("#f7e9ce"),
            panel_bottom: color_from_hex("#e6cfa3"),
            panel_border: color_from_hex("rgba(120, 85, 35, 0.45)"),
            label_bg: color_from_hex("#b4894f"),
            label_fg: color_from_hex("#fffaf0"),
            piece_top: color_from_hex("#fffaf0"),
            piece_bottom: color_from_hex("#efdcb8"),
            piece_highlight_top: color_from_hex("#fffef6"),
            piece_highlight_bottom: color_from_hex("#ffeab8"),
            piece_border: color_from_hex("#8c6634"),
            piece_highlight_border: color_from_hex("#1f7ae0"),
            piece_shadow: color_from_hex("rgba(30, 16, 4, 0.28)"),
            piece_ink: color_from_hex("#2a190b"),
            piece_promoted_ink: color_from_hex("#b62a20"),
            count_fg: color_from_hex("#4f2d12"),
        },
        "dark" => BoardPalette {
            board_top: color_from_hex("#6d4f34"),
            board_bottom: color_from_hex("#4a3421"),
            grain: color_from_hex("rgba(20, 10, 4, 0.16)"),
            frame_top: color_from_hex("#3d2a1a"),
            frame_bottom: color_from_hex("#21150c"),
            frame_highlight: color_from_hex("rgba(255, 210, 150, 0.18)"),
            frame_border: color_from_hex("rgba(0, 0, 0, 0.65)"),
            line: color_from_hex("#b89364"),
            star: color_from_hex("#e0c295"),
            coordinate: color_from_hex("#d0af82"),
            shadow: color_from_hex("rgba(0, 0, 0, 0.50)"),
            last_move_fill: color_from_hex("rgba(255, 190, 80, 0.30)"),
            last_move_stroke: color_from_hex("rgba(255, 200, 100, 0.85)"),
            selected_fill: color_from_hex("rgba(90, 170, 255, 0.28)"),
            selected_stroke: color_from_hex("#7fc0ff"),
            check_fill: color_from_hex("rgba(255, 80, 80, 0.32)"),
            check_stroke: color_from_hex("#ff8080"),
            panel_top: color_from_hex("#4d3623"),
            panel_bottom: color_from_hex("#362416"),
            panel_border: color_from_hex("rgba(0, 0, 0, 0.60)"),
            label_bg: color_from_hex("#2b1b0f"),
            label_fg: color_from_hex("#f7e8cf"),
            piece_top: color_from_hex("#fbf3e3"),
            piece_bottom: color_from_hex("#e2cfa9"),
            piece_highlight_top: color_from_hex("#fffdf4"),
            piece_highlight_bottom: color_from_hex("#ffe8b0"),
            piece_border: color_from_hex("#6f5735"),
            piece_highlight_border: color_from_hex("#7fc0ff"),
            piece_shadow: color_from_hex("rgba(0, 0, 0, 0.45)"),
            piece_ink: color_from_hex("#24160c"),
            piece_promoted_ink: color_from_hex("#b52a20"),
            count_fg: color_from_hex("#f2dfbf"),
        },
        _ => BoardPalette {
            board_top: color_from_hex("#f4d9a7"),
            board_bottom: color_from_hex("#dcb270"),
            grain: color_from_hex("rgba(120, 72, 24, 0.09)"),
            frame_top: color_from_hex("#8a5a2b"),
            frame_bottom: color_from_hex("#5a3416"),
            frame_highlight: color_from_hex("rgba(255, 224, 170, 0.35)"),
            frame_border: color_from_hex("rgba(35, 18, 5, 0.55)"),
            line: color_from_hex("#5a3a17"),
            star: color_from_hex("#3f290f"),
            coordinate: color_from_hex("#6b4a22"),
            shadow: color_from_hex("rgba(20, 10, 2, 0.28)"),
            last_move_fill: color_from_hex("rgba(255, 190, 60, 0.28)"),
            last_move_stroke: color_from_hex("rgba(255, 176, 32, 0.75)"),
            selected_fill: color_from_hex("rgba(45, 130, 255, 0.22)"),
            selected_stroke: color_from_hex("#1f7ae0"),
            check_fill: color_from_hex("rgba(235, 55, 55, 0.28)"),
            check_stroke: color_from_hex("#d93a3a"),
            panel_top: color_from_hex("#e9c98f"),
            panel_bottom: color_from_hex("#d3ab69"),
            panel_border: color_from_hex("rgba(60, 35, 10, 0.55)"),
            label_bg: color_from_hex("#6b4320"),
            label_fg: color_from_hex("#fff4df"),
            piece_top: color_from_hex("#fff8e8"),
            piece_bottom: color_from_hex("#edd4a3"),
            piece_highlight_top: color_from_hex("#fffdf0"),
            piece_highlight_bottom: color_from_hex("#ffe7a6"),
            piece_border: color_from_hex("#8c6634"),
            piece_highlight_border: color_from_hex("#1f7ae0"),
            piece_shadow: color_from_hex("rgba(30, 16, 4, 0.30)"),
            piece_ink: color_from_hex("#2a190b"),
            piece_promoted_ink: color_from_hex("#b62a20"),
            count_fg: color_from_hex("#4f2d12"),
        },
    }
}

#[derive(Clone, Copy)]
struct TextStyle {
    bold: bool,
    rotated: bool,
    family: &'static str,
}

/// 中央揃えでテキストを描画する。
pub fn draw_text_centered(
    snapshot: &Snapshot,
    widget: &impl IsA<gtk::Widget>,
    center: graphene::Point,
    text: &str,
    font_px: f32,
    color: &gdk::RGBA,
    bold: bool,
) {
    draw_text_centered_ex(
        snapshot,
        widget,
        center,
        text,
        font_px,
        color,
        TextStyle {
            bold,
            rotated: false,
            family: "Sans",
        },
    );
}

fn draw_text_centered_ex(
    snapshot: &Snapshot,
    widget: &impl IsA<gtk::Widget>,
    center: graphene::Point,
    text: &str,
    font_px: f32,
    color: &gdk::RGBA,
    style: TextStyle,
) {
    if text.is_empty() {
        return;
    }
    let layout = widget.create_pango_layout(Some(text));
    let mut desc = pango::FontDescription::new();
    desc.set_family(style.family);
    if style.bold {
        desc.set_weight(pango::Weight::Bold);
    }
    desc.set_absolute_size(font_px.max(1.0) as f64 * pango::SCALE as f64);
    layout.set_font_description(Some(&desc));
    let (tw, th) = layout.pixel_size();
    snapshot.save();
    snapshot.translate(&graphene::Point::new(center.x(), center.y()));
    if style.rotated {
        snapshot.rotate(std::f32::consts::PI);
    }
    snapshot.translate(&graphene::Point::new(-tw as f32 / 2.0, -th as f32 / 2.0));
    snapshot.append_layout(&layout, color);
    snapshot.restore();
}

/// 升の矩形を返す。`file`/`rank` は 1..=9。
pub fn square_rect(
    file: u8,
    rank: u8,
    origin_x: f32,
    origin_y: f32,
    cell: f32,
    white_at_bottom: bool,
) -> graphene::Rect {
    let col = if white_at_bottom { file - 1 } else { 9 - file } as f32;
    let row = if white_at_bottom { 9 - rank } else { rank - 1 } as f32;
    graphene::Rect::new(origin_x + col * cell, origin_y + row * cell, cell, cell)
}

pub fn rounded_rect_path(rect: &graphene::Rect, radius: f32) -> gsk::Path {
    let rounded = gsk::RoundedRect::from_rect(*rect, radius);
    let builder = gsk::PathBuilder::new();
    builder.add_rounded_rect(&rounded);
    builder.to_path()
}

pub fn fill_rounded_gradient(
    snapshot: &Snapshot,
    rect: &graphene::Rect,
    radius: f32,
    top: &gdk::RGBA,
    bottom: &gdk::RGBA,
) {
    let clip = gsk::RoundedRect::from_rect(*rect, radius);
    snapshot.push_rounded_clip(&clip);
    snapshot.append_linear_gradient(
        rect,
        &graphene::Point::new(rect.x(), rect.y()),
        &graphene::Point::new(rect.x() + rect.width(), rect.y() + rect.height()),
        &[
            gsk::ColorStop::new(0.0, *top),
            gsk::ColorStop::new(1.0, *bottom),
        ],
    );
    snapshot.pop();
}

pub fn stroke_rounded(
    snapshot: &Snapshot,
    rect: &graphene::Rect,
    radius: f32,
    width: f32,
    color: &gdk::RGBA,
) {
    let path = rounded_rect_path(rect, radius);
    snapshot.append_stroke(&path, &gsk::Stroke::new(width), color);
}

fn fill_path_gradient(
    snapshot: &Snapshot,
    path: &gsk::Path,
    bounds: &graphene::Rect,
    top: &gdk::RGBA,
    bottom: &gdk::RGBA,
) {
    snapshot.push_fill(path, gsk::FillRule::Winding);
    snapshot.append_linear_gradient(
        bounds,
        &graphene::Point::new(bounds.x(), bounds.y()),
        &graphene::Point::new(bounds.x(), bounds.y() + bounds.height()),
        &[
            gsk::ColorStop::new(0.0, *top),
            gsk::ColorStop::new(1.0, *bottom),
        ],
    );
    snapshot.pop();
}

fn rounded_polygon_path(points: &[(f32, f32)], radius: f32) -> gsk::Path {
    let n = points.len();
    let builder = gsk::PathBuilder::new();
    if n < 3 {
        return builder.to_path();
    }
    let corner = |index: usize| {
        let prev = points[(index + n - 1) % n];
        let current = points[index];
        let next = points[(index + 1) % n];
        let toward = |target: (f32, f32)| {
            let dx = target.0 - current.0;
            let dy = target.1 - current.1;
            let len = (dx * dx + dy * dy).sqrt().max(0.001);
            let dist = radius.min(len * 0.45);
            (current.0 + dx / len * dist, current.1 + dy / len * dist)
        };
        (toward(prev), current, toward(next))
    };
    let (_, _, start) = corner(n - 1);
    builder.move_to(start.0, start.1);
    for index in 0..n {
        let (p_in, p, p_out) = corner(index);
        builder.line_to(p_in.0, p_in.1);
        builder.quad_to(p.0, p.1, p_out.0, p_out.1);
    }
    builder.close();
    builder.to_path()
}

fn piece_path(x: f32, y: f32, w: f32, h: f32, rotated: bool) -> gsk::Path {
    let unit = w.min(h);
    let pad = unit * 0.055;
    let shoulder = h * 0.21;
    let cx = x + w / 2.0;
    let mut points = vec![
        (cx, y + pad),
        (x + w - pad, y + pad + shoulder),
        (x + w - pad, y + h - pad),
        (x + pad, y + h - pad),
        (x + pad, y + pad + shoulder),
    ];
    if rotated {
        for (px, py) in &mut points {
            *px = x + w - (*px - x);
            *py = y + h - (*py - y);
        }
    }
    rounded_polygon_path(&points, unit * 0.055)
}

/// 駒（五角形）と文字を描画する。
#[allow(clippy::too_many_arguments)]
pub fn draw_piece(
    snapshot: &Snapshot,
    widget: &impl IsA<gtk::Widget>,
    rect: graphene::Rect,
    kind: PieceKind,
    piece_theme: &str,
    highlighted: bool,
    rotated: bool,
    palette: &BoardPalette,
) {
    let (x, y, w, h) = (rect.x(), rect.y(), rect.width(), rect.height());
    let shadow_path = piece_path(x + w * 0.025, y + h * 0.055, w, h, rotated);
    snapshot.append_fill(&shadow_path, gsk::FillRule::Winding, &palette.piece_shadow);
    let soft_shadow = piece_path(x + w * 0.035, y + h * 0.08, w, h, rotated);
    snapshot.append_fill(
        &soft_shadow,
        gsk::FillRule::Winding,
        &color_from_hex("rgba(20, 10, 2, 0.10)"),
    );

    let path = piece_path(x, y, w, h, rotated);
    let (fill_top, fill_bottom) = if highlighted {
        (
            &palette.piece_highlight_top,
            &palette.piece_highlight_bottom,
        )
    } else {
        (&palette.piece_top, &palette.piece_bottom)
    };
    fill_path_gradient(snapshot, &path, &rect, fill_top, fill_bottom);

    let inset = w.min(h) * 0.035;
    let inner_path = piece_path(
        x + inset,
        y + inset,
        w - inset * 2.0,
        h - inset * 2.0,
        rotated,
    );
    snapshot.append_stroke(
        &inner_path,
        &gsk::Stroke::new(0.8),
        &color_from_hex("rgba(255, 255, 255, 0.38)"),
    );

    let (border_color, border_width) = if highlighted {
        (&palette.piece_highlight_border, 2.4)
    } else {
        (&palette.piece_border, 1.3)
    };
    let border_stroke = gsk::Stroke::builder(border_width)
        .line_join(gsk::LineJoin::Round)
        .line_cap(gsk::LineCap::Round)
        .build();
    snapshot.append_stroke(&path, &border_stroke, border_color);

    let glyph = piece_glyph(kind, piece_theme);
    let char_count = glyph.chars().count();
    let font_px = if char_count > 1 { h * 0.27 } else { h * 0.52 };
    let text_color = if kind.is_promoted() {
        palette.piece_promoted_ink
    } else {
        palette.piece_ink
    };
    draw_text_centered_ex(
        snapshot,
        widget,
        graphene::Point::new(x + w / 2.0, y + h / 2.0),
        glyph,
        font_px,
        &text_color,
        TextStyle {
            bold: true,
            rotated,
            family: "Noto Serif CJK JP",
        },
    );
}
