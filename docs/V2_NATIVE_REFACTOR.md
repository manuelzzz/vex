# Vex v2.0 ("Native") — Plano de Refactor (100% Rust + GPU)

## 1. Contexto & Motivação

A versão `v0.2.0` (preservada na tag Git `v0.2.0`) validou o modelo de orquestração multi-agente do **Vex** sobre **Tauri v2 + React + xterm.js** em um grid de cards. No uso real em fluxo diário, ficou claro que a experiência ideal para quem opera múltiplos agentes em paralelo deve ser **terminal-first**, inspirada no **iTerm2**:

- **Foco total no terminal ativo** (full-bleed no centro, sem peso visual de cards em grid).
- **Troca instantânea por abas verticais à esquerda** com busca, status em tempo real e atalhos `⌘1..9`.
- **Painel utilitário recolhível à direita** reunindo arquivos, Git/worktrees, produtividade multi-agente e calendário.
- **Zero WebView / React**: sair do runtime WebView para reduzir consumo de memória (~150–250 MB → nativo GPU), eliminar latência de IPC JSON e entregar um binário único cross-platform (**macOS, Linux e Windows**).

---

## 2. Decisão de Stack: `eframe`/`egui` + `vt100` + `portable-pty`

| Critério | `eframe` (`egui` + `wgpu`/Metal) + `vt100` | `GPUI` (Zed) |
| :--- | :--- | :--- |
| **Estabilidade no `crates.io`** | Crates estáveis e versionadas | Sem release independente no `crates.io` (depende de commits pinados do monorepo do Zed) |
| **Velocidade de compilação** | Incremental rápido (~5–15s) | Grafo inicial muito pesado (600+ crates) |
| **Painéis ricos (Files, Diff, Markdown, Calendar)** | Widgets maduros e `egui_commonmark` prontos | Exige construir componentes do zero |
| **Cross-platform** | macOS (Metal), Linux (Vulkan/GL), Windows (DX12/Vulkan) | Foco principal em macOS/Linux |
| **Desacoplamento** | Toda a lógica isolada em `vex-core` (zero GUI) | — |

A arquitetura em **Cargo Workspace** (`crates/vex-core` + `crates/vex-ui`) garante que todo o motor de PTY, Git, FS, quota e produtividade permaneça headless e reutilizável caso outro frontend seja adotado no futuro.

---

## 3. Arquitetura do Cargo Workspace

```mermaid
flowchart TB
  subgraph Workspace["Vex v2.0 — 100% Rust Workspace"]
    subgraph Core["crates/vex-core (Headless, Testável, Zero GUI)"]
      PTY["pty.rs\nportable-pty + vt100::Parser\nANSI status & quota parser"]
      GIT["git.rs\nbranch, status, diff stats\nworktree add/list/merge/remove"]
      FS["fs.rs\nrepo tree + safe file/diff reader"]
      QUOTA["quota.rs\n~/.claude + ~/.gemini 5h window"]
      STATE["state.rs\n~/.vex/state.json (repos, snippets, tasks, notes)"]
      CAL["calendar.rs\ncalendário mensal + agenda local/macOS"]
      NOTIF["notify.rs\nnotificações nativas OS"]
    end

    subgraph UI["crates/vex-ui (eframe / egui GPU App)"]
      THEME["theme.rs\nPaleta iTerm/Catppuccin (#181825 / #1e1e2e)"]
      LEFT["left_panel.rs\nSearch Tabs + Attention Queue\nAgent Tabs (⌘1..9) + AI Quota"]
      TERM["terminal_widget.rs\nRenderizador GPU monospace\ncores truecolor, seleção, scrollback, copy/paste"]
      RIGHT["right_panel.rs\nTabs: Files | Git | Tasks/Notes | Calendar"]
      MODALS["overlays.rs\n⌘K Command Bar + ⌘N Spawn + Merge Confirm"]
    end
  end

  UI --> Core
```

### Estrutura de Diretórios Alvo

- `Cargo.toml` (workspace root: `crates/vex-core`, `crates/vex-ui`)
- `crates/vex-core/src/`:
  - `lib.rs` — reexports e tipos compartilhados
  - `pty.rs` — `PtyManager`, `vt100::Parser` (framebuffer da tela em memória), detecção de `running`/`waiting_input`/`idle`, parser de rate-limit/quota e `kill_all`
  - `git.rs` — `get_git_branch`, `get_git_status`, `get_git_diff_stats`, `create_git_worktree`, `list_git_worktrees`, `merge_worktree_branch`, `remove_git_worktree`
  - `fs.rs` — `get_repo_tree` (ignorando `node_modules`, `.git`, `target`, `.next`, `dist`, `.vex`) e `read_file_content` (com proteção contra path traversal e limite de bytes)
  - `quota.rs` — leitura real da janela deslizante de 5h (`~/.claude/projects/*.jsonl`, `~/.gemini/antigravity-cli`, `~/.gemini/tmp`) e cálculo de `resets_at_ms`
  - `state.rs` — persistência local em `~/.vex/state.json` (repositórios, snippets, tarefas, preferências de tema/fonte, histórico de spawns)
  - `calendar.rs` — calendário mensal + agenda do dia (`~/.vex/agenda.json` cross-platform + leitura opcional do Calendário do macOS)
  - `notify.rs` — notificações nativas do SO
