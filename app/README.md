# Apply Nook

Aplicativo local para organizar candidaturas, manter o perfil profissional e preparar currículos por vaga. Rust, Slint, SQLite e Typst. A estrutura do código está em [ARCHITECTURE.md](ARCHITECTURE.md); o guia de desenvolvimento, em [português](../docs/pt-BR/DEVELOPMENT.md) e [inglês](../docs/en-US/DEVELOPMENT.md).

## Rodar

```bash
cargo build --release
```

Os três executáveis ficam em `target/release/` e precisam continuar na mesma pasta: `apply-nook` (app), `apply-nook-pdf` (gerador de PDF) e `apply-nook-mcp` (agentes de IA).

```bash
target/release/apply-nook
```

Para conhecer o app com dados de exemplo, sem gravar nada:

```bash
target/release/apply-nook --memory --demo --page home
```

Os dados ficam em `~/.local/share/apply-nook/` no Linux e em `%APPDATA%\apply-nook\` no Windows. `APPLY_NOOK_DATA_DIR` troca a pasta.

## Testar

```bash
cargo test --workspace
```

Com `APPLY_NOOK_PDF_BIN` apontando para `apply-nook-pdf`, os testes também geram PDFs reais.
