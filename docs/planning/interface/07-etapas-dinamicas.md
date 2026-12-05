# Etapas dinâmicas da candidatura

## Decisão

Cada candidatura tem uma quantidade própria de etapas no processo seletivo. Uma vaga pode ter 3 etapas e outra, 5. A interface mostra o progresso como **X/Y**: X é a quantidade de etapas concluídas e Y, o total de etapas daquela candidatura.

Isso substitui o indicador de 5 barras fixas desenhado antes, que supunha a mesma quantidade de etapas para todas as candidaturas.

## Relação com a situação

As etapas não substituem as situações da especificação (**Salva → Em preparação → Enviada → Em processo → Oferta → Encerrada**). A situação diz em que ponto geral a candidatura está. As etapas detalham o processo daquela vaga.

| Situação | Exibição na coluna Situação |
| --- | --- |
| Salva, Em preparação, Enviada, Em processo | Nome da situação + etiqueta X/Y |
| Oferta com todas as etapas concluídas | Nome em verde e negrito + ícone de dinheiro verde, no lugar do X/Y |
| Oferta com etapas pendentes | Nome em verde e negrito + etiqueta X/Y |
| Encerrada | Nome com texto apagado + ícone de check, no lugar do X/Y |

Exemplos do protótipo: "Em processo 3/5", "Enviada 1/3", "Em preparação 0/4".

## Ordem obrigatória

As etapas são concluídas em sequência. As concluídas formam sempre um bloco contínuo no início da lista.

- Só a **etapa atual** (a primeira pendente) pode ser marcada como concluída.
- Só a **última etapa concluída** pode ser desmarcada. Exemplo: com as etapas 1, 2 e 3 concluídas, a etapa 2 não pode ser desmarcada enquanto a 3 estiver marcada.
- As demais caixas ficam desabilitadas, com a explicação "As etapas são concluídas em ordem. Para desmarcar uma etapa, desmarque antes as seguintes."
- Na lista de etapas do detalhe, só a área à direita de cada item (do rótulo "Atual" até a borda) marca ou desmarca a etapa. Clicar no título ou nas informações da etapa não muda o estado.

## Comentário ao concluir

Ao marcar uma etapa como concluída na tela, pela lista ou pelo botão **Marcar como concluída** da próxima ação, abre uma janela "Etapa concluída" perguntando se a pessoa quer deixar um comentário.

- A etapa já fica concluída quando a janela abre. O comentário é opcional.
- **Salvar comentário** grava o texto no campo Comentário da etapa. Se a etapa já tinha comentário, ele aparece preenchido para edição.
- **Agora não**, o botão de fechar, um clique fora ou a tecla Esc fecham a janela sem alterar o comentário.
- Desmarcar uma etapa não abre a janela.
- Concluir pelo painel **Gerenciar etapas** não abre a janela, porque o campo de comentário já está visível ali.
- A mesma regra vale para o MCP: um pedido do agente que quebre a ordem deve ser recusado com uma mensagem que explique o motivo.

## Gerenciar etapas

O botão **Gerenciar etapas**, no painel de etapas do detalhe, abre um painel lateral para editar as etapas da candidatura. As alterações só valem depois de **Salvar alterações**; **Cancelar**, o botão de fechar ou a tecla Esc descartam a edição.

No painel, as etapas aparecem recolhidas, mostrando número, título e um resumo (estado e data). Clicar em uma etapa a expande para mostrar os campos; clicar de novo a recolhe. Só uma etapa fica expandida por vez: abrir outra recolhe a anterior. Uma etapa recém-adicionada já abre expandida.

| Ação | Regra |
| --- | --- |
| Editar título e descrição | Permitido em qualquer etapa |
| Comentário | Anotações livres da pessoa sobre a etapa, em qualquer etapa. Aparecem também na lista de etapas do detalhe. |
| Marcar como concluída | Opção **Etapa concluída** dentro da etapa expandida, com a mesma [ordem obrigatória](#ordem-obrigatória) da tela: só a etapa atual pode ser marcada e só a última concluída pode ser desmarcada. Marcar preenche a data de conclusão com hoje. |
| Data e horário previstos | Editáveis nas etapas pendentes |
| Data de conclusão | Editável nas etapas concluídas, para corrigir registros |
| Reordenar | Setas para cima e para baixo nas etapas pendentes. Uma etapa pendente não pode passar para antes de uma concluída. Etapas concluídas não mudam de posição. |
| Adicionar etapa | Inclui uma etapa pendente no fim da lista |
| Remover | Só etapas pendentes. Etapas concluídas não podem ser removidas. |

Uma etapa salva sem título recebe o nome "Etapa sem título". Todas as alterações feitas no painel entram no histórico da candidatura.

## Impacto no modelo de dados

A candidatura passa a ter uma lista ordenada de etapas. Cada etapa precisa de:

| Campo | Uso |
| --- | --- |
| Identificador estável | Referenciar a etapa no histórico e pelo MCP |
| Título | Ex.: "Triagem", "Entrevista com RH", "Teste prático", "Entrevista técnica" |
| Descrição (opcional) | Formato, participantes, o que preparar |
| Comentário (opcional) | Anotações privadas da pessoa sobre a etapa |
| Ordem | Posição no processo |
| Concluída e data de conclusão | Calcular o X e registrar no histórico |
| Data e horário previstos (opcionais) | Alimentar a próxima ação e os filtros de prazo |

Regras propostas:

- Y é o total de etapas cadastradas na candidatura, e X o número de etapas marcadas como concluídas.
- Adicionar, remover ou reordenar etapas fica registrado no histórico de movimentações, como as mudanças de situação.
- Concluir uma etapa é um evento de atividade e conta no gráfico "Sua atividade" como **Etapas e retornos registrados**.
- O MCP precisa ler e atualizar etapas, dentro da permissão **Editar candidaturas** ([Integração MCP](../04-integracao-mcp.md)).

## Pontos em aberto

- **Origem das etapas.** A pessoa cadastra as etapas à mão, parte de um modelo padrão (ex.: Triagem → Entrevista → Teste → Proposta) ou o agente sugere as etapas a partir do anúncio?
- **Etapas antes do envio.** No protótipo, **Salva** e **Em preparação** aparecem com 0 concluídas. É preciso decidir se as etapas começam a contar só depois do envio ou se incluem preparação e envio.
- **Total desconhecido.** Muitas empresas não informam quantas etapas o processo terá. Falta definir como exibir isso, por exemplo "2/?" ou só "2 etapas".
- **Etapas e situação.** Concluir a primeira etapa deveria mover a candidatura automaticamente para **Em processo**, ou a situação continua sempre manual?
- **Encerrada antes do fim.** Uma candidatura recusada no meio do processo mostra o check igual a uma concluída. Pode ser útil diferenciar o motivo do encerramento (recusa, desistência, vaga cancelada, oferta aceita).
