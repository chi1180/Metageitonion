use crate::game::{Color, PieceKind};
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

pub fn board_colors(theme: &str) -> (gdk::RGBA, gdk::RGBA, gdk::RGBA) {
    match theme {
        "light" => (
            color_from_hex("#f3e7c8"),
            color_from_hex("#8a6a3a"),
            color_from_hex("#4a3416"),
        ),
        "dark" => (
            color_from_hex("#9a744b"),
            color_from_hex("#3d2a18"),
            color_from_hex("#24170b"),
        ),
        _ => (
            color_from_hex("#e0b062"),
            color_from_hex("#5f3f18"),
            color_from_hex("#3a2610"),
        ),
    }
}

/// 盤の外枠（木枠）の色。
pub fn board_frame_color(theme: &str) -> gdk::RGBA {
    match theme {
        "light" => color_from_hex("#b99a63"),
        "dark" => color_from_hex("#5d432a"),
        _ => color_from_hex("#9c6d33"),
    }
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
    if text.is_empty() {
        return;
    }
    let layout = widget.create_pango_layout(Some(text));
    let mut desc = pango::FontDescription::new();
    desc.set_family("Sans");
    if bold {
        desc.set_weight(pango::Weight::Bold);
    }
    desc.set_absolute_size(font_px.max(1.0) as f64 * pango::SCALE as f64);
    layout.set_font_description(Some(&desc));
    let (tw, th) = layout.pixel_size();
    snapshot.save();
    snapshot.translate(&graphene::Point::new(
        center.x() - tw as f32 / 2.0,
        center.y() - th as f32 / 2.0,
    ));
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
    flipped: bool,
) -> graphene::Rect {
    let col = if flipped { file - 1 } else { 9 - file } as f32;
    let row = if flipped { 9 - rank } else { rank - 1 } as f32;
    graphene::Rect::new(origin_x + col * cell, origin_y + row * cell, cell, cell)
}

fn piece_path(x: f32, y: f32, w: f32, h: f32, color: Color) -> gsk::Path {
    let pad = w * 0.045;
    let shoulder = h * 0.22;
    let cx = x + w / 2.0;
    let builder = gsk::PathBuilder::new();
    if color == Color::Black {
        builder.move_to(cx, y + pad);
        builder.line_to(x + w - pad, y + pad + shoulder);
        builder.line_to(x + w - pad, y + h - pad);
        builder.line_to(x + pad, y + h - pad);
        builder.line_to(x + pad, y + pad + shoulder);
    } else {
        builder.move_to(cx, y + h - pad);
        builder.line_to(x + pad, y + h - pad - shoulder);
        builder.line_to(x + pad, y + pad);
        builder.line_to(x + w - pad, y + pad);
        builder.line_to(x + w - pad, y + h - pad - shoulder);
    }
    builder.close();
    builder.to_path()
}

/// 駒（五角形）と文字を描画する。
pub fn draw_piece(
    snapshot: &Snapshot,
    widget: &impl IsA<gtk::Widget>,
    rect: graphene::Rect,
    kind: PieceKind,
    color: Color,
    piece_theme: &str,
    highlighted: bool,
) {
    let (x, y, w, h) = (rect.x(), rect.y(), rect.width(), rect.height());
    let shadow_path = piece_path(x + w * 0.03, y + h * 0.045, w, h, color);
    snapshot.append_fill(
        &shadow_path,
        gsk::FillRule::Winding,
        &color_from_hex("rgba(35, 20, 5, 0.28)"),
    );

    let path = piece_path(x, y, w, h, color);
    let fill = if highlighted {
        color_from_hex("#fff2c4")
    } else {
        color_from_hex("#f7e3b8")
    };
    snapshot.append_fill(&path, gsk::FillRule::Winding, &fill);
    let border_color = if highlighted {
        color_from_hex("#1c71d8")
    } else {
        color_from_hex("#6b4a20")
    };
    let border_width = if highlighted { 3.0 } else { 1.7 };
    snapshot.append_stroke(&path, &gsk::Stroke::new(border_width), &border_color);

    let glyph = piece_glyph(kind, piece_theme);
    let char_count = glyph.chars().count();
    let font_px = if char_count > 1 { h * 0.28 } else { h * 0.5 };
    let text_color = if kind.is_promoted() {
        color_from_hex("#a5241b")
    } else {
        color_from_hex("#24160b")
    };
    draw_text_centered(
        snapshot,
        widget,
        graphene::Point::new(x + w / 2.0, y + h / 2.0),
        glyph,
        font_px,
        &text_color,
        true,
    );
}
