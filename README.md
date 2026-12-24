# VEX — Your agents orchestrator (`v2.0 Native`)

**Vex** é um orquestrador de agentes de IA **100% nativo em Rust + GPU** (`eframe`/`egui` + `vt100` + `portable-pty`), cross-platform (macOS, Linux e Windows), com layout **terminal-first estilo iTerm2** de 3 colunas.

> **Nota de Versão:** A geração anterior em Tauri v2 + React (`v0.2.0`) está preservada na tag Git `v0.2.0`. A branch `main` agora abriga o **Vex v2.0 Native** sem WebView/Node.

---

## Principais Recursos

- **Terminal GPU Full-Bleed**: emulação VT100/ANSI truecolor com scrollback (5000 linhas), seleção por mouse, `⌘C`/`⌘V`, zoom (`⌘+`/`⌘-`/`⌘0`) e baixa latência.
- **Sidebar Esquerda Estilo iTerm2 (`⌘B`)**: busca instantânea (`Search Tabs`), ordenação, **Attention Queue (`⌘J`)** para pular ao próximo agente aguardando aprovação, tabs verticais (`⌘1..9`) e **AI Quota (5h Real)** no rodapé com countdown ao vivo.
- **Painel Direito Recolhível (`⌘\`)**:
  - **`Files`**: árvore de arquivos com filtro, *Modified only*, syntax highlighting e renderização de Markdown.
  - **`Git`**: branch, diff stats (`+X / -Y`), arquivos alterados e gestão de **worktrees** (*Merge & Cleanup* / *Remove*).
  - **`Tasks`**: backlog rápido com **Spawn from Task** + **Scratchpad** Markdown (`~/.vex/scratchpad.md`).
  - **`Cal`**: mini-calendário mensal, agenda persistida (`~/.vex/agenda.json`) e timer **Pomodoro**.
- **Overlays Nativos**: Command Bar (`⌘K`) com Snippets + Broadcast, Spawn Modal (`⌘N`) com presets (`claude`, `gemini`, `agy`, `aider`, `custom`, `shell`) + isolamento em `git worktree`, e cola de atalhos (`⌘/`).

---

## Pré-requisitos & Execução

- **Rust** toolchain (`rustup`, `cargo`, `rustc`)

```bash
# Executar em modo desenvolvimento
cargo run -p vex-ui

# Build de release otimizado
cargo build --release -p vex-ui

# Pipeline de qualidade (Clippy -D warnings + todos os testes)
cargo clippy --workspace -- -D warnings && cargo test --workspace
```

---

## Documentação

- [Plano & Arquitetura v2.0 Native](docs/V2_NATIVE_REFACTOR.md) — Blueprint completo do Cargo Workspace e fases concluídas.
- [Arquitetura do Sistema](docs/ARCHITECTURE.md) — Fluxo `portable-pty` → `vt100` → `egui::Painter`, estado e atalhos.
- [Padrões de Código](docs/CODE_STANDARDS.md) — Convenções de engenharia em Rust.
- [Contribuindo](CONTRIBUTING.md) — SemVer e Conventional Commits.
- [Roadmap](docs/ROADMAP_MVP.md) — Histórico das versões `v0.1.0`, `v0.2.0` e `v2.0.0-alpha.1`.
