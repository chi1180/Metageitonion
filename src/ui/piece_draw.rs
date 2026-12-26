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
            color_from_hex("#8b6b4a"),
            color_from_hex("#3d2a18"),
            color_from_hex("#20140a"),
        ),
        _ => (
            color_from_hex("#dcb35c"),
            color_from_hex("#6b4a1f"),
            color_from_hex("#3a2610"),
        ),
    }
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
    let pad = w * 0.07;
    let shoulder = h * 0.24;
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
    let path = builder.to_path();
    let fill = if highlighted {
        color_from_hex("#fff1b8")
    } else {
        color_from_hex("#f2d7a0")
    };
    snapshot.append_fill(&path, gsk::FillRule::Winding, &fill);
    let border_color = if highlighted {
        color_from_hex("#1c71d8")
    } else {
        color_from_hex("#5a3d1c")
    };
    let border_width = if highlighted { 2.6 } else { 1.4 };
    snapshot.append_stroke(&path, &gsk::Stroke::new(border_width), &border_color);

    let glyph = piece_glyph(kind, piece_theme);
    let char_count = glyph.chars().count();
    let font_px = if char_count > 1 { h * 0.26 } else { h * 0.46 };
    let layout = widget.create_pango_layout(Some(glyph));
    let mut desc = pango::FontDescription::new();
    desc.set_family("Sans");
    desc.set_weight(pango::Weight::Bold);
    desc.set_absolute_size(font_px as f64 * pango::SCALE as f64);
    layout.set_font_description(Some(&desc));
    let (tw, th) = layout.pixel_size();
    let text_color = if kind.is_promoted() {
        color_from_hex("#b3261e")
    } else {
        color_from_hex("#2b1a0c")
    };
    snapshot.save();
    snapshot.translate(&graphene::Point::new(
        x + (w - tw as f32) / 2.0,
        y + (h - th as f32) / 2.0,
    ));
    snapshot.append_layout(&layout, &text_color);
    snapshot.restore();
}
