# Apply Nook

[![Check](https://github.com/GustavoCarisRezende/apply-nook/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/GustavoCarisRezende/apply-nook/actions/workflows/check.yml)

🇺🇸 [Read in English](README.md)

**Sua busca por emprego, no seu computador.** O Apply Nook acompanha as candidaturas, guarda o seu histórico profissional e ajuda a montar um currículo para cada vaga — à mão ou com o seu agente de IA, usando só fatos que você confirmou. Gratuito, de código aberto, sem conta e sem servidor.

![Início: o que está vencido, o que é para hoje e o que vem a seguir](docs/images/pt-BR/home.png)

## Do anúncio da vaga ao PDF conferido

![Uma candidatura, o currículo montado, a revisão e a análise do PDF](docs/images/pt-BR/job-to-pdf.gif)

```mermaid
flowchart LR
    A[Anúncio da vaga] --> B[Candidatura<br/>descrição, etapas, próxima ação]
    B --> C[Rascunho do currículo<br/>fatos do seu perfil]
    C --> D{Você revisa<br/>e aprova}
    D -->|ajustar| C
    D --> E[PDF<br/>texto relido e conferido]
    E --> F[Cobertura por requisito<br/>sem nota geral]
```

Você pode fazer tudo pelo app, ou pedir a um agente de IA que faça o preparo:

> **Você:** No Apply Nook, cadastre a vaga abaixo e monte um currículo para ela. *(cola o anúncio)*
>
> **Agente:** Cadastrei com as 4 etapas do processo e os benefícios informados. Montei a versão 1 com a sua experiência e formação confirmadas. Dois requisitos não têm evidência no perfil: Kubernetes e alemão fluente. Você já trabalhou com algum deles?
>
> **Você:** *(revisa o rascunho no app e aprova)*

O agente prepara; **aprovar um currículo e salvar o PDF são sempre feitos no app, por você.**

## O que dá para fazer

| Acompanhe cada candidatura | O processo inteiro à vista |
|---|---|
| ![Candidaturas ordenadas pela próxima ação (tema claro)](docs/images/pt-BR/applications-light.png) | ![Uma candidatura: anúncio, etapas e detalhes](docs/images/pt-BR/application.png) |

- Situação, etapas do processo, próxima ação com prazo, histórico de retornos e notas privadas.
- O anúncio fica guardado (em Markdown) mesmo depois que o link expira.

| Monte o currículo para a vaga | Revise antes de gerar |
|---|---|
| ![Escolha de fatos do perfil vendo os requisitos da vaga](docs/images/pt-BR/builder.png) | ![Revisão com o que mudou, lacunas e pontos fortes](docs/images/pt-BR/review.png) |

- Escolha e ordene experiências, projetos, competências e formação; ajuste o texto sem mudar o perfil.
- **Lacunas** e **pontos fortes** daquela vaga antes de aprovar. Competência que só aparece numa lista conta como parcial.

| Confira o PDF | Um perfil, vários currículos |
|---|---|
| ![Legibilidade do PDF e cobertura requisito a requisito](docs/images/pt-BR/analysis.png) | ![Perfil profissional](docs/images/pt-BR/profile.png) |

- O PDF tem uma coluna e o texto é relido para confirmar que a triagem automática consegue ler.
- A cobertura aparece requisito a requisito, com o trecho encontrado. Sem "nota de ATS" inventada.

| Conecte o seu agente de IA | Pedidos prontos |
|---|---|
| ![Serviço MCP, conexões e permissões](docs/images/pt-BR/agent.png) | ![Escolha de uma dica e cópia do prompt](docs/images/pt-BR/tips.gif) |

- Funciona com Claude Desktop, Claude Code e Codex por um serviço [MCP](https://modelcontextprotocol.io) local, instalado em um clique.
- Cada conexão tem as próprias permissões, que você muda ou revoga quando quiser.

## Seus dados

- Tudo fica em um arquivo de banco de dados no seu computador, com cópia e restauração pelo app.
- O app faz uma única conexão por conta própria: consulta no GitHub se há versão nova, e dá para desligar.
- **Se você conectar um agente de IA**, o que ele tiver permissão de ler pode ser processado pelo fornecedor desse agente. Ele nunca recebe seus dados de contato, notas privadas, o PDF nem onde você o salvou.

## Instalar

Baixe em [Releases](https://github.com/GustavoCarisRezende/apply-nook/releases):

| Sistema | Arquivo | Observações |
|---|---|---|
| Linux x64 | `ApplyNook-<versão>-x86_64.AppImage` | Dê permissão de execução e abra. Ele cria o próprio atalho com o ícone. |
| Windows x64 | `ApplyNook-<versão>-x64-setup.exe` | Instalação por usuário, sem administrador. O instalador não é assinado, então o SmartScreen pode avisar. |

> **Versão inicial.** O desenvolvimento e os testes são feitos no Linux. O Windows é compilado e testado pelo CI, mas ainda não foi experimentado à mão. Se ainda não houver release, [compile a partir do código](docs/pt-BR/DEVELOPMENT.md).

Para conhecer com dados de exemplo, sem gravar nada:

```bash
# instalado no Linux
./ApplyNook-<version>-x86_64.AppImage --memory --demo
# a partir do código
app/scripts/dev.sh run --memory --demo
```

```powershell
# instalado no Windows (PowerShell)
& "$env:LOCALAPPDATA\Programs\Apply Nook\apply-nook.exe" --memory --demo
```

A interface existe em português e inglês, nos temas escuro e claro. *As capturas usam dados fictícios.*

## Documentação

- [Guia de uso](docs/pt-BR/USER_GUIDE.md) · [Como funciona: regras e decisões](docs/pt-BR/HOW_IT_WORKS.md) · [Agentes de IA e MCP](docs/pt-BR/MCP.md)
- [Desenvolvimento e arquitetura](docs/pt-BR/DEVELOPMENT.md) · [Lançamento](docs/pt-BR/RELEASING.md) · [Como contribuir](CONTRIBUTING.md)
- [Índice da documentação](docs/README.md) · [Registro de design](docs/planning/README.md)

## Para agentes de IA que contribuem com o repositório

Comece pelo [AGENTS.md](AGENTS.md).

## Licença

[Apache-2.0](LICENSE). Feito com [Slint](https://slint.dev). Os PDFs são gerados com [Typst](https://typst.app).
