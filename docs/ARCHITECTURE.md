# Vex v2.0 ("Native") — Arquitetura do Sistema

O **Vex** é construído como um **Cargo Workspace 100% Rust**, desacoplando toda a lógica headless (`crates/vex-core`) da interface gráfica GPU (`crates/vex-ui` sobre `eframe`/`egui`).

---

## 1. Diagrama de Arquitetura

```mermaid
flowchart LR
  subgraph UI["crates/vex-ui (eframe / egui GPU)"]
    App["VexApp (app.rs)"]
    Left["left_panel.rs (Tabs + AI Quota)"]
    Term["terminal_widget.rs (egui::Painter)"]
    Right["right_panel.rs (Files/Git/Tasks/Cal)"]
    Overlays["overlays.rs (⌘K / ⌘N / ⌘/)"]
    App --> Left
    App --> Term
    App --> Right
    App --> Overlays
  end

  subgraph Core["crates/vex-core (Headless, Zero GUI)"]
    Pty["pty.rs (PtyManager + vt100::Parser)"]
    Git["git.rs (branch, status, diff, worktree)"]
    Fs["fs.rs (repo tree + file/diff reader)"]
    Quota["quota.rs (~/.claude & ~/.gemini 5h)"]
    State["state.rs (~/.vex/state.json)"]
    Cal["calendar.rs (~/.vex/agenda.json)"]
    Notify["notify.rs (OS notifications)"]
  end

  Term -- "keystrokes / resize" --> Pty
  Pty -- "vt100::Screen framebuffer" --> Term
  App --> Git
  App --> Fs
  App --> Quota
  App --> State
  App --> Cal
  App --> Notify
```

---

## 2. Fluxo de Terminal & Inteligência de Stream

1. **PTY + `vt100::Parser`**: O `PtyManager` abre um par master/slave via `portable-pty` (`TERM=xterm-256color`, `COLORTERM=truecolor`) e mantém um `vt100::Parser` com **5000 linhas de scrollback** por sessão.
2. **Thread Leitora Dedicada**: Cada chunk lido alimenta diretamente `vt100::Parser::process(&bytes)` (atualizando o framebuffer e marcando `dirty = true`) e passa pelo parser ANSI-stripped (`strip_ansi`) para classificar:
   - `Running` ↔ `WaitingInput` (prompts como `[y/N]`, `Allow?`, `Press Enter`) ↔ `Idle` (após 4s sem saída).
   - `QuotaHitInfo` quando o CLI imprime avisos de rate-limit/reset.
3. **Renderização GPU**: O `TerminalWidget` lê as células do `vt100::Screen` via `with_screen`, agrupa runs contíguos de mesma cor por linha e pinta via `egui::Painter`, garantindo 60+ FPS sem DOM/WebView.
4. **Encerramento Limpo**: No `eframe::App::on_exit`, `PtyManager::kill_all()` encerra todas as sessões e persiste `VexState` e `scratchpad.md`.

---

## 3. Persistência Local (`~/.vex/`)

| Arquivo | Conteúdo |
| :--- | :--- |
| `~/.vex/state.json` | Repositórios, snippets, tarefas (`TaskItem`), budgets de quota, `terminal_font_size` e visibilidade dos painéis |
| `~/.vex/scratchpad.md` | Bloco de notas Markdown com auto-save (1s) |
| `~/.vex/agenda.json` | Eventos do mini-calendário |

---

## 4. Atalhos Globais

- `Cmd/Ctrl + 1..9`: alternar diretamente para a tab do agente #1–#9
- `Cmd/Ctrl + J`: pular para o próximo agente em `WaitingInput`
- `Cmd/Ctrl + N`: abrir modal **Spawn Agent** (com presets e toggle de `git worktree`)
- `Cmd/Ctrl + W`: fechar tab ativa
- `Cmd/Ctrl + K`: abrir **Command Bar** (Snippets, Broadcast, Tabs, Files, Ações)
- `Cmd/Ctrl + B`: mostrar/esconder sidebar esquerda
- `Cmd/Ctrl + \`: mostrar/esconder painel direito
- `Cmd/Ctrl + +` / `-` / `0`: zoom/reset da fonte do terminal
- `Cmd/Ctrl + /`: abrir cola de atalhos
