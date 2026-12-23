use crate::theme;
use eframe::egui::{
    self, text::LayoutJob, Color32, CornerRadius, FontId, Frame, Margin, RichText, ScrollArea,
    TextFormat,
};
use vex_core::fs::FilePreviewData;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PreviewMode {
    Rendered,
    #[default]
    Raw,
    Diff,
}

pub fn is_markdown_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower.ends_with(".md") || lower.ends_with(".mdx") || lower.ends_with(".markdown")
}

pub fn render_file_preview(
    ui: &mut egui::Ui,
    path: &str,
    data: &FilePreviewData,
    mode: &mut PreviewMode,
) {
    let is_md = is_markdown_path(path);
    let has_diff = !data.diff.trim().is_empty();

    if !is_md && *mode == PreviewMode::Rendered {
        *mode = PreviewMode::Raw;
    }

    ui.horizontal(|ui| {
        if is_md
            && ui
                .selectable_label(*mode == PreviewMode::Rendered, "Preview")
                .clicked()
        {
            *mode = PreviewMode::Rendered;
        }
        if ui
            .selectable_label(*mode == PreviewMode::Raw, "Raw")
            .clicked()
        {
            *mode = PreviewMode::Raw;
        }
        ui.add_enabled_ui(has_diff, |ui| {
            let label = if has_diff { "Diff ●" } else { "Diff" };
            if ui
                .selectable_label(*mode == PreviewMode::Diff, label)
                .clicked()
            {
                *mode = PreviewMode::Diff;
            }
        });
    });

    ui.add_space(4.0);

    ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if data.is_binary && *mode != PreviewMode::Diff {
                ui.label(
                    RichText::new("Binary file preview is not supported.")
                        .color(theme::FG_MUTED)
                        .size(11.5),
                );
                return;
            }

            match *mode {
                PreviewMode::Rendered => render_markdown(ui, &data.content),
                PreviewMode::Raw => render_raw_code(ui, path, &data.content),
                PreviewMode::Diff => render_diff(ui, &data.diff),
            }
        });
}

fn render_markdown(ui: &mut egui::Ui, content: &str) {
    let mut in_code_block = false;
    let mut code_lang = String::new();
    let mut code_lines: Vec<&str> = Vec::new();

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("```") {
            if in_code_block {
                let block_frame = Frame::new()
                    .fill(theme::BG_SURFACE)
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::same(6));
                block_frame.show(ui, |ui| {
                    if !code_lang.is_empty() {
                        ui.label(
                            RichText::new(code_lang.to_uppercase())
                                .color(theme::FG_MUTED)
                                .monospace()
                                .size(9.5),
                        );
                    }
                    for cl in &code_lines {
                        let job = highlight_code_line(cl, &code_lang, 11.0);
                        ui.label(job);
                    }
                });
                ui.add_space(4.0);
                in_code_block = false;
                code_lang.clear();
                code_lines.clear();
            } else {
                in_code_block = true;
                code_lang = rest.trim().to_string();
            }
            continue;
        }

        if in_code_block {
            code_lines.push(line);
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            ui.add_space(4.0);
        } else if trimmed == "---" || trimmed == "***" {
            ui.separator();
        } else if let Some(h) = trimmed.strip_prefix("### ") {
            ui.label(
                RichText::new(h)
                    .color(theme::FG_PRIMARY)
                    .size(12.5)
                    .strong(),
            );
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            ui.add_space(2.0);
            ui.label(
                RichText::new(h)
                    .color(theme::FG_PRIMARY)
                    .size(13.5)
                    .strong(),
            );
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            ui.add_space(3.0);
            ui.label(
                RichText::new(h)
                    .color(theme::INDIGO)
                    .size(15.0)
                    .strong(),
            );
        } else if let Some(q) = trimmed.strip_prefix("> ") {
            ui.label(RichText::new(format!("│ {q}")).color(theme::FG_MUTED).size(11.5));
        } else if let Some(task) = trimmed
            .strip_prefix("- [x] ")
            .or_else(|| trimmed.strip_prefix("- [X] "))
        {
            ui.label(RichText::new(format!("☑ {task}")).color(theme::GREEN).size(11.5));
        } else if let Some(task) = trimmed.strip_prefix("- [ ] ") {
            ui.label(RichText::new(format!("☐ {task}")).color(theme::FG_PRIMARY).size(11.5));
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            ui.label(RichText::new(format!("• {item}")).color(theme::FG_PRIMARY).size(11.5));
        } else {
            ui.label(RichText::new(trimmed).color(theme::FG_PRIMARY).size(11.5));
        }
    }
}

fn render_raw_code(ui: &mut egui::Ui, path: &str, content: &str) {
    let ext = path.rsplit('.').next().unwrap_or("");
    for (idx, line) in content.lines().enumerate() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{:>4} ", idx + 1))
                    .color(theme::FG_MUTED)
                    .monospace()
                    .size(10.5),
            );
            ui.label(highlight_code_line(line, ext, 11.0));
        });
    }
}

