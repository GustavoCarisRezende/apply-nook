# Guia para agentes de IA que contribuem

[English](../en-US/AI_AGENTS.md) · [README do projeto](../../README.pt-BR.md)

## Comece aqui

- Leia o código e os testes do que vai mudar. O código é a referência; [`docs/planning`](../planning/README.md) é o registro de design e pode estar atrás.
- [Desenvolvimento](DEVELOPMENT.md) tem os comandos e a arquitetura; [Como funciona](HOW_IT_WORKS.md) tem as regras que não podem quebrar.

## Onde fica cada coisa

| Você quer mudar | Olhe em |
|---|---|
| Uma regra de negócio | `app/crates/core/src/` e os testes em `app/crates/core/tests/` |
| O que o comparador lê | `app/crates/ats/` |
| O PDF | `app/apps/pdf/` (template `template/classic.typ`), `app/crates/pdf-model/` |
| Uma tela | `app/apps/desktop/ui/screens/<tela>.slint` e `src/screens/<tela>.rs` |
| O que os agentes podem fazer | `app/crates/core/src/agent/` (regras e filtragem), `app/apps/mcp/src/` (ferramentas e instruções) |
| Pacotes e CI | `app/packaging/`, `.github/workflows/` |

## Não quebre

- Agentes nunca recebem contato, notas privadas, o PDF nem o local do download. Aprovar, salvar um PDF e confirmar sugestões continuam com a pessoa.
- Nunca acrescente um fato que o perfil não tem, e nunca acrescente uma nota geral.
- Uma linha só é item de lista quando começa com `- ` (ou `1. `).
- Mudança de esquema exige uma migração que preserve dados e aprovações.
- Mudar o template do PDF muda o `TEMPLATE_VERSION`.

## Antes de dizer que funciona

```bash
cargo test --workspace
python3 scripts/check-translations.py
```

Numa tela, desenhe-a também (`scripts/dev.sh shot <tela>`) no escuro e no claro, em pt-BR e en-US, larga e com cerca de 900 px, e olhe as imagens. Nunca abra o app com os dados reais da pessoa para testar: use `--memory --demo`.

Os builds são lentos e gastam muita memória: prefira `scripts/dev.sh check` e não rode dois ao mesmo tempo.

## Commits e pull requests

- Mensagens como `feat(desktop): …`, `fix(mcp): …`, `docs: …`, em inglês.
- Sem linhas de coautoria nem “gerado com”.
- Não envie, não crie tags, não publique releases e não mexa na branch `updates` sem pedirem.
