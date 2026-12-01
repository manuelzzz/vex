# Vex — Contrato IPC (Tauri v2)

Documentação oficial de todos os **Commands** (`invoke`) e **Events** (`listen` / `emit`) entre Frontend (`src/`) e Backend (`src-tauri/src/`).

---

## 1. Commands (`invoke`)

### Ciclo de Vida de PTY (`pty.rs` / `commands.rs`)

| Comando | Parâmetros | Retorno | Descrição |
| :--- | :--- | :--- | :--- |
| `spawn_agent_session` | `{ sessionId: string, cwd: string, shellCmd?: string \| null }` | `()` | Abre um PTY em `cwd`, injeta `shellCmd` opcional e inicia streaming. |
| `write_to_session` | `{ sessionId: string, data: string }` | `()` | Envia keystrokes ou prompts para o stdin do PTY. |
| `resize_session` | `{ sessionId: string, rows: number, cols: number }` | `()` | Sincroniza dimensões do PTY com o `FitAddon` do `xterm.js`. |
| `kill_session` | `{ sessionId: string }` | `()` | Encerra o processo filho e limpa a sessão. |

### Repositório, Arquivos & Git (`commands.rs`)

| Comando | Parâmetros | Retorno | Descrição |
| :--- | :--- | :--- | :--- |
| `get_git_branch` | `{ path: string }` | `string` | Retorna a branch atual (`HEAD` ou `"no-git"`). |
| `get_repo_tree` | `{ path: string }` | `FileTreeNode[]` | Árvore hierárquica de arquivos (ignora `node_modules`, `.git`, `target`, `.next`, `dist`, `.vex`). |
| `get_git_status` | `{ path: string }` | `Record<string, string>` | Mapa `relativePath -> status` (`M`, `U`, `A`, `D`, `R`) via `git status --porcelain`. |
| `read_file_content` | `{ repoPath: string, relativePath: string }` | `FilePreviewData` | Retorna `{ content, diff, isBinary, truncated }` (limite 512 KB). |

### Isolamento via `git worktree` (`commands.rs`)

| Comando | Parâmetros | Retorno | Descrição |
| :--- | :--- | :--- | :--- |
| `create_git_worktree` | `{ repoPath: string, sessionId: string, taskName: string }` | `WorktreeInfo` | Cria `.vex/worktrees/<sessionId>` na branch `vex/<slug>-<id>` e garante `.vex/` em `.git/info/exclude`. |
| `remove_git_worktree` | `{ repoPath: string, worktreePath: string, branchName?: string \| null, deleteBranch?: boolean }` | `()` | Executa `git worktree remove --force` e opcionalmente `git branch -D`. |
| `list_git_worktrees` | `{ repoPath: string }` | `WorktreeInfo[]` | Lista worktrees gerenciados pelo Vex (`.vex/worktrees/*`) via `git worktree list --porcelain`. |
| `get_git_diff_stats` | `{ cwd: string }` | `GitDiffStats` | Retorna resumo `{ filesChanged, insertions, deletions }` via `git diff --shortstat` + untracked. |
| `merge_worktree_branch` | `{ repoPath: string, branchName: string }` | `()` | Executa `git merge --no-ff` da branch do worktree na branch principal, abortando em conflitos. |

### Telemetria & Notificações (`commands.rs`)

| Comando | Parâmetros | Retorno | Descrição |
| :--- | :--- | :--- | :--- |
| `get_provider_real_usage` | `{}` | `RealProviderWindow[]` | Lê logs locais (ex.: `~/.claude/projects/*.jsonl`) na janela deslizante de 5h e retorna tokens, requisições e `resetsAtMs`. |
| `send_native_notification` | `{ title: string, body: string }` | `()` | Dispara notificação nativa do SO (macOS `osascript` / Linux `notify-send`). |

---

## 2. Events (`emit` → `listen`)

| Evento | Payload | Origem | Descrição |
| :--- | :--- | :--- | :--- |
| `pty-output-{sessionId}` | `string` | `pty.rs` | Chunks UTF-8 seguros do stdout/stderr do PTY. |
| `pty-status-{sessionId}` | `"running" \| "waiting_input" \| "idle"` | `pty.rs` | Transições de estado detectadas pelo parser de stream e monitor de inatividade (4s). |
| `pty-quota-{sessionId}` | `{ hitLimit: boolean, resetsAtMs?: number }` | `pty.rs` | Emitido quando o CLI imprime aviso de rate-limit/quota no terminal. |
| `pty-exit-{sessionId}` | `()` | `pty.rs` | Sinaliza que o processo filho encerrou. |
