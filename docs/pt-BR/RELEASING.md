# Lançamento

[English](../en-US/RELEASING.md) · [Índice](README.md)

## Pacotes

| Sistema | Pacote | Observações |
|---|---|---|
| Linux x64 | `ApplyNook-<versão>-x86_64.AppImage` | Compilado no Ubuntu 22.04. Usa as bibliotecas gráficas, de fontes e de C++ do sistema. |
| Windows x64 | `ApplyNook-<versão>-x64-setup.exe` | Inno Setup, por usuário. Desinstalar remove o serviço e as cópias dos programas, não os dados. Sem assinatura: o SmartScreen pode avisar. |

Os dois levam a licença e os avisos de terceiros (`app/packaging/third_party_notices.py`).

## Fluxos

| Fluxo | Quando | O que faz |
|---|---|---|
| Check | Envios para `main`, `development`, `feat/**`, `fix/**` e pull requests para `main` ou `development` | Testes, compilação, conexão MCP e capturas no Linux e no Windows |
| Release | Ao enviar uma tag `vX.Y.Z` | Monta os dois pacotes e cria uma release como **rascunho** |
| Announce update | Manual, depois de publicar | Grava `stable.json` na branch `updates` |

## Publicar uma versão

1. Mude `version` em `app/Cargo.toml` (deve ser igual à tag), rode `cargo update --workspace` em `app/` para o `Cargo.lock` acompanhar (o CI compila com `--locked`) e escreva as notas em `docs/releases/vX.Y.Z.md`. Faça commit dos três.
2. Junte a `development` na `main` e espere o Check.
3. Envie a tag `vX.Y.Z`.
4. Baixe os pacotes do rascunho e teste: instalar, abrir, conectar um cliente, salvar um PDF.
5. Publique a release.
6. Rode **Announce update** com a tag.

## Aviso de atualização

O app instalado lê `https://raw.githubusercontent.com/GustavoCarisRezende/apply-nook/updates/stable.json`:

```json
{ "version": "1.0.1", "url": "https://github.com/GustavoCarisRezende/apply-nook/releases/tag/v1.0.1" }
```

Ele só aponta para páginas de releases deste projeto, ignora versões de teste e nunca baixa nem instala. Compilações de desenvolvimento, `--memory`, `--db` e capturas de tela nunca consultam.
