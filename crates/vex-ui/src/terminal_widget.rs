use crate::theme::{vt100_color_to_egui, BG_TERMINAL, FG_PRIMARY, INDIGO, SELECTION_BG};
use eframe::egui::{self, Event, FontId, Key, Modifiers, Pos2, Rect, Sense, Vec2};
use vex_core::pty::PtyManager;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalSelection {
    pub start: (u16, u16),
    pub end: (u16, u16),
}

impl TerminalSelection {
    pub fn normalized(&self) -> ((u16, u16), (u16, u16)) {
        let (sc, sr) = self.start;
        let (ec, er) = self.end;
        if (sr, sc) <= (er, ec) {
            ((sc, sr), (ec, er))
        } else {
            ((ec, er), (sc, sr))
        }
    }

    pub fn contains(&self, col: u16, row: u16) -> bool {
        let ((sc, sr), (ec, er)) = self.normalized();
        if row < sr || row > er {
            return false;
        }
        if sr == er {
            return col >= sc && col <= ec;
        }
        if row == sr {
            return col >= sc;
        }
        if row == er {
            return col <= ec;
        }
        true
    }
}

#[derive(Default)]
pub struct TerminalViewState {
    pub last_rows: u16,
    pub last_cols: u16,
    pub scrollback_offset: usize,
    pub selection: Option<TerminalSelection>,
    pub selecting: bool,
}

