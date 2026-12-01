# Vex — Arquitetura do Sistema

O **Vex** (*"Your agents orchestrator"*) é uma aplicação desktop construída sobre **Tauri v2** (backend em Rust) e **React + TypeScript + Tailwind CSS + xterm.js** (frontend), projetada para orquestrar múltiplos agentes de IA em paralelo sobre múltiplos repositórios Git locais.

---

## 1. Visão Geral da Arquitetura IPC

A comunicação entre Frontend e Backend utiliza os dois canais nativos do Tauri v2:

- **Commands (`invoke`)**: Chamadas RPC tipadas (Frontend → Backend) para controle de ciclo de vida de PTYs e operações Git.
- **Events (`listen` / `emit`)**: Streaming assíncrono de alta frequência (Backend → Frontend) para saída de terminal (`pty-output-{session_id}`) e sinalização de encerramento (`pty-exit-{session_id}`).

```mermaid
flowchart LR
  subgraph Frontend["Frontend (WebView — React + TypeScript)"]
    UI["Header / Sidebar / Grid"]
    Store["Zustand Store (useVexStore + persist)"]
    XTerm["TerminalPane (xterm.js + FitAddon)"]
    UI --> Store
    UI --> XTerm
  end

  subgraph IPC["Tauri v2 IPC Bridge"]
    CMD["invoke(): PTY (spawn/write/resize/kill), Files & Git (get_repo_tree, get_git_status, read_file_content, get_git_branch), Worktrees (create_git_worktree, remove_git_worktree)"]
    EVT["emit()/listen(): pty-output-{id}, pty-exit-{id}"]
  end

  subgraph Backend["Backend (Rust — Tauri + Tokio + portable-pty)"]
    Commands["commands.rs"]
    PtyMgr["PtyManager (Arc<Mutex<HashMap<String, PtySession>>>)"]
    Reader["Reader Thread (UTF-8 safe chunking)"]
    Shell["Login Shell + Agent CLI (claude / gemini / aider / shell)"]
    Commands --> PtyMgr
    PtyMgr --> Shell
    Shell --> Reader
  end

  XTerm -- "keystrokes / resize" --> CMD
  CMD --> Commands
  Reader -- "stdout/stderr stream" --> EVT
  EVT --> XTerm
```

### Fluxo de Dados do Terminal
1. **Registro de Listeners Antes do Spawn**: O `TerminalPane` registra `listen("pty-output-{id}")` e `listen("pty-exit-{id}")` *antes* de invocar `spawn_agent_session` para garantir que nenhum byte inicial do shell seja perdido.
2. **PTY Nativo (`portable-pty`)**: O `PtyManager` abre um par master/slave com `TERM=xterm-256color` e `COLORTERM=truecolor`, inicia o shell de login (`$SHELL -l` no macOS/Linux ou `powershell.exe` no Windows) no diretório `cwd` alvo e, se configurado, injeta o comando inicial + prompt no `writer`.
3. **Streaming UTF-8 Seguro**: Uma thread dedicada lê chunks de até 8 KiB do master PTY. A função `drain_valid_utf8` retém sequências multibyte incompletas na borda do buffer até o próximo `read()`, evitando caracteres corrompidos em saídas com ANSI/Unicode.
4. **Sincronização de Viewport**: Um `ResizeObserver` com `requestAnimationFrame` aciona `FitAddon.fit()` e envia `resize_session(rows, cols)` ao backend.

---

## 2. Ciclo de Vida de um Agente

Cada card no grid representa uma `AgentSession` vinculada a um repositório e a uma sessão PTY isolada.

```mermaid
stateDiagram-v2
  [*] --> Starting: spawnAgent() + invoke("spawn_agent_session")
  Starting --> Running: PTY aberto + shell pronto
  Starting --> Error: Falha ao abrir PTY ou cwd inválido
  Running --> WaitingInput: Prompt de aprovação detectado no stdout (M3)
  WaitingInput --> Running: Usuário aprova / envia input via xterm.js
  Running --> Idle: Processo ocioso / aguardando próxima instrução (M3)
  Idle --> Running: Novo comando ou broadcast (M4)
  Running --> Exited: Processo filho encerra (pty-exit-{id})
  Running --> Killed: Usuário clica em Kill (invoke("kill_session"))
  WaitingInput --> Killed: Usuário encerra sessão
  Idle --> Killed: Usuário encerra sessão
  Exited --> [*]
  Killed --> [*]
  Error --> [*]
```

