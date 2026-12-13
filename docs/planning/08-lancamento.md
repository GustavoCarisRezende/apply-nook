# Lançamento e atualizações

Como uma versão vira pacote, é publicada e chega a quem já usa o app.

## Pacotes

| Sistema | Pacote | Conteúdo |
| --- | --- | --- |
| Linux x64 | `ApplyNook-<versão>-x86_64.AppImage` | Os três programas lado a lado em `usr/bin`, atalho, ícones e licenças. Usa as bibliotecas gráficas, de fontes e o `libstdc++` do sistema. Compilado no Ubuntu 22.04, para funcionar em distribuições a partir dessa idade. |
| Windows x64 | `ApplyNook-<versão>-x64-setup.exe` | Instalação por usuário, sem administrador, em `%LOCALAPPDATA%\Programs\Apply Nook`. Atalho no menu Iniciar e, se a pessoa quiser, na área de trabalho. |

- Desinstalar no Windows para o serviço MCP, remove a tarefa de logon e as cópias dos programas. O banco de dados fica.
- O instalador não tem certificado da Microsoft: o Windows pode mostrar o aviso do SmartScreen. Dizer isso nas notas da versão.
- As licenças dos componentes e das fontes vão nos pacotes (`THIRD-PARTY.txt`, gerado por `app/packaging/third_party_notices.py`).

## Fluxos no GitHub

| Fluxo | Quando | O que faz |
| --- | --- | --- |
| **Check** | A cada envio para `main`, `feat/**` ou `fix/**` e em pull requests | No Ubuntu e no Windows: testes, compilação, conexão MCP por pipes e capturas das telas principais (ficam anexadas à execução, sem comparação automática). |
| **Release** | Ao enviar uma tag `vX.Y.Z` | Confere se a tag é a versão do código, monta o AppImage e o instalador e cria a release como **rascunho**. |
| **Announce update** | Manual, depois de publicar a release | Grava `stable.json` na branch `updates`. Só aceita release publicada e mais nova que a anunciada. |

## Publicar uma versão

1. Mudar `version` em `app/Cargo.toml` e escrever as notas em `docs/releases/vX.Y.Z.md`.
2. Juntar na `main` e conferir que o **Check** passou nos dois sistemas.
3. Criar e enviar a tag `vX.Y.Z`.
4. Baixar os pacotes do rascunho e testar: instalar, abrir, conectar um cliente MCP e salvar um PDF.
5. Publicar a release no GitHub.
6. Rodar **Announce update** com a tag.

Os fluxos manuais só aparecem no GitHub quando estão na branch padrão.

## Aviso de atualização

- Ao abrir, o app instalado lê `https://raw.githubusercontent.com/GustavoCarisRezende/apply-nook/updates/stable.json`:

```json
{ "version": "1.0.1", "url": "https://github.com/GustavoCarisRezende/apply-nook/releases/tag/v1.0.1" }
```

- Só aponta para páginas de releases deste projeto, ignora versões de teste (`-beta`) e não baixa nem instala nada.
- Compilações de desenvolvimento, `--memory`, `--db` e capturas de tela nunca consultam.
- Sem internet ou sem nada anunciado, nada aparece.
- Diferente do Racing Data Studio, não há assinatura: como o app não baixa arquivos, o endereço restrito é a proteção.