/// Renders a GPU-accelerated VT100 terminal pane and forwards keyboard/mouse input to `PtyManager`.
pub fn render_terminal(
    ui: &mut egui::Ui,
    pty: &PtyManager,
    session_id: &str,
    font_size: f32,
    view_state: &mut TerminalViewState,
    accept_keyboard: bool,
) {
    let available = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(available, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, BG_TERMINAL);

    let font_id = FontId::monospace(font_size);
    let cell_w = ui
        .fonts(|f| f.glyph_width(&font_id, 'W'))
        .max(font_size * 0.55);
    let cell_h = (font_size * 1.35).ceil().max(12.0);

    let pad = 6.0;
    let inner_w = (rect.width() - pad * 2.0).max(cell_w);
    let inner_h = (rect.height() - pad * 2.0).max(cell_h);
    let cols = (inner_w / cell_w).floor().clamp(4.0, 500.0) as u16;
    let rows = (inner_h / cell_h).floor().clamp(2.0, 200.0) as u16;

    if rows != view_state.last_rows || cols != view_state.last_cols {
        view_state.last_rows = rows;
        view_state.last_cols = cols;
        let _ = pty.resize(session_id, rows, cols);
    }

    let origin = Pos2::new(rect.left() + pad, rect.top() + pad);

    // Mouse wheel scrollback
    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y.abs() > 0.5 {
            let lines_delta = (scroll_y / cell_h).round() as isize;
            if lines_delta != 0 {
                if lines_delta > 0 {
                    view_state.scrollback_offset =
                        (view_state.scrollback_offset + lines_delta as usize).min(5000);
                } else {
                    view_state.scrollback_offset = view_state
                        .scrollback_offset
                        .saturating_sub((-lines_delta) as usize);
                }
                pty.set_scrollback(session_id, view_state.scrollback_offset);
            }
        }
    }

    // Mouse selection
    let pos_to_cell = |pos: Pos2| -> (u16, u16) {
        let c = ((pos.x - origin.x) / cell_w)
            .floor()
            .clamp(0.0, f32::from(cols.saturating_sub(1))) as u16;
        let r = ((pos.y - origin.y) / cell_h)
            .floor()
            .clamp(0.0, f32::from(rows.saturating_sub(1))) as u16;
        (c, r)
    };

    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            let cell = pos_to_cell(pos);
            view_state.selection = Some(TerminalSelection {
                start: cell,
                end: cell,
            });
            view_state.selecting = true;
        }
    } else if response.dragged() && view_state.selecting {
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some(sel) = &mut view_state.selection {
                sel.end = pos_to_cell(pos);
            }
        }
    } else if response.drag_stopped() {
        view_state.selecting = false;
    } else if response.clicked() {
        view_state.selection = None;
        view_state.selecting = false;
    }

    // Copy selection on Cmd+C (macOS) or Ctrl+Shift+C
    let copy_triggered = ui.input(|i| {
        i.events.iter().any(|ev| {
            matches!(
                ev,
                Event::Key {
                    key: Key::C,
                    pressed: true,
                    modifiers,
                    ..
                } if (modifiers.mac_cmd && !modifiers.ctrl)
                    || (modifiers.ctrl && modifiers.shift)
            )
        })
    });

    if copy_triggered {
        if let Some(sel) = view_state.selection {
            let copied = pty
                .with_screen(session_id, |screen| extract_selected_text(screen, sel, rows, cols))
                .unwrap_or_default();
            if !copied.is_empty() {
                ui.ctx().copy_text(copied);
                view_state.selection = None;
            }
        }
    }

    // Render VT100 cells
    let (app_cursor, bracketed_paste) = pty
        .with_screen(session_id, |screen| {
            for r in 0..rows {
                let row_y = origin.y + f32::from(r) * cell_h;
                let mut run_text = String::new();
                let mut run_start_col: u16 = 0;
                let mut run_fg = FG_PRIMARY;

                for c in 0..cols {
                    let cell = screen.cell(r, c);
                    let (ch, mut fg, mut bg, inverse) = match cell {
                        Some(cell) => {
                            let contents = cell.contents();
                            let ch = contents.chars().next().unwrap_or(' ');
                            (
                                ch,
                                vt100_color_to_egui(cell.fgcolor(), true),
                                vt100_color_to_egui(cell.bgcolor(), false),
                                cell.inverse(),
                            )
                        }
                        None => (' ', FG_PRIMARY, BG_TERMINAL, false),
                    };

                    if inverse {
                        std::mem::swap(&mut fg, &mut bg);
                    }

                    let is_selected = view_state
                        .selection
                        .is_some_and(|sel| sel.contains(c, r));
                    let final_bg = if is_selected { SELECTION_BG } else { bg };

                    if final_bg != BG_TERMINAL {
                        let cell_rect = Rect::from_min_size(
                            Pos2::new(origin.x + f32::from(c) * cell_w, row_y),
                            Vec2::new(cell_w, cell_h),
                        );
                        painter.rect_filled(cell_rect, 0.0, final_bg);
                    }

                    if !run_text.is_empty() && fg != run_fg {
                        painter.text(
                            Pos2::new(origin.x + f32::from(run_start_col) * cell_w, row_y),
                            egui::Align2::LEFT_TOP,
                            &run_text,
                            font_id.clone(),
                            run_fg,
                        );
                        run_text.clear();
                    }

                    if run_text.is_empty() {
                        run_start_col = c;
                        run_fg = fg;
                    }
                    run_text.push(ch);
                }

                if !run_text.trim_end().is_empty() {
                    painter.text(
                        Pos2::new(origin.x + f32::from(run_start_col) * cell_w, row_y),
                        egui::Align2::LEFT_TOP,
                        run_text.trim_end(),
                        font_id.clone(),
                        run_fg,
                    );
                }
            }

            if !screen.hide_cursor() && view_state.scrollback_offset == 0 {
                let (cr, cc) = screen.cursor_position();
                if cr < rows && cc < cols {
                    let cursor_rect = Rect::from_min_size(
                        Pos2::new(
                            origin.x + f32::from(cc) * cell_w,
                            origin.y + f32::from(cr) * cell_h,
                        ),
                        Vec2::new(2.0_f32.max(cell_w * 0.18), cell_h),
                    );
                    painter.rect_filled(cursor_rect, 0.0, INDIGO);
                }
            }

            (screen.application_cursor(), screen.bracketed_paste())
        })
        .unwrap_or((false, false));

    // Forward keyboard & paste events to PTY
    if accept_keyboard {
        let events = ui.input(|i| i.events.clone());
        let mut wrote_any = false;

        for ev in events {
            match ev {
                Event::Paste(text) => {
                    if !text.is_empty() {
                        if bracketed_paste {
                            let mut payload = Vec::with_capacity(text.len() + 12);
                            payload.extend_from_slice(b"\x1b[200~");
                            payload.extend_from_slice(text.as_bytes());
                            payload.extend_from_slice(b"\x1b[201~");
                            let _ = pty.write(session_id, &payload);
                        } else {
                            let _ = pty.write(session_id, text.as_bytes());
                        }
                        wrote_any = true;
                    }
                }
                Event::Text(text) => {
                    if !text.is_empty() {
                        let _ = pty.write(session_id, text.as_bytes());
                        wrote_any = true;
                    }
                }
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if let Some(bytes) = key_to_pty_bytes(key, modifiers, app_cursor) {
                        let _ = pty.write(session_id, &bytes);
                        wrote_any = true;
                    }
                }
                _ => {}
            }
        }

        if wrote_any && view_state.scrollback_offset > 0 {
            view_state.scrollback_offset = 0;
            pty.set_scrollback(session_id, 0);
        }
    }
}

