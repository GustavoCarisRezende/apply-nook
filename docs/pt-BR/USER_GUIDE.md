# Guia de uso

[English](../en-US/USER_GUIDE.md) · [Índice](README.md)

## Primeiro uso

Na primeira abertura, uma apresentação curta oferece instalar o serviço MCP local e conectar um agente de IA. Dá para pular e fazer depois em **Agente e MCP**: tudo no app funciona sem agente.

## Do anúncio ao PDF

1. **Cadastre a vaga.** Use o **Cadastro rápido** no Início (cargo e empresa bastam) ou peça ao agente com o texto do anúncio. **Já enviei o currículo** registra uma candidatura que já está em andamento.
2. **Guarde o anúncio.** Cole a descrição na candidatura. Ela fica disponível mesmo depois que o link expira, e é com ela que o currículo é comparado.
3. **Preencha o perfil** uma vez: experiências, formação, projetos, competências e o resto. Ligue cada competência à experiência ou ao projeto que a mostra.
4. **Monte o currículo.** Na candidatura, **Criar currículo para esta vaga**. Escolha e ordene os itens; o painel mostra quais requisitos a seleção cobre e quais são lacunas. Depois, **Salvar rascunho**.
5. **Revise e aprove.** A revisão mostra o que mudou desde a versão anterior, as lacunas, os pontos fortes e a vaga. **Aprovar versão** quando estiver satisfeito.
6. **Gere e analise.** O app gera o PDF, relê o texto e informa a legibilidade e a cobertura por requisito.
7. **Baixe** o PDF para a pasta que quiser e registre como e quando enviou.

## Telas

| Tela | Para que serve |
|---|---|
| **Início** | Ações vencidas, o que é para hoje e para os próximos 7 dias, envios a documentar, gráficos e cadastro rápido |
| **Notificações** | O que os agentes pediram e os resultados dos PDFs pedidos por eles. Nada muda até você decidir ali. |
| **Candidaturas** | Todas as candidaturas ativas, por situação ou por próxima ação |
| **Candidatura** | Aba **Vaga**: descrição, etapas do processo, detalhes. Aba **Currículo e histórico**: versões, envios, notas, histórico |
| **Perfil profissional** | Os fatos com que os currículos são montados, em abas |
| **Arquivadas** | Candidaturas fora da lista, com o histórico |
| **Dicas de uso** | Pedidos prontos para copiar no seu agente |
| **Agente e MCP** | O serviço local, as conexões, as permissões e a fila de gerações |
| **Configurações** | Idioma, tema, atualizações e cópia e restauração |

## Candidaturas

- Situação: **Salva → Em preparação → Enviada → Em processo → Oferta → Encerrada** (com motivo).
- As **etapas do processo** são uma lista própria de cada vaga, concluídas em ordem e mostradas como X/Y.
- A **próxima ação** com data é o que leva uma candidatura ao Início.
- Editar a descrição mantém as versões anteriores no banco, mas nenhuma tela as mostra ainda.
- **Arquivar** esconde e preserva o histórico; **Recuperar** traz de volta. Excluir pede confirmação e remove os dados; os PDFs salvos continuam onde você os salvou.
- O primeiro PDF apto para download de uma candidatura ativa registra um **envio presumido** e a move para *Enviada*. Confirme os detalhes ou descarte.

## Escrever textos

Descrições de vaga, atividades e descrições de projeto aceitam um markdown reduzido: `**negrito**`, `*itálico*`, `- ` para item de lista e `1. ` para lista numerada, com as abas **Editar** e **Prévia**.

Uma linha só é item de lista quando começa com `- ` (ou `1. `). Negrito e itálico aparecem no app; o PDF sai com as palavras sem eles.

## Seus dados

- Linux: `~/.local/share/apply-nook/`. Windows: `%APPDATA%\apply-nook\`. A variável `APPLY_NOOK_DATA_DIR` troca a pasta.
- **Configurações → Backup e restauração** grava um arquivo com tudo e restaura depois de conferir. Guarde uma cópia fora do computador.
- Se o app não conseguir abrir os dados (arquivo danificado ou gravado por uma versão mais nova), ele diz o motivo e onde o arquivo está.
- **Configurações → Backup e restauração → Restaurar padrão de fábrica** apaga todos os dados deste computador e abre as boas-vindas de novo; pode fazer uma cópia antes. Os PDFs que você salvou permanecem.
- Uma versão nova do app pode atualizar o banco, e então as versões antigas não o abrem mais. Faça um backup antes de atualizar.
- Para experimentar sem tocar nos seus dados, abra o app com `--memory --demo`. Nesse modo o serviço MCP do computador não é alterado.
  - Linux: `./ApplyNook-<versão>-x86_64.AppImage --memory --demo`
  - Windows (PowerShell): `& "$env:LOCALAPPDATA\Programs\Apply Nook\apply-nook.exe" --memory --demo`
  - A partir do código: `app/scripts/dev.sh run --memory --demo`

## Atualizações

Ao abrir, o app instalado consulta no GitHub se há versão nova e, havendo, mostra um aviso com o link da página de download. Nada é baixado nem instalado. Dá para desligar em **Configurações**.
