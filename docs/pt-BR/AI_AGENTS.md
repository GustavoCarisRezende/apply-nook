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

## Não compile sem autorização

Os builds são lentos e podem travar o computador da pessoa. Peça antes de cada um e espere o sim: um pedido para mudar o código não autoriza um build, e um sim não vale para o build seguinte.

- Vale para todo comando que compila: `cargo build`, `check`, `test`, `clippy`, `run` e `scripts/dev.sh` (exceto `preview`).
- Use primeiro o que roda sem compilar: os programas que já estão em `app/target*/debug/` (`apply-nook --memory --demo`, `apply-nook --screenshot`), `scripts/dev.sh preview` se o `slint-viewer` estiver instalado, e os scripts Python. Esses programas não têm as mudanças feitas depois de compilados: avise quando isso importar.
- Quando só um build responde, junte as mudanças para que um baste e diga qual comando e por quê.
- Com a autorização, rode um build por vez, com a menor prioridade e poucos jobs: `nice -n 19 cargo … -j 4`, ou `DEV_JOBS=4` para o `scripts/dev.sh`.
- Sem autorização, entregue a mudança dizendo que ela não foi compilada nem testada.

## Antes de dizer que funciona

Com autorização para compilar:

```bash
nice -n 19 cargo test --workspace -j 4
```

Sempre:

```bash
python3 scripts/check-translations.py
```

Numa tela, desenhe-a também com um programa que já tenha a mudança (`target/debug/apply-nook --screenshot <tela> <saida.png>`; o `scripts/dev.sh shot` compila) no escuro e no claro, em pt-BR e en-US, larga e com cerca de 900 px, e olhe as imagens. Nunca abra o app com os dados reais da pessoa para testar: use `--memory --demo`.

## Commits e pull requests

- Mensagens como `feat(desktop): …`, `fix(mcp): …`, `docs: …`, em inglês.
- Sem linhas de coautoria nem “gerado com”.
- Não envie, não crie tags, não publique releases e não mexa na branch `updates` sem pedirem.
