use eframe::egui::{self, Color32, Stroke, Visuals};

pub const BG_SIDEBAR: Color32 = Color32::from_rgb(0x18, 0x18, 0x25);
pub const BG_TERMINAL: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x2e);
pub const BG_SURFACE: Color32 = Color32::from_rgb(0x26, 0x26, 0x37);
pub const BORDER: Color32 = Color32::from_rgb(0x31, 0x32, 0x44);
pub const FG_PRIMARY: Color32 = Color32::from_rgb(0xcd, 0xd6, 0xf4);
#[allow(dead_code)]
pub const FG_MUTED: Color32 = Color32::from_rgb(0x7f, 0x84, 0x9c);
pub const INDIGO: Color32 = Color32::from_rgb(0x81, 0x8c, 0xf8);
#[allow(dead_code)]
pub const GREEN: Color32 = Color32::from_rgb(0xa6, 0xe3, 0xa1);
#[allow(dead_code)]
pub const AMBER: Color32 = Color32::from_rgb(0xf9, 0xe2, 0xaf);
#[allow(dead_code)]
pub const RED: Color32 = Color32::from_rgb(0xf3, 0x8b, 0xa8);
pub const SELECTION_BG: Color32 = Color32::from_rgba_premultiplied(0x81, 0x8c, 0xf8, 0x44);

const ANSI_16: [Color32; 16] = [
    Color32::from_rgb(0x45, 0x47, 0x5a), // 0: black
    Color32::from_rgb(0xf3, 0x8b, 0xa8), // 1: red
    Color32::from_rgb(0xa6, 0xe3, 0xa1), // 2: green
    Color32::from_rgb(0xf9, 0xe2, 0xaf), // 3: yellow
    Color32::from_rgb(0x89, 0xb4, 0xfa), // 4: blue
    Color32::from_rgb(0xcb, 0xa6, 0xf7), // 5: magenta
    Color32::from_rgb(0x94, 0xe2, 0xd5), // 6: cyan
    Color32::from_rgb(0xba, 0xc2, 0xde), // 7: white
    Color32::from_rgb(0x58, 0x5b, 0x70), // 8: bright black
    Color32::from_rgb(0xf3, 0x8b, 0xa8), // 9: bright red
    Color32::from_rgb(0xa6, 0xe3, 0xa1), // 10: bright green
    Color32::from_rgb(0xf9, 0xe2, 0xaf), // 11: bright yellow
    Color32::from_rgb(0x89, 0xb4, 0xfa), // 12: bright blue
    Color32::from_rgb(0xcb, 0xa6, 0xf7), // 13: bright magenta
    Color32::from_rgb(0x94, 0xe2, 0xd5), // 14: bright cyan
    Color32::from_rgb(0xcd, 0xd6, 0xf4), // 15: bright white
];

/// Applies the Catppuccin Mocha / iTerm2-inspired dark theme to the `egui::Context`.
pub fn apply_vex_theme(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.window_fill = BG_SIDEBAR;
    visuals.panel_fill = BG_SIDEBAR;
    visuals.faint_bg_color = BG_SURFACE;
    visuals.extreme_bg_color = BG_TERMINAL;
    visuals.widgets.noninteractive.bg_fill = BG_SIDEBAR;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, FG_PRIMARY);
    visuals.widgets.inactive.bg_fill = BG_SURFACE;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, FG_PRIMARY);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x31, 0x32, 0x44);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, INDIGO);
    visuals.widgets.active.bg_fill = Color32::from_rgb(0x3b, 0x3d, 0x54);
    visuals.selection.bg_fill = SELECTION_BG;
    visuals.selection.stroke = Stroke::new(1.0_f32, INDIGO);
    ctx.set_visuals(visuals);
}

/// Converts a `vt100::Color` (Default, 16-color, 256-color cube/grayscale, or RGB) into `Color32`.
pub fn vt100_color_to_egui(color: vt100::Color, is_fg: bool) -> Color32 {
    match color {
        vt100::Color::Default => {
            if is_fg {
                FG_PRIMARY
            } else {
                BG_TERMINAL
            }
        }
        vt100::Color::Idx(idx) => ansi_idx_to_color32(idx),
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

fn ansi_idx_to_color32(idx: u8) -> Color32 {
    if idx < 16 {
        return ANSI_16[idx as usize];
    }
    if idx >= 232 {
        let gray = 8 + (idx - 232) * 10;
        return Color32::from_rgb(gray, gray, gray);
    }
    let c = idx - 16;
    let r_idx = c / 36;
    let g_idx = (c % 36) / 6;
    let b_idx = c % 6;
    let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
    Color32::from_rgb(level(r_idx), level(g_idx), level(b_idx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_default_indexed_and_rgb_colors() {
        assert_eq!(vt100_color_to_egui(vt100::Color::Default, true), FG_PRIMARY);
        assert_eq!(
            vt100_color_to_egui(vt100::Color::Default, false),
            BG_TERMINAL
        );
        assert_eq!(vt100_color_to_egui(vt100::Color::Idx(2), true), GREEN);
        assert_eq!(
            vt100_color_to_egui(vt100::Color::Idx(196), true),
            Color32::from_rgb(255, 0, 0)
        );
        assert_eq!(
            vt100_color_to_egui(vt100::Color::Idx(232), true),
            Color32::from_rgb(8, 8, 8)
        );
        assert_eq!(
            vt100_color_to_egui(vt100::Color::Rgb(12, 34, 56), true),
            Color32::from_rgb(12, 34, 56)
        );
    }
}
