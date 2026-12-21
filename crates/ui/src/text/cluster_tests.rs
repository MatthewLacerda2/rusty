//! Clusters through layout: a mark and a ligature under letter spacing,
//! style tags, overflow cuts, synthesized styles and the no-break spaces.

use glam::Vec2;

use super::layout_text;
use rusty_components::{TextComponent, TextOverflow};
use rusty_font as font;

const WIDE: Vec2 = Vec2::new(500.0, 100.0);

fn text(s: &str) -> TextComponent {
    TextComponent {
        text: s.into(),
        font_size: 24.0,
        ..Default::default()
    }
}

/// Each glyph's x, in order.
fn xs(t: &TextComponent) -> Vec<f32> {
    layout_text(t, WIDE)
        .glyphs
        .iter()
        .map(|g| g.origin.x)
        .collect()
}

#[test]
fn letter_spacing_and_faux_bold_widen_a_cluster_once_and_keep_its_mark_on_it() {
    // ä + U+0301: the font attaches the acute by a GPOS anchor (a real offset).
    let plain = xs(&text("\u{e4}\u{301}x"));
    let spaced = xs(&TextComponent {
        letter_spacing: 0.25,
        ..text("\u{e4}\u{301}x")
    });
    let bold = xs(&text("<b>\u{e4}\u{301}</b>x"));
    for run in [&spaced, &bold] {
        assert_eq!(run.len(), 3);
        assert!(
            (run[1] - run[0] - (plain[1] - plain[0])).abs() < 1e-4,
            "{run:?}"
        );
    }
    assert!(
        (spaced[2] - plain[2] - 0.25 * 24.0).abs() < 1e-3,
        "one gap, not two"
    );
}

#[test]
fn a_style_tag_inside_a_ligature_keeps_the_letters_apart_and_kerning_across_it() {
    let red = layout_text(&text("f<color=#ff0000>i</color>"), WIDE);
    assert_eq!(red.glyphs.len(), 2, "the tag still shows");
    assert_eq!(red.glyphs[1].color, glam::Vec4::new(1.0, 0.0, 0.0, 1.0));
    assert_ne!(red.glyphs[0].color, red.glyphs[1].color);
    let office = layout_text(&text("of<b>fi</b>ce"), WIDE);
    let bolds: Vec<bool> = office.glyphs.iter().map(|g| g.faux_bold).collect();
    assert_eq!(bolds, [false, false, true, true, false, false]);
    let kerned = layout_text(&text("AV"), WIDE).size.x;
    let tagged = layout_text(&text("A<color=#ff0000>V</color>"), WIDE).size.x;
    assert!((kerned - tagged).abs() < 1e-4, "{kerned} vs {tagged}");
}

#[test]
fn an_ellipsis_never_drops_a_mark_alone() {
    let f = font::default_font();
    let e = f.glyph('e').expect("e");
    let line = "cafe\u{301} cafe\u{301} cafe\u{301}";
    for w in (10..200).step_by(3) {
        let t = TextComponent {
            wrap: false,
            overflow: TextOverflow::Ellipsis,
            ..text(line)
        };
        let g = layout_text(&t, Vec2::new(w as f32, 100.0)).glyphs;
        for (i, p) in g.iter().enumerate().filter(|(_, p)| p.glyph == e) {
            let next = g.get(i + 1).map(|n| n.origin.y);
            assert!(
                next.is_some_and(|y| y > p.origin.y),
                "w {w}: e lost its accent"
            );
        }
    }
}

#[test]
fn a_cut_line_drops_the_kerning_against_the_cut_glyph() {
    let lone_a = layout_text(&text("A"), WIDE).size.x;
    let t = TextComponent {
        wrap: false,
        overflow: TextOverflow::Ellipsis,
        ..text("AVATAR")
    };
    let cut = (1..400)
        .map(|w| layout_text(&t, Vec2::new(w as f32 * 0.25, 100.0)).glyphs)
        .find(|g| g.len() == 2)
        .expect("a width that keeps A…");
    assert!(
        (cut[1].origin.x - cut[0].origin.x - lone_a).abs() < 1e-3,
        "{cut:?}"
    );
}

#[test]
fn an_accent_on_a_space_is_drawn_and_a_mark_carries_its_lines_baseline() {
    assert_eq!(layout_text(&text(" \u{301}"), WIDE).glyphs.len(), 1);
    assert_eq!(layout_text(&text("a \u{308}"), WIDE).glyphs.len(), 2);
    // Faux italic shears about `baseline` (the renderer's test covers the shear).
    let g = layout_text(&text("<i>\u{e4}\u{301}</i>\nq\u{301}"), WIDE).glyphs;
    assert!(
        g[1].faux_italic && g[1].origin.y > g[0].origin.y,
        "a raised mark"
    );
    assert_eq!(g[0].baseline, g[1].baseline);
    assert!(g[2].baseline < g[0].baseline && g[2].baseline == g[3].baseline);
}

#[test]
fn a_no_break_space_glues_its_words_and_still_draws_nothing() {
    let wide = layout_text(&text("alpha beta gamma"), WIDE).size.x;
    let rect = Vec2::new(wide * 0.8, 500.0);
    let rows = |s: &str| {
        let l = layout_text(&text(s), rect);
        let first = l
            .glyphs
            .iter()
            .filter(|g| g.baseline == l.glyphs[0].baseline);
        (l.lines, first.count(), l.glyphs.len())
    };
    assert_eq!(
        rows("alpha beta gamma"),
        (2, 9, 14),
        "'alpha beta' / 'gamma'"
    );
    for nbsp in ['\u{a0}', '\u{2007}', '\u{202f}'] {
        let s = format!("alpha beta{nbsp}gamma");
        assert_eq!(rows(&s), (2, 5, 14), "{nbsp:?}: 'alpha' / 'beta gamma'");
    }
}
