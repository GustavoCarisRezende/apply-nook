# Notificações

Área única para os pedidos e as propostas dos agentes de IA. Abre pelo item **Notificações** do menu lateral, logo abaixo de Início.

## Decisão

Todo pedido de agente que depende de uma decisão da pessoa aparece só aqui, e não mais no meio das telas. O resultado das gerações de PDF pedidas por um agente também aparece aqui (decisão de 4 de dezembro de 2026), além de continuar na fila da tela [Agente e MCP](14-agente-e-mcp.md). Gerações pedidas pela própria interface não viram notificação.

| Onde aparecia | O que mudou |
| --- | --- |
| Início: aviso "Claude Desktop quer cadastrar uma vaga e aguarda sua confirmação" | Saiu do Início. O cadastro aguardando confirmação vira uma notificação. |
| Perfil, aba Competências: quadro de sugestões e contador na aba | Saíram do Perfil. Cada sugestão de competência ou de evidência vira uma notificação. |
| Montagem (aba Requisitos), Revisão (Lacunas) e Análise (apontamento) | Continuam avisando que existe uma sugestão do agente sobre o ponto, mas o link leva às Notificações: **Ver sugestão nas notificações** ou **Ver nas notificações**. |

As sugestões por regra local da Montagem de currículo **não** são notificações: elas são do piloto do app, não de um agente, e continuam na própria tela.

## Menu lateral

