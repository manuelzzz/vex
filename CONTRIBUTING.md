# Contribuindo com o Vex

Obrigado por contribuir com o **Vex**! Este guia define nosso fluxo de versionamento, commits e verificação local.

---

## 1. Versionamento Semântico (SemVer)

O Vex segue o **Semantic Versioning** (`vMAJOR.MINOR.PATCH`):
- **MAJOR (`X.0.0`)**: mudanças incompatíveis de arquitetura, store persistido ou contrato IPC.
- **MINOR (`0.X.0`)**: novas funcionalidades retrocompatíveis (ex.: novo comando IPC, painel, suporte a novo provedor).
- **PATCH (`0.0.X`)**: correções de bugs, ajustes de UI/performance e melhorias de documentação.

> As tags de release devem ser anotadas no Git (`git tag -a vX.Y.Z -m "Release vX.Y.Z"`), sincronizadas com `package.json` e `src-tauri/tauri.conf.json`.

---

## 2. Conventional Commits

Todas as mensagens de commit devem seguir o padrão **Conventional Commits**:

```text
<tipo>(<escopo opcional>): <descrição curta no imperativo>
```

Tipos aceitos:
- `feat`: nova funcionalidade (`MINOR`)
- `fix`: correção de bug (`PATCH`)
- `docs`: alteração apenas em documentação
- `refactor`: refatoração sem mudança de comportamento
- `perf`: melhoria de performance
- `test`: adição ou ajuste de testes
- `chore`: manutenção de build, dependências ou tooling

Exemplos:
- `feat(worktree): add assisted merge before worktree removal`
- `fix(pty): preserve incomplete UTF-8 sequences across read chunks`
- `docs: add code standards and IPC contract`

---

## 3. Checklist Antes de Commitar / Abrir PR

1. Seguir os padrões descritos em [docs/CODE_STANDARDS.md](docs/CODE_STANDARDS.md).
2. Atualizar [docs/IPC_CONTRACT.md](docs/IPC_CONTRACT.md) caso algum comando ou evento Tauri tenha sido adicionado/alterado.
3. Validar compilação de backend e frontend:
   ```bash
   cargo check --manifest-path src-tauri/Cargo.toml
   npm run build
   ```
