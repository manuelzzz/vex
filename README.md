# VEX — Your agents orchestrator

**Vex** é uma aplicação desktop nativa para macOS, Linux e Windows projetada para desenvolvedores que operam múltiplos repositórios Git e múltiplos agentes de IA (Claude Code, Gemini CLI, Aider, shells interativos) em paralelo.

Em vez de alternar entre dezenas de abas de terminal sem contexto, o Vex centraliza seus workspaces em uma sidebar, isola cada agente em seu próprio PTY nativo com `xterm.js` e oferece controles rápidos de layout e atalhos de teclado.

---

## Proposta de Valor

- **Orquestração Paralela**: Execute múltiplos agentes em um mesmo repositório ou entre vários projetos simultaneamente em um grid configurável (`1x1`, `2x1`, `2x2`).
- **Terminais Nativos de Alta Performance**: Cada pane é respaldado por um PTY real via `portable-pty` em Rust, com suporte completo a cores 256/truecolor, redimensionamento dinâmico (`FitAddon`) e streaming UTF-8 seguro.
- **Presets & Prompt Inicial**: Inicie agentes pré-configurados (`Claude Code`, `Gemini CLI`, `Antigravity`, `Aider`, `Custom Command`, `Plain Shell`) já com o contexto/prompt da tarefa.
- **Explorador de Arquivos & Git Diff**: Navegue pela árvore de arquivos do repositório selecionado na sidebar com badges de status Git (`M`, `U`/`A`, `D`) e preview rápido de conteúdo e `git diff`.
- **Keyboard-First & Snippets (`Cmd+K`)**: Atalhos globais (`Cmd+N`, `Cmd+W`, `Cmd+B`, `Cmd+1..4`, `Cmd+/`) compatíveis com `xterm.js` e biblioteca persistente de Prompt Snippets com suporte a broadcast.
- **Isolamento via `git worktree`**: Opção no spawn para isolar o agente em `.vex/worktrees/<id>` com branch dedicada e cleanup assistido ao encerrar.
- **Workspaces Persistentes**: Seus repositórios, snippets e preferências de layout ficam salvos automaticamente entre sessões.

---

## Stack Tecnológica

| Camada | Tecnologia |
| :--- | :--- |
| **Shell Desktop & IPC** | Tauri v2 (`tauri`, `tauri-plugin-dialog`) |
| **Backend & PTY** | Rust, Tokio, `portable-pty` |
| **Frontend** | React 19, TypeScript, Vite 6 |
| **Estado** | Zustand (com middleware `persist`) |
| **Terminal Emulado** | `xterm.js` (`@xterm/xterm`, `@xterm/addon-fit`) |
| **Estilização & Ícones** | Tailwind CSS v4, `lucide-react` |

---

## Pré-requisitos

- **Node.js** 18+ e **npm**
- **Rust** toolchain (`rustup`, `cargo`, `rustc`)
- **Pré-requisitos do Tauri v2** para o seu sistema operacional (no macOS: Xcode Command Line Tools)

---

## Desenvolvimento

Instale as dependências JavaScript:

```bash
npm install
```

Execute a aplicação desktop em modo de desenvolvimento (inicia o servidor Vite + compila e abre o binário Tauri):

```bash
npm run tauri dev
```

### Verificação & Build

```bash
# Pipeline completo de qualidade (ESLint + Vitest + Vite Build + Clippy + Cargo Test)
npm run check

# Gerar bundle de produção (.app / .dmg)
npm run tauri build
```

---

## Documentação

- [Arquitetura do Sistema](docs/ARCHITECTURE.md) — Detalhes da ponte IPC, ciclo de vida dos agentes, estratégia de `git worktree` e persistência.
- [Contrato IPC](docs/IPC_CONTRACT.md) — Catálogo tipado de todos os comandos `invoke` e eventos `emit`/`listen`.
- [Padrões de Código](docs/CODE_STANDARDS.md) — Convenções para Rust, TypeScript, React e Zustand.
- [Contribuindo](CONTRIBUTING.md) — Guia de SemVer, Conventional Commits e checklist pré-PR.
- [Roadmap do MVP & Fase 2](docs/ROADMAP_MVP.md) — Milestones concluídas (`v0.2.0`) e evolução futura.
- [Plano Vex v2.0 Native (Rust + GPU)](docs/V2_NATIVE_REFACTOR.md) — Arquitetura do refactor 100% Rust (`eframe`/`egui` + `vt100`) e fases de execução.