- `crates/vex-ui/src/`:
  - `main.rs`, `app.rs` — ciclo de vida `eframe`, layout 3 colunas e atalhos globais
  - `theme.rs` — paleta escura iTerm2/Catppuccin (`#181825` sidebars, `#1e1e2e` terminal, `#313244` divisores, acentos índigo/esmeralda/âmbar)
  - `terminal_widget.rs` — renderização GPU via `egui::Painter` lendo células do `vt100::Screen`
  - `left_panel.rs` — busca de tabs, fila de atenção, lista vertical de agentes e widget `AI Quota`
  - `right_panel.rs` — abas `Files`, `Git`, `Tasks` (+ Scratchpad) e `Calendar`
  - `command_palette.rs`, `spawn_modal.rs`, `shortcuts_modal.rs` — overlays modais

---

## 4. Especificação do Layout 3 Colunas (Estilo iTerm2)

```text
┌──────────────────────┬─────────────────────────────────────────────┬──────────────────────────┐
│ Q Search Tabs   ↑↓   │                                             │ [Files][Git][Tasks][Cal] │
│ ──────────────────── │                                             │ ──────────────────────── │
│ ● agy (agy)       ⌘1 │  > Bom, vamos planejar esse refactor...     │ 🔍 Filter   [Modified]   │
│   ~/Dev/Recruta      │                                             │ ▾ src/                   │
│   agy idle           │  (Terminal GPU full-bleed, fonte nativa,    │   ▸ vex-core/            │
│                      │   zero bordas de card, foco total no CLI    │   ▾ vex-ui/              │
│ ◉ claude (auth)   ⌘2 │   do agente ativo — troca instantânea       │     main.rs          [M] │
│   ~/Dev/vex          │   com ⌘1..⌘9 ou ⌘J para próximo bloqueado)  │     terminal.rs      [U] │
│   needs input  [y/N] │                                             │ ──────────────────────── │
│                      │                                             │ Preview: README.md       │
│ ● gemini          ⌘3 │                                             │ (Markdown renderizado    │
│   ~/Dev/api          │                                             │  ou código / git diff)   │
│   running            │                                             │                          │
│ ──────────────────── │                                             │                          │
│ AI QUOTA (5h Real)   │                                             │                          │
│ ● Claude  42% 3h12m  │                                             │                          │
│ ● Agy     18% 4h05m  │                                             │                          │
│ ● Gemini   5%   —    │                                             │                          │
└──────────────────────┴─────────────────────────────────────────────┴──────────────────────────┘
```

### Painel Esquerdo (`left_panel.rs`)
- Input `Q Search Tabs` + botão de ordenação (`↑↓`: criação, status de atenção ou repositório).
- **Attention Queue**: destaque automático no topo para agentes em `waiting_input`.
- **Lista Vertical de Agent Tabs**: título (`agy (agy)`), dot de status (`●` verde `running`, âmbar pulsante `needs input`, azul `idle`), badge `⌘1..9`, caminho do projeto e sub-status.
- **Rodapé Fixo (`AI Quota`)**: consumo real na janela de 5h + countdown ao vivo (`Resets in Xh Ym`).

### Painel Central (`terminal_widget.rs`)
- Terminal GPU **full-bleed** sem bordas de card.
- Suporte completo a cores ANSI 16 / 256 / truecolor (RGB), atributos (bold, italic, underline), cursor block/bar, scrollback com roda do mouse, seleção de texto, `⌘C`/`⌘V`, redimensionamento dinâmico do PTY e zoom da fonte (`⌘+` / `⌘-` / `⌘0`).

### Painel Direito Recolhível (`right_panel.rs` — toggle `⌘\`)
- **`Files`**: árvore de arquivos com busca, filtro *Modified only*, badges Git (`M`/`U`/`A`/`D`) e visualizador integrado com syntax highlighting e renderização de Markdown.
- **`Git`**: status detalhado da branch/worktree do agente ativo, diff colorido e ações de **Merge & Cleanup** / **Remove Worktree**.
- **`Tasks`**: backlog rápido por repositório (`[ ]`/`[x]`) com ação **"Spawn Agent from Task"** + **Scratchpad** Markdown persistente (`~/.vex/scratchpad.md`).
- **`Calendar`**: mini-calendário mensal + agenda do dia + timer Pomodoro discreto.

