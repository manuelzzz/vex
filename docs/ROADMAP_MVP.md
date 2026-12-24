# Vex — Roadmap do MVP

Este documento define os milestones para levar o **Vex** da fundação funcional de múltiplos PTYs até um orquestrador completo de agentes de IA em paralelo.

---

## Milestone 1 — UX, Presets & Fundação de Uso Diário [x]
**Objetivo:** Tornar o Vex confortável e produtivo para uso diário no macOS, com persistência de workspaces, presets de agentes e controles rápidos de layout.

- [x] **Titlebar Nativa (macOS Polish)**:
  - Configurar `tauri.conf.json` com `titleBarStyle: "Overlay"` e `hiddenTitle: true`.
  - Ajustar header com `data-tauri-drag-region` e padding esquerdo (`pl-20`) para respeitar os botões nativos de janela (*traffic lights*).
- [x] **Persistência de Workspaces/Repositórios**:
  - Persistir `repos`, `selectedRepoId` e `gridLayout` automaticamente via Zustand `persist` (`localStorage`).
- [x] **Modal `+ Spawn Agent` com Presets & Prompt Inicial**:
  - Seleção de repositório alvo.
  - Presets prontos: `Claude Code` (`claude`), `Gemini CLI` (`gemini`), `Antigravity` (`agy`), `Aider` (`aider`), `Custom Command` e `Plain Shell`.
  - Campo de label/nome da tarefa (ex.: *"Auth Refactor"*) e **Prompt/Comando Inicial opcional**, injetado automaticamente no PTY após a inicialização do agente.
- [x] **Controles de Layout & Navegação Rápida**:
  - Toggles no header para alternar o grid entre **Foco (1 col)**, **Split (2 cols)** e **Grid (2x2)**.
  - Atalhos de teclado `Cmd+1` a `Cmd+4` para focar diretamente o terminal `xterm.js` do card correspondente.

---

## Milestone 2 — File Explorer, Keyboard-First UX, Snippets & Git Worktree Isolation [x]
**Objetivo:** Dar visibilidade em tempo real dos arquivos e diffs do repositório, acelerar o fluxo via atalhos globais/snippets e permitir isolamento opcional via `git worktree`.

- [x] **Explorador de Arquivos & Git Status (`FileTree` + `FilePreviewModal`)**:
  - Aba alternável `Repos | Files` na sidebar com árvore de arquivos (`get_repo_tree`) ignorando diretórios pesados (`node_modules`, `.git`, `target`, `.next`, `dist`).
  - Badges sutis de `git status --porcelain` (`M`, `U`/`A`, `D`, `R`) com polling automático a cada 3s e refresh manual.
  - Modal de preview rápido (`read_file_content`) com abas **File Content** e **Git Diff**.
- [x] **Atalhos Globais (Keyboard-First UX)**:
  - `useKeyboardShortcuts` integrado ao `attachCustomKeyEventHandler` do `xterm.js`: `Cmd+N`, `Cmd+W`, `Cmd+1..4`, `Cmd+B`, `Cmd+K`, `Cmd+/` e `?`.
- [x] **Command Palette & Prompt Snippets**:
  - Snippets persistidos no Zustand (`persist`) com presets configurados, criação/edição/remoção e envio para o agente focado ou **Broadcast All**.
- [x] **Isolamento Opcional via `git worktree`**:
  - Toggle *"Isolate in Git Worktree"* no modal `+ Spawn Agent` executando `create_git_worktree` (`.vex/worktrees/<session_id>` na branch `vex/<task-slug>-<id>`), badge da branch no `AgentCard` e confirmação de cleanup (`remove_git_worktree`) ao encerrar.

---

## Milestone 3 — Agent Intelligence & Status [x]
**Objetivo:** Dar visibilidade em tempo real sobre o que cada agente está fazendo sem precisar ler todos os terminais continuamente.

- [x] **Parser de Stream no Backend Rust**:
  - Analisar saída do PTY (removendo códigos ANSI) em `pty.rs` para detectar padrões:
    - `Running`: atividade contínua de saída ou execução de ferramentas.
    - `Waiting for Input`: prompts interativos (`[y/N]`, `Allow?`, `Press Enter`, etc.).
    - `Idle`: silêncio prolongado (4s) após atividade.
