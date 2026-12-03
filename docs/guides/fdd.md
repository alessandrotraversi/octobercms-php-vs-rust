# FDD no October RS

Adaptação do harness [FDD-fullstack](https://github.com/alessandrotraversi/FDD-fullstack) para este PoC.
As skills do pipeline são genéricas (copiadas do harness); o que é October RS entra por `AGENTS.md`,
`docs/context/`, `docs/design/`, pelas skills próprias `october-rs-arch` e `october-parity`, e pelos agentes
em `.claude/agents/`.

```
prd-writer ─► spec-writer ─► implement-feature ─► evaluator ─► fix-runner ─► evaluator … ─► PR
   PRD.md       spec/plan/       1 commit por       eval-report    1 commit
 progress.json  contract.md        fase              -<ts>.md      por ciclo
                                 └────────── implement-and-evaluate (1 feature) ──────────┘
                                 └──── implement-and-evaluate-tmux (wave em paralelo) ────┘
```

## Onde fica cada coisa

| Caminho | Conteúdo |
| --- | --- |
| `AGENTS.md` (`CLAUDE.md` é symlink) | regras de toda sessão; curto |
| `docs/context/` | produto, glossário October, stack, convenções, ambiente |
| `docs/design/README.md` | referência visual do tema demo e da página de benchmark |
| `.claude/skills/` | pipeline FDD + `october-rs-arch` + `october-parity` |
| `.claude/agents/` | o time (pm, architect, rust, laravel, qa, security, designer, design-critic) |
| `.claude/commands/` | `/fdd-status`, `/fdd-context`, `/implement-and-evaluate-tmux` |
| `.claude/settings.json` · `.mcp.json` | permissões e MCPs (context7, playwright) |
| `scripts/init.sh` · `scripts/stop.sh` | sobe/derruba o servidor; o `evaluator` usa esses scripts |
| `docs/templates/` | exemplos abstratos de PRD, progress e pasta de feature |

## Passo a passo

1. **Contexto** — revise `docs/context/*.md`. Conhecimento novo: `/fdd-context <texto>`.
2. **PRD** — `Use a skill prd-writer. Projeto: October RS. Contexto: docs/context/. Saída: docs/`
   Revise as Seções 6, 8 e 9 com o `pm-october`. As 6 entregas do PoC viram features `F01…`; a tradução
   de templates deve entrar cedo (maior risco).
3. **Paridade** — antes da spec de qualquer feature que imita o October, peça ao `laravel-specialist`
   a parity spec e as fixtures (`october-parity`).
4. **Spec** — `spec-writer F<ID>` (interativo; use para as features de fundação e para a tradução de
   templates) ou `spec-writer wave <N>`. Revise o `contract.md` com o `qa-engineer`; peça revisão do
   `architect` (e do `security-specialist` para loader, templates e AJAX).
5. **Implementar** — `git checkout -b feat/F<ID>-<slug>` e depois `implement-and-evaluate F<ID>`.
   Para uma wave inteira: `/implement-and-evaluate-tmux wave <N>` (precisa de tmux).
6. **PR** — revise, faça merge na ordem das dependências, rode `/fdd-status`.

## Quem participa de cada etapa

| Etapa | Agentes |
| --- | --- |
| Contexto / PRD | `pm-october` |
| Paridade | `laravel-specialist` |
| Spec / contrato | `architect`, `qa-engineer`, `security-specialist`, `staff-designer` (UI) |
| Implementar / corrigir | `rust-specialist` (via `implement-feature` / `fix-runner`) |
| Avaliar | skill `evaluator` + `qa-engineer`; `design-critic` para UI |

## Pré-requisitos

- Repositório git (o pipeline faz um commit por fase e abre PR com `gh`). Repo **privado**.
- **mise para todas as linguagens** (ADR 0017): `mise trust && mise install` instala Rust 1.99, PHP 8.4 (com Composer),
  Node 22, `cargo-deny`, `cargo-audit` e `oha` conforme `mise.toml`. Nunca instale versões por brew/rustup/nvm.
  Shims no PATH: `eval "$(mise activate zsh --shims)"` no `~/.zprofile`.
- Docker Desktop: serviços locais por Docker Compose (`mise run services:up`, ADR 0022) e o cluster k3d (ADR 0018).
- `gh` autenticado; `tmux` só para waves.
- October v4 de referência em `php/october/` (veja `php/README.md`).
- Estrutura: `php/` (edição PHP) e `rust/` (edição Rust, workspace Cargo) — ADR 0016. Gates: `./scripts/gates.sh`.
- Node (via mise) apenas para os MCPs (`npx`).

## Diferenças em relação ao FDD-fullstack

- Sem a skill `clean-arch` (TypeScript), sem `package.json`/`scripts/fdd.mjs` e sem scaffold:
  a stack é Rust e as regras de arquitetura estão em `october-rs-arch`.
- `fix-runner` usa migrations/seed SQLite em vez de Prisma.
- O agente `frontend-ui-design` virou `design-critic`, com frontmatter válido e critérios do tema demo.
- `.kiro/` não é gerado a partir de `.claude/` (não há `kiro-sync`); os agentes Kiro são mantidos à parte.
