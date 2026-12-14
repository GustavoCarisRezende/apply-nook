# Desenvolvimento e arquitetura

[English](../en-US/DEVELOPMENT.md) · [Índice](README.md)

## Requisitos

- Rust 1.96 ou mais novo (o CI usa 1.99.1).
- Linux: `libfontconfig1-dev libfreetype-dev libxkbcommon-dev pkg-config` (ou os equivalentes da sua distribuição).
- Windows: as ferramentas de compilação MSVC.

Este repositório usa o formato de objetos SHA-256 do Git.

## Compilar e rodar

Em `app/`:

```bash
cargo build --release
```

Os três programas em `target/release/` precisam ficar na mesma pasta: `apply-nook` (app), `apply-nook-pdf` (gerador de PDF) e `apply-nook-mcp` (clientes de IA e serviço).

Para trabalhar na interface, `scripts/dev.sh` usa o renderizador por software, uma pasta de build separada e um limite de 16 GB de memória (Linux, com `systemd-run`):

```bash
scripts/dev.sh check                 # só os erros de Slint e Rust
scripts/dev.sh run --memory --demo   # abre o app com dados de exemplo, sem gravar
scripts/dev.sh shot detail           # desenha uma tela em screenshots-out/
scripts/dev.sh test                  # testes do desktop
```

O `dev.sh` compila só o desktop. Compile os auxiliares uma vez: `CARGO_TARGET_DIR=$PWD/target-desktop cargo build -p apply-nook-pdf -p apply-nook-mcp`.

## Testar

```bash
cargo test --workspace
python3 scripts/check-translations.py
```

O CI roda os testes no Linux e no Windows e a checagem de traduções no Linux, confere a conexão inicial do MCP e renderiza as telas principais.

## Capturas de tela

`apply-nook --screenshot <tela> <saida.png> [--light] [--lang en-US] [--width N] [--height N] [--click X,Y] [--update VERSÃO] [--appimage]`, com `APPLY_NOOK_TODAY=2025-12-03` para uma data fixa. Não precisa de tela. As imagens do README vêm de `scripts/screenshots.sh`.

## Variáveis de ambiente

| Variável | Uso |
|---|---|
| `APPLY_NOOK_DATA_DIR` | Outra pasta de dados |
| `APPLY_NOOK_PDF_BIN`, `APPLY_NOOK_MCP_BIN` | Onde estão os auxiliares |
| `APPLY_NOOK_MCP_TOKEN` | Token de uma conexão MCP, no lugar de `--token` |
| `APPLY_NOOK_TODAY` | “Hoje” fixo para testes e capturas |

## Arquitetura

```text
app/
├── crates/core        domínio, SQLite, regras e serviços (único lugar com regras de negócio)
├── crates/pdf-model   documento do currículo, protocolo do auxiliar, legibilidade (puro)
├── crates/ats         idioma, requisitos da vaga, comparador (puro)
├── apps/desktop       interface Slint: binário apply-nook
├── apps/mcp           adaptador MCP, serviço em segundo plano e instalador
└── apps/pdf           template Typst e extração de texto: binário apply-nook-pdf
```

- O desktop e o serviço MCP chamam o `core`; não conversam entre si. O desktop percebe as gravações do serviço pelo contador de mudanças do SQLite.
- O `core` não depende de Typst: os PDFs vêm do auxiliar, executado como processo filho.
- As migrações ficam em `crates/core/src/db/migrations/` e são aplicadas pelo desktop na abertura, depois de gravar uma cópia do banco (`crates/core/src/db/migration_copy.rs`). O serviço MCP recusa um esquema que não conhece.
- Cada tela tem um arquivo Slint com seu estado (`ui/screens/`) e um módulo Rust (`src/screens/`). Componentes e padrão de tela: [`apps/desktop/README.md`](../../app/apps/desktop/README.md).
- Contratos entre os módulos em detalhe: [`app/ARCHITECTURE.md`](../../app/ARCHITECTURE.md).

## Convenções

- Código e comentários em inglês. Textos de interface em pt-BR dentro de `@tr()` com a entrada en-US no `.po`; textos montados em Rust usam `lang.pick("pt", "en")`.
- Estilo do `cargo fmt`. Sem `unsafe`, exceto a única chamada no Windows que fecha o console do serviço.
- Texto que vem de anúncios ou agentes é dado: só o markdown reduzido é desenhado, e links não são abertos.
- Mudança de esquema exige migração; mudança de comportamento exige teste.