### Estados Atuais vs. Evolução
- **MVP M1–M3 (Atual)**: `starting` → `running` ↔ `waiting_input` ↔ `idle` → `exited` | `error` (mais remoção imediata via `kill_session`). O parser em `pty.rs` remove sequências ANSI, detecta prompts interativos e emite `pty-status-{session_id}` + notificação nativa via `send_native_notification` quando um agente em segundo plano aguarda input.

---

## 3. Estratégia de Isolamento via `git worktree` (Milestone 2)

Rodar múltiplos agentes no mesmo diretório de trabalho causa conflitos de arquivos sujos, `git checkout` concorrentes e corrupção de índice. A estratégia do Vex para isolamento sem duplicar o `.git`:

1. **Diretório Dedicado**: Cada agente isolado recebe um worktree em `<repo_root>/.vex/worktrees/<session_id_short>` associado a uma branch efêmera `vex/<agent-slug>-<short_id>`.
2. **Exclusão no Git**: O Vex garante que `.vex/` esteja ignorado (via `.git/info/exclude` local, sem poluir o `.gitignore` versionado do projeto).
3. **Execução Transparente**: O `cwd` passado para `spawn_agent_session` aponta para o path do worktree em vez da raiz principal do repositório.
4. **Diff & Merge/Cleanup**:
   - Inspecionar mudanças via `git status --porcelain` e `git diff` no worktree.
   - Ao finalizar, o usuário pode fazer **merge/cherry-pick** da branch do agente para a branch base ou descartar com `git worktree remove --force` + `git branch -D`.

---

## 4. Gerenciamento de Estado Persistente

| Camada | Escopo | Mecanismo |
| :--- | :--- | :--- |
| **Repositórios & Preferências** | Lista de `Repository` (`id`, `name`, `path`, `branch`), `selectedRepoId`, `gridLayout` (`focus` \| `split` \| `grid`), `isSidebarOpen`, `snippets` | Zustand `persist` middleware em `localStorage` (`vex.store.v1`) |
| **Sessões Ativas (Runtime)** | `agents` (inclui `worktreePath` e `worktreeBranch` opcionais), `focusedAgentId`, `maximizedAgentId` | Estado efêmero em memória (Zustand); PTYs são vinculados ao ciclo de vida do processo Tauri |

---

## 5. Catálogo de Comandos IPC & Atalhos Globais

### Comandos Tauri (`commands.rs`)
- **PTY**: `spawn_agent_session`, `write_to_session`, `resize_session`, `kill_session`
- **Git & File Explorer**: `get_git_branch`, `get_repo_tree`, `get_git_status`, `read_file_content`
- **Git Worktree**: `create_git_worktree`, `remove_git_worktree`
- **Telemetria & Notificações**: `get_provider_real_usage`, `send_native_notification`

### Atalhos Globais (`useKeyboardShortcuts` + `xterm.js`)
Os atalhos são interceptados via `term.attachCustomKeyEventHandler` para funcionarem mesmo com foco dentro do terminal:
- `Cmd/Ctrl + N`: Abrir modal `+ Spawn Agent`
- `Cmd/Ctrl + W`: Encerrar agente focado (com confirmação se rodando ou em worktree)
- `Cmd/Ctrl + 1..9`: Focar terminal do Agente #1 a #9
- `Cmd/Ctrl + Shift + M`: Maximizar / restaurar agente focado
- `Cmd/Ctrl + B`: Mostrar/esconder Sidebar
- `Cmd/Ctrl + K`: Abrir Global Command Bar & Snippets (ações, troca de workspace, broadcast por repo ou global)
- `Cmd/Ctrl + /` (ou `?` fora de inputs): Abrir cola de atalhos
