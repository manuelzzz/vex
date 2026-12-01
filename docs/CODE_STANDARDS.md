# Vex — Padrões de Código & Engenharia

Este documento define as convenções técnicas obrigatórias para o backend em **Rust** e o frontend em **React + TypeScript** do **Vex**.

---

## 1. Backend (Rust / Tauri v2)

### Tratamento de Erros & Segurança
- **Zero `unwrap()` / `expect()` em código de produção**: comandos Tauri devem retornar `Result<T, String>` (ou erro tipado serializável) com mensagens claras e acionáveis.
- **Validação de Caminhos (Path Traversal)**: qualquer comando que receba caminhos relativos (`read_file_content`) deve rejeitar `Component::ParentDir`, `Component::RootDir` e caminhos absolutos.
- **Limites Explícitos de I/O**: leituras recursivas de diretório e preview de arquivos devem impor limites de profundidade (`MAX_TREE_DEPTH`), quantidade de nós e bytes (`MAX_PREVIEW_BYTES`).
- **Threads & Locks**: manter locks de `Mutex` pelo menor tempo possível (nunca segurar um `Mutex` enquanto executa I/O bloqueante ou `app.emit()` em loop).

### Estilo & Documentação
- Funções públicas e comandos `#[tauri::command]` devem possuir docstrings `///` concisas descrevendo o propósito.
- Structs retornadas ao frontend devem usar `#[derive(Serialize)]` com `#[serde(rename_all = "camelCase")]`.
- Executar `cargo check` e `cargo clippy -- -D warnings` antes de cada commit que altere `src-tauri/`.

---

## 2. Frontend (React 19 + TypeScript + Tailwind CSS v4)

### TypeScript & Estado
- **Zero `any`**: todas as props, payloads IPC e estados devem ser explicitamente tipados (`strict: true`).
- **Seletores Granulares no Zustand**: preferir `useVexStore((s) => s.campo)` em vez de desestruturar o store inteiro, evitando re-renderizações desnecessárias dos terminais `xterm.js`.
- **Persistência Explícita**: apenas preferências e metadados duráveis vão no `partialize` do `persist` (`repos`, `selectedRepoId`, `gridLayout`, `isSidebarOpen`, `snippets`, `providerUsage`). Sessões PTY ativas são efêmeras.

### Componentes & Hooks
- Componentes focados e coesos; lógica de teclado global isolada em hooks (`useKeyboardShortcuts`).
- Listeners Tauri (`listen()`) devem ser registrados **antes** de comandos que iniciam streams (`spawn_agent_session`) e limpos no `return () => { ... }` do `useEffect` com guarda `disposed`.
- Executar `npm run build` (`tsc && vite build`) antes de cada commit.

---

## 3. UI / UX & Acessibilidade
- Paleta DevTools escura consistente (`#09090b` background, `#27272a` bordas, `indigo` para foco/ação primária, `amber` para atenção/`waiting_input`, `emerald` para ativo, `rose` para erro/destrutivo).
- Atalhos globais devem respeitar `isGlobalShortcutEvent` e funcionar mesmo com o foco dentro do `xterm.js`.