---

## 5. Suite de Produtividade Multi-Agente

Projetada para eliminar *context switching* ao operar 3–6 agentes em paralelo:

1. **Attention Queue (`⌘J`)**: atalho único para pular diretamente ao próximo agente bloqueado esperando `[y/N]`, `Allow?` ou aprovação de ferramenta.
2. **Task Queue → Spawn**: anote demandas enquanto outros agentes trabalham e dispare um novo agente já com a tarefa pré-preenchida como prompt inicial.
3. **Scratchpad Persistente (`~/.vex/scratchpad.md`)**: bloco de notas Markdown instantâneo para stack traces, decisões de arquitetura e rascunhos de prompts.
4. **Mini-Calendário + Agenda + Pomodoro**: visão diária de compromissos e timer de foco sem sair do terminal.
5. **Global Command Bar (`⌘K`)**: buscar tabs, abrir arquivos, trocar workspace e disparar snippets com broadcast (agente focado, repositório ou todos).

---

## 6. Checklist das 5 Fases de Execução

### Fase 1 — Workspace & `vex-core`
- [x] Criar `Cargo.toml` workspace root (`crates/vex-core`, `crates/vex-ui`).
- [x] Migrar e modularizar `pty.rs` (com `vt100::Parser`), `git.rs`, `fs.rs`, `quota.rs` e `notify.rs` para `crates/vex-core`.
- [x] Criar `state.rs` (`~/.vex/state.json`) e `calendar.rs` (`~/.vex/agenda.json` + leitura opcional macOS).
- [x] Remover o stack Tauri/React (`src/`, `package.json`, `src-tauri/`) mantendo `v0.2.0` na tag Git.
- [x] Validar `cargo test -p vex-core`.

### Fase 2 — Shell GPU (`vex-ui`) & Emulador de Terminal Nativo
- [ ] Configurar janela `eframe` e `theme.rs` (paleta iTerm2/Catppuccin).
- [ ] Implementar `TerminalWidget` com `egui::Painter` lendo `vt100::Screen`.
- [ ] Garantir fidelidade de teclado (setas, `Ctrl+C`, `Tab`, `Esc`, `Backspace`), seleção de texto, scrollback e `⌘C`/`⌘V`.

### Fase 3 — Sidebar Esquerda (`left_panel.rs`)
- [ ] Implementar `Search Tabs` e botão de ordenação `↑↓`.
- [ ] Implementar Attention Queue (`⌘J`) e lista vertical de Agent Tabs (`⌘1..9`).
- [ ] Integrar widget fixo `AI Quota (5h Real + countdown)` no rodapé.

### Fase 4 — Painel Direito Recolhível (`right_panel.rs`, `⌘\`)
- [ ] Implementar aba `Files` (árvore, busca, *Modified only*, syntax highlighting e Markdown).
- [ ] Implementar aba `Git` (status, diff colorido, worktrees e Merge & Cleanup).
- [ ] Implementar aba `Tasks` (backlog + Spawn from Task + Scratchpad `~/.vex/scratchpad.md`).
- [ ] Implementar aba `Calendar` (mini-calendário mensal, agenda do dia e Pomodoro timer).

### Fase 5 — Overlays (`⌘K`, `⌘N`, `⌘/`) & Release `v2.0.0-alpha.1`
- [ ] Implementar `CommandPalette`, `SpawnModal` e `ShortcutsModal` nativos em `egui`.
- [ ] Configurar atalhos globais: `⌘1..9`, `⌘J`, `⌘N`, `⌘W`, `⌘K`, `⌘B`, `⌘\`, `⌘+`/`⌘-`/`⌘0`.
- [ ] Atualizar `README.md` e `docs/ARCHITECTURE.md` e publicar `v2.0.0-alpha.1`.

---

## 7. Critérios de Verificação

- **Checks automatizados**:
  ```bash
  cargo clippy --workspace -- -D warnings
  cargo test --workspace
  ```
- **Validação manual (`cargo run -p vex-ui`)**:
  1. Abrir 3+ agentes (`agy`, `claude`, `zsh`), alternar com `⌘1..3`, pular bloqueios com `⌘J` e filtrar via `Search Tabs`.
  2. Validar TUIs interativos (`agy`, `claude`, `vim`/`htop`), seleção de texto, `⌘C`/`⌘V`, scrollback e zoom.
  3. Exercitar todas as abas do painel direito (`Files`, `Git`, `Tasks`, `Calendar`) e confirmar encerramento limpo sem processos PTY órfãos.