- [x] **Indicadores Visuais & Notificações Nativas**:
  - Badges de status com cores distintas no `AgentCard`, `Header` e na `Sidebar`.
  - Comando `send_native_notification` para alertar o usuário quando um agente em segundo plano aguardar aprovação.

---

## Milestone 4 — Cross-Repo Orchestration [x]
**Objetivo:** Orquestrar dezenas de agentes e repositórios a partir de um único ponto de comando.

- [x] **Command Bar Global (`Cmd+K`)**:
  - Paleta de comandos para criar agentes, alternar repositórios, trocar layouts e enviar instruções/snippets.
  - **Broadcast de Prompt**: enviar um mesmo comando ou instrução para o agente focado, para todos os ativos do repositório selecionado (`Repo`) ou para todos os ativos (`All`) simultaneamente.
- [x] **Atalhos Avançados (`Cmd+1..9`)**:
  - Navegação direta entre até 9 panes visíveis, além de atalhos para maximizar/restaurar (`Cmd+Shift+M`) e abrir novo agente (`Cmd+N`).

---

## Consolidação "Nota 10" (`v0.2.0`) [x]
- [x] **Padrões & Contrato IPC**: `docs/CODE_STANDARDS.md`, `docs/IPC_CONTRACT.md`, `CONTRIBUTING.md` e cliente tipado `src/lib/ipc.ts`.
- [x] **Qualidade & Testes**: ESLint + Vitest (9 testes) + Clippy (`-D warnings`) + Cargo tests (9 testes) + `ErrorBoundary` + `ToastContainer`.
- [x] **Segurança & Lifecycle**: CSP explícita, reconciliação de worktrees órfãos no startup e `PtyManager::kill_all` no encerramento.
- [x] **Produtividade & IDE**: Diff stats (`+X / -Y`), Merge assistido de worktree, busca/filtro no `FileTree`, busca (`Cmd+F`) e zoom (`Cmd++`/`-`/`0`) no terminal, `Cmd+K` com navegação por teclado e arquivos, *Respawn Last Agent*, **Team Templates** e cópia limpa de logs.

---

## Fase 2 — Rumo ao "Nota 100" (Próxima Evolução)
- [ ] **Agent-to-Agent Handoff**: enviar o `git diff` ou output limpo de um agente diretamente como contexto/prompt para outro agente.
- [ ] **MCP Server Hub**: gerenciamento centralizado de servidores MCP compartilhados entre `Claude Code`, `Gemini CLI` e `Antigravity`.
- [ ] **Remote SSH & Devcontainer Agents**: orquestrar agentes rodando em servidores remotos ou containers Docker com a mesma UI local.

---

## v2.0 — Vex Native (100% Rust + GPU) [x]
**Objetivo:** Migrar do runtime WebView/React (`v0.2.0`) para um emulador/orquestrador terminal-first estilo iTerm2 em **100% Rust + GPU** (`eframe`/`egui` + `vt100` + `portable-pty`), cross-platform (macOS, Linux e Windows). Veja o blueprint completo em [V2_NATIVE_REFACTOR.md](V2_NATIVE_REFACTOR.md).

- [x] **Fase 1 — Workspace & `vex-core`**: Cargo Workspace (`vex-core` + `vex-ui`), migração headless de PTY/`vt100`, Git, FS, Quota, `state.rs` e `calendar.rs`.
- [x] **Fase 2 — Shell GPU & `TerminalWidget`**: janela `eframe` com tema iTerm2 e renderizador de terminal nativo em GPU.
- [x] **Fase 3 — Sidebar Esquerda**: `Search Tabs`, Attention Queue (`⌘J`), Agent Tabs verticais (`⌘1..9`) e `AI Quota` no rodapé.
- [x] **Fase 4 — Painel Direito Recolhível (`⌘\`)**: abas `Files` (Markdown + syntax), `Git` (diff/worktrees/merge), `Tasks` (+ Scratchpad) e `Calendar` (agenda + Pomodoro).
- [x] **Fase 5 — Overlays & Release `v2.0.0-alpha.1`**: `⌘K`, `⌘N`, `⌘/`, documentação atualizada e validação completa via `cargo clippy` + `cargo test`.