fn render_diff(ui: &mut egui::Ui, diff: &str) {
    if diff.trim().is_empty() {
        ui.label(
            RichText::new("No uncommitted diff.")
                .color(theme::FG_MUTED)
                .size(11.5),
        );
        return;
    }

    for line in diff.lines() {
        let color = if line.starts_with('+') && !line.starts_with("+++") {
            theme::GREEN
        } else if line.starts_with('-') && !line.starts_with("---") {
            theme::RED
        } else if line.starts_with("@@") {
            theme::INDIGO
        } else if line.starts_with("diff ")
            || line.starts_with("index ")
            || line.starts_with("---")
            || line.starts_with("+++")
        {
            theme::FG_MUTED
        } else {
            theme::FG_PRIMARY
        };
        ui.label(RichText::new(line).color(color).monospace().size(11.0));
    }
}

fn is_keyword(word: &str, ext: &str) -> bool {
    let lower = ext.to_lowercase();
    match lower.as_str() {
        "rs" | "rust" => matches!(
            word,
            "fn" | "let"
                | "mut"
                | "const"
                | "pub"
                | "mod"
                | "use"
                | "struct"
                | "enum"
                | "impl"
                | "trait"
                | "for"
                | "in"
                | "while"
                | "loop"
                | "if"
                | "else"
                | "match"
                | "return"
                | "async"
                | "await"
                | "self"
                | "Self"
                | "true"
                | "false"
        ),
        "ts" | "tsx" | "js" | "jsx" => matches!(
            word,
            "import"
                | "export"
                | "from"
                | "const"
                | "let"
                | "var"
                | "function"
                | "return"
                | "if"
                | "else"
                | "for"
                | "while"
                | "interface"
                | "type"
                | "async"
                | "await"
                | "true"
                | "false"
                | "null"
        ),
        "py" | "python" => matches!(
            word,
            "def"
                | "class"
                | "return"
                | "if"
                | "elif"
                | "else"
                | "for"
                | "while"
                | "import"
                | "from"
                | "as"
                | "try"
                | "except"
                | "with"
                | "True"
                | "False"
                | "None"
        ),
        "go" => matches!(
            word,
            "package"
                | "import"
                | "func"
                | "return"
                | "var"
                | "const"
                | "type"
                | "struct"
                | "if"
                | "else"
                | "for"
                | "range"
                | "go"
                | "defer"
                | "true"
                | "false"
                | "nil"
        ),
        "sh" | "bash" | "zsh" => matches!(
            word,
            "if" | "then" | "else" | "fi" | "for" | "in" | "do" | "done" | "export" | "echo"
        ),
        _ => false,
    }
}

pub fn highlight_code_line(line: &str, ext: &str, font_size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let font = FontId::monospace(font_size);
    let append = |job: &mut LayoutJob, text: &str, color: Color32| {
        if !text.is_empty() {
            job.append(
                text,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color,
                    ..Default::default()
                },
            );
        }
    };

    let bytes = line.as_bytes();
    let mut i = 0;
    let is_hash_comment = matches!(
        ext.to_lowercase().as_str(),
        "py" | "python" | "toml" | "sh" | "bash" | "zsh" | "yaml" | "yml"
    );

    while i < line.len() {
        let rest = &line[i..];
        if rest.starts_with("//") || (is_hash_comment && bytes[i] == b'#') {
            append(&mut job, rest, theme::FG_MUTED);
            break;
        }

        let ch = rest.chars().next().unwrap_or(' ');
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let mut end = ch.len_utf8();
            let mut escaped = false;
            for c in rest[end..].chars() {
                end += c.len_utf8();
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == quote {
                    break;
                }
            }
            append(&mut job, &rest[..end], theme::GREEN);
            i += end;
        } else if ch.is_ascii_digit() {
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '_')
                .unwrap_or(rest.len());
            append(&mut job, &rest[..end], theme::AMBER);
            i += end;
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let word = &rest[..end];
            let color = if is_keyword(word, ext) {
                theme::INDIGO
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                theme::BLUE
            } else {
                theme::FG_PRIMARY
            };
            append(&mut job, word, color);
            i += end;
        } else {
            let len = ch.len_utf8();
            append(&mut job, &rest[..len], theme::FG_PRIMARY);
            i += len;
        }
    }

    if job.text.is_empty() {
        append(&mut job, " ", theme::FG_PRIMARY);
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_markdown_path_detects_md_extensions() {
        assert!(is_markdown_path("README.md"));
        assert!(is_markdown_path("docs/GUIDE.MDX"));
        assert!(!is_markdown_path("src/main.rs"));
    }

    #[test]
    fn highlight_code_line_preserves_exact_text() {
        let src = "pub fn main() { let x = \"ok\"; // test";
        let job = highlight_code_line(src, "rs", 11.0);
        assert_eq!(job.text, src);
    }
}