- O item **Notificações** mostra a quantidade de pedidos pendentes numa pílula branca com número escuro. Leitores de tela ouvem "Notificações, 6 pendentes". Avisos de geração de PDF contam até a pessoa marcar como vistos. Sem pendências, a pílula some.
- É a única exceção à regra de itens sem contador do [menu lateral](01-navegacao-e-tema.md#menu-lateral), porque cada pedido espera uma ação da pessoa.

## Estrutura da tela

- Cabeçalho: "Pedidos e propostas dos agentes de IA. Nada muda nos seus dados até você decidir aqui."
- Abas **Pendentes** e **Resolvidas**, com a quantidade.
- Filtro por tipo: **Todos**, **Cadastros**, **Perfil**, **Currículos** e **PDFs**, com a quantidade dentro da aba atual.
- Um cartão por notificação: ícone do agente (o do Claude para Claude Desktop e Claude Code, o da OpenAI para o Codex), tipo, nome do agente, quando chegou, título, explicação e as ações.

## Tipos de notificação

| Tipo | Exemplo | Conteúdo | Ações |
| --- | --- | --- | --- |
| Cadastro de vaga | Claude Desktop quer cadastrar Desenvolvedora Front-end Sênior · Rota Fintech | Lado a lado: **Pedido do agente** e **Registro parecido**. Quando o agente propôs uma resolução, ela aparece com o ícone de conector. | **Usar o registro existente**, **Criar outra vaga** e **Cancelar pedido** |
| Proposta para o perfil: nova competência | Desempenho web, demonstrada na Vela Pagamentos | Competência e onde foi demonstrada | **Confirmar** e **Recusar** |
| Proposta para o perfil: nova evidência | Testes automatizados no projeto Biblioteca de componentes acessíveis | Competência e o item que vira evidência | **Confirmar** e **Recusar** |
| Proposta para o perfil: itens de uma experiência | Novos itens para Desenvolvedor Backend · AGSI Sistemas | Os itens propostos (a redação da pessoa) e as competências que passam a ficar ligadas à experiência. Avisa que currículos aprovados que usam essa experiência voltam para revisão. | **Confirmar** e **Recusar** |
| Proposta para o perfil: novo projeto | Novo projeto: Painel de métricas | Contexto, descrição e competências ligadas | **Confirmar** e **Recusar** |
| Proposta para o perfil: outros nomes | Outros nomes para 3 competências | Cada competência com os nomes propostos, num cartão só | **Confirmar** e **Recusar** |
| Currículo | Rascunho da versão 1 da Lumi Saúde, criado pelo Claude Code | Quantos itens o agente usou e quantas lacunas apontou | **Revisar o rascunho**, que abre a Revisão, e **Descartar rascunho** |
| Geração de PDF: pronto | PDF da versão 1 da Quintal Tech, gerado em segundo plano | Resultado da legibilidade e o lembrete de que o app recria e confere o PDF antes de salvar | **Ver análise e baixar** e **Marcar como vista** |
| Geração de PDF: falha | Falha ao gerar a versão 2 da Atlas Varejo | Motivo da falha e que a versão continua aprovada | **Tentar gerar de novo**, que manda um novo pedido para a fila, e **Marcar como vista** |
| Geração de PDF: cancelada | Geração da Northwind Labs cancelada porque a permissão Gerar PDF foi retirada | Motivo do cancelamento | Aparece já em Resolvidas, com **Ver a fila** |

## Pacote da candidatura

Decisão de 11 de dezembro de 2026. Quando o agente prepara um currículo, o rascunho e as sugestões ao perfil feitas durante o preparo chegam num **só cartão**, e não em vários. Assim a pessoa vai ao desktop uma vez por candidatura, e não uma vez por sugestão.

- O cartão leva o nome da candidatura e do agente, por exemplo "Lumi Saúde · Claude Code".
- Primeiro, o rascunho (versão, quantos itens o agente usou, quantas lacunas) com **Revisar o rascunho**, que abre a Revisão, e **Descartar rascunho**. A aprovação continua só na Revisão.
- Depois, a lista de sugestões ao perfil (competências, evidências e outros nomes). Cada sugestão tem **Confirmar** e **Recusar**, e o cartão tem **Confirmar todas as sugestões** e **Recusar todas as sugestões**. Confirmar uma sugestão não depende de aprovar o rascunho.
- O pacote junta só o que o mesmo agente enviou para a mesma candidatura, e só enquanto o rascunho está pendente. O cartão conta como **um** pedido no menu lateral e no filtro **Currículos**.
- Quando o rascunho é aprovado ou descartado antes de todas as sugestões serem decididas, as que restam voltam a ser cartões próprios em **Perfil**.
- Sugestões feitas fora de um preparo, sem candidatura associada, ou por outro agente, continuam como cartões próprios, como na tabela acima. O cadastro de vaga também continua à parte, porque vem antes do rascunho.
- O pacote é o que o agente enxerga como **lote** ([Lote de pedidos](../04-integracao-mcp.md#lote-de-pedidos)): quando a pessoa responde tudo, o agente revisa a candidatura uma vez. A tela não muda por isso.
- As abas **Resolvidas** não agrupam: cada decisão aparece como cartão próprio.
- Para o agente, o que espera a pessoa nesta candidatura vem em `pending_for_person` ([fluxo por etapas](../04-integracao-mcp.md#fluxo-por-etapas)).

## Depois de decidir

- A notificação sai de Pendentes e vai para o topo de Resolvidas, com o resultado ("Você usou o registro existente.", "Recusada. O perfil não mudou.") e, quando faz sentido, um link: **Abrir a candidatura**, **Ver em Candidaturas** ou **Ver no perfil**.
- O contador do menu diminui.
- Cancelar um cadastro faz o agente receber o estado **Cancelada**, como na [integração MCP](../04-integracao-mcp.md#cadastro-e-repetição-de-operações).
- Lista vazia: "Nenhum pedido dos agentes esperando por você."

## Pontos em aberto

- Por quanto tempo as resolvidas ficam na lista.
- Se a pessoa pode desfazer uma decisão a partir de Resolvidas.
- Se há aviso do sistema operacional quando chega um pedido com o app em segundo plano.
- Se as sugestões do pacote também podem ser decididas dentro da Revisão, ao lado das lacunas, sem ir às Notificações. Isso mudaria a decisão de 4 de dezembro de 2026 de que tudo fica só aqui.
- Se o agente não informar a candidatura ao sugerir, a sugestão fica fora do pacote. As ferramentas de sugestão aceitam a candidatura de origem como campo opcional, que exige **Ler candidaturas**.
- A atualização automática da Revisão quando o agente grava um rascunho é outra mudança, ainda não desenhada (**pendente**; ver [Integração MCP](../04-integracao-mcp.md#pendente)).