fn extract_selected_text(
    screen: &vt100::Screen,
    sel: TerminalSelection,
    rows: u16,
    cols: u16,
) -> String {
    let ((sc, sr), (ec, er)) = sel.normalized();
    let mut lines = Vec::new();

    for r in sr..=er.min(rows.saturating_sub(1)) {
        let c_start = if r == sr { sc } else { 0 };
        let c_end = if r == er {
            ec.min(cols.saturating_sub(1))
        } else {
            cols.saturating_sub(1)
        };
        let mut line = String::new();
        for c in c_start..=c_end {
            if let Some(cell) = screen.cell(r, c) {
                let s = cell.contents();
                if s.is_empty() {
                    line.push(' ');
                } else {
                    line.push_str(&s);
                }
            }
        }
        lines.push(line.trim_end().to_string());
    }

    lines.join("\n")
}

/// Maps `egui::Key` + `Modifiers` into raw VT100/ANSI byte sequences for the PTY.
pub fn key_to_pty_bytes(key: Key, modifiers: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    // Do not forward macOS Cmd shortcuts into the PTY.
    if modifiers.mac_cmd {
        return None;
    }

    if modifiers.ctrl && !modifiers.alt {
        if let Some(ctrl_byte) = ctrl_letter_byte(key) {
            return Some(vec![ctrl_byte]);
        }
    }

    let bytes: &[u8] = match key {
        Key::Enter => b"\r",
        Key::Backspace => b"\x7f",
        Key::Tab => {
            if modifiers.shift {
                b"\x1b[Z"
            } else {
                b"\t"
            }
        }
        Key::Escape => b"\x1b",
        Key::ArrowUp => {
            if app_cursor {
                b"\x1bOA"
            } else {
                b"\x1b[A"
            }
        }
        Key::ArrowDown => {
            if app_cursor {
                b"\x1bOB"
            } else {
                b"\x1b[B"
            }
        }
        Key::ArrowRight => {
            if app_cursor {
                b"\x1bOC"
            } else {
                b"\x1b[C"
            }
        }
        Key::ArrowLeft => {
            if app_cursor {
                b"\x1bOD"
            } else {
                b"\x1b[D"
            }
        }
        Key::Home => b"\x1b[H",
        Key::End => b"\x1b[F",
        Key::PageUp => b"\x1b[5~",
        Key::PageDown => b"\x1b[6~",
        Key::Delete => b"\x1b[3~",
        _ => return None,
    };

    Some(bytes.to_vec())
}

fn ctrl_letter_byte(key: Key) -> Option<u8> {
    let offset = match key {
        Key::A => 1,
        Key::B => 2,
        Key::C => 3,
        Key::D => 4,
        Key::E => 5,
        Key::F => 6,
        Key::G => 7,
        Key::H => 8,
        Key::I => 9,
        Key::J => 10,
        Key::K => 11,
        Key::L => 12,
        Key::M => 13,
        Key::N => 14,
        Key::O => 15,
        Key::P => 16,
        Key::Q => 17,
        Key::R => 18,
        Key::S => 19,
        Key::T => 20,
        Key::U => 21,
        Key::V => 22,
        Key::W => 23,
        Key::X => 24,
        Key::Y => 25,
        Key::Z => 26,
        _ => return None,
    };
    Some(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_to_pty_bytes_maps_common_keys_and_ctrl_c() {
        assert_eq!(
            key_to_pty_bytes(Key::Enter, Modifiers::NONE, false),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(Key::Tab, Modifiers::NONE, false),
            Some(b"\t".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(Key::Tab, Modifiers::SHIFT, false),
            Some(b"\x1b[Z".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(Key::ArrowUp, Modifiers::NONE, false),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(Key::ArrowUp, Modifiers::NONE, true),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(
            key_to_pty_bytes(Key::C, Modifiers::CTRL, false),
            Some(vec![0x03])
        );
        assert_eq!(key_to_pty_bytes(Key::C, Modifiers::MAC_CMD, false), None);
    }

    #[test]
    fn terminal_selection_contains_works_forward_and_backward() {
        let sel = TerminalSelection {
            start: (10, 3),
            end: (4, 1),
        };
        assert!(sel.contains(5, 1));
        assert!(sel.contains(0, 2));
        assert!(sel.contains(10, 3));
        assert!(!sel.contains(3, 1));
        assert!(!sel.contains(11, 3));
    }
}
