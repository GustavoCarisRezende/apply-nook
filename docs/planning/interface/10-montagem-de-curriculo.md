# Montagem de currículo

Tela da montagem manual descrita em [Currículos e análise ATS](../03-curriculos-e-ats.md#montagem-manual-a-partir-do-perfil). Abre pelo botão **Criar nova versão** no painel "Currículo para esta vaga" do detalhe da candidatura. O protótipo mostra a versão 3 do currículo da Rota Fintech.

A tela não altera o perfil. Ela escolhe itens do perfil, define a ordem e ajusta o texto só para esta versão. Cada item salvo mantém a referência ao item de origem do perfil.

## Estrutura

| Área | Conteúdo |
| --- | --- |
| Trilha e cabeçalho | Candidaturas / cargo da vaga / Nova versão do currículo. Título, empresa e número da versão. Ações **Cancelar**, que volta ao detalhe, e **Salvar rascunho**. |
| Base do currículo | Idioma do currículo, descrição usada (versão do anúncio, data e idioma da vaga) e link para atualizar o perfil antes de continuar |
| Sugestões pela vaga | Quadro do piloto de sugestões por regra local, com **Incluir sugestões** |
| Coluna principal | Contato, depois as seções do currículo na ordem escolhida: Experiências, Projetos, Competências, Formação e Idiomas |
| Coluna lateral (fixa ao rolar) | Duas abas: **Requisitos da vaga** e **Prévia** |

Em telas estreitas, a coluna lateral passa para baixo da principal e deixa de ficar fixa.

## Seleção e ordem

- **Contato** fica sempre no topo e não pode ser movido. Nome e título profissional sempre entram. E-mail, telefone, localização e cada link do perfil têm uma caixa de seleção. Um dado não informado no perfil aparece desabilitado, com "Não informado no perfil".
- Cada seção tem botões para subir e descer a seção inteira. A ordem das seções é a ordem do currículo.
- Em Experiências, Projetos, Formação e Idiomas, cada item tem uma caixa de seleção e botões para subir e descer dentro da seção. A seção mostra quantos itens estão selecionados.
- Competências são etiquetas que se marcam e desmarcam. As citadas na vaga aparecem primeiro e o currículo segue essa ordem. Enquanto não estão marcadas, elas ficam em destaque âmbar, com ícone de alvo. Ao serem marcadas, o destaque sai e a etiqueta fica igual às outras selecionadas. Veja o padrão [Etiqueta "na vaga"](02-padroes-de-design.md#etiqueta-na-vaga-seleção-de-competências).
- À direita da barra de busca, um botão **?** na cor do destaque mostra, ao passar o mouse ou receber foco, a dica: "As competências em destaque, com o ícone de alvo, são as citadas na descrição da vaga que ainda não estão no currículo. Ao marcar uma delas, o destaque sai."
- A seção Competências tem uma **barra de busca** acima das etiquetas:
  - Filtra pelo nome preferido e pelos outros nomes, sem diferenciar maiúsculas nem acentos. "jest" encontra Testes automatizados.
  - Abaixo do campo, uma linha informa quantas competências foram encontradas.
  - Segue a [busca ping-pong](02-padroes-de-design.md#busca-ping-pong): **Enter** marca a primeira competência encontrada que ainda não está no currículo. Um clique em uma etiqueta filtrada marca ou desmarca a competência. Nos dois casos, a busca é apagada e o foco volta para o campo, pronto para a próxima.
  - **Esc** apaga a busca. O botão de limpar apaga a busca e devolve o foco ao campo.
  - Sem resultado, a tela avisa "Nenhuma competência do perfil corresponde a…" e oferece **Cadastrar no perfil**. A montagem não cria competências, porque o currículo só usa fatos do perfil.
  - A busca só filtra o que aparece na tela. Competências marcadas e escondidas pelo filtro continuam no currículo e na prévia.
- Itens não selecionados continuam visíveis, com fundo neutro, para a pessoa poder incluí-los a qualquer momento.

## Ajuste do texto

- Experiências e projetos têm o botão de lápis **Ajustar o texto**, que abre o editor markdown (abas **Editar** e **Prévia**) com o texto do perfil: atividades e realizações (uma por linha; `- ` faz um item de lista) na experiência, e descrição e contribuição no projeto.
- Cargo, empresa e período, ou nome, contexto e ano, vêm do perfil e não podem ser editados aqui. O painel lembra de manter fatos e resultados ao reescrever, como pede a especificação.
- Um item com texto diferente do perfil mostra a etiqueta **Texto ajustado** e o link **Restaurar o texto do perfil**.
- Ajustar o texto não altera o perfil.

## Sugestões do piloto

- A regra do protótipo detecta as competências citadas na vaga que existem no perfil. Ela sugere essas competências e as experiências e projetos ligados a **pelo menos duas** delas.
- Cada item sugerido mostra o motivo: "Sugerido: a vaga cita React, Acessibilidade e Design systems, e este item está ligado a elas."
- As sugestões não são marcadas automaticamente. **Incluir sugestões** marca todas as pendentes de uma vez. Um item sugerido e ainda não incluído tem **Ignorar sugestão**, que tira o destaque sem marcar o item.
- O quadro informa quantas sugestões ainda não estão no currículo. Quando não sobra nenhuma, avisa que a pessoa pode selecionar qualquer outro item do perfil.
- **A confirmar:** o limite de duas competências em comum é uma escolha do protótipo e deve ser avaliado no piloto.

## Requisitos da vaga

A aba lista cada requisito e diferencial da descrição, com o trecho original entre aspas e a situação calculada a partir da seleção atual, em dois grupos: **Lacunas** (tudo o que não está inteiro na seleção, em amarelo) e **Pontos fortes**. A situação muda assim que a pessoa marca ou desmarca um item.

| Situação | Quando aparece | Ação |
| --- | --- | --- |
| Na seleção | Todas as competências do requisito estão em itens selecionados ou nas competências marcadas | Mostra onde está a evidência, por exemplo "Evidência em: Vela Pagamentos e Competências" |
| Em parte | Só parte das competências está na seleção, ou uma delas aparece apenas na lista de competências, sem experiência ou projeto que a descreva | Mostra o que está na seleção, o que está fora, o que não tem evidência no perfil ou o que só está na lista. **Incluir na seleção** marca o que falta. |
| Fora da seleção | O perfil tem a evidência, mas nenhum item selecionado a mostra | **Incluir na seleção** marca a competência e o primeiro item do perfil ligado a ela |
| Sem evidência no perfil | Nada no perfil sustenta o requisito | Lembra que o currículo não deve afirmar o que o perfil não confirma |
| Revisar por conta própria | O requisito está fora das regras de sugestão, como "Experiência com produtos financeiros" | Orienta a verificar se alguma experiência atende |

- O topo da aba resume quantos pontos da vaga têm evidência na seleção.
- Quando a falta é uma competência com sugestão do agente pendente, a aba oferece **Ver sugestão nas notificações**.
- Esta é uma prévia pela seleção. A aba avisa que a análise definitiva é feita no texto do PDF gerado. Os nomes das situações são diferentes das classificações do relatório ATS (Coberto, Parcial, Ausente no PDF, Depende de revisão) para não confundir as duas coisas.
- Só o ícone de "Na seleção" usa a cor de destaque. As outras situações são neutras: vermelho continua reservado para atrasos.

## Prévia

- Mostra o conteúdo selecionado na ordem atual, em uma coluna e em uma folha branca nos dois temas: nome, título, linha de contato e as seções com seus itens.
- Os títulos das seções seguem o idioma do currículo, por exemplo "Experiência" ou "Experience".
- A aparência final do documento é definida na geração do PDF.

## Idioma

- O idioma do currículo começa igual ao da vaga.
- Se a pessoa escolher outro idioma, um aviso explica que o rascunho pode ser salvo, mas a comparação com a vaga fica indisponível até os idiomas coincidirem. A legibilidade do PDF continua sendo verificada. É o estado "Idiomas diferentes na vaga e no currículo" da especificação.
- O aviso lembra de ajustar o texto dos itens para o novo idioma. A tela não traduz nada.

## Salvar rascunho

- Exige pelo menos uma experiência ou um projeto selecionado. Sem isso, mostra "Selecione pelo menos uma experiência ou um projeto." abaixo do botão.
- Ao salvar, uma janela confirma "Rascunho da versão 3 salvo", diz quantos itens foram salvos com a referência de origem e lembra que o rascunho precisa ser revisado e aprovado antes de gerar o PDF. As ações são **Continuar editando** e **Ir para a revisão**, que leva à [Revisão de currículo](11-revisao-de-curriculo.md).

## Descrição incompleta e idioma indeterminado

O protótipo tem o seletor **Simular a descrição da vaga** ("só no protótipo"), com três estados:

| Estado | O que muda |
| --- | --- |
| Completa | A tela normal |
| Sem descrição | "Descrição usada" mostra "Sem descrição cadastrada". Um aviso diz que dá para montar e salvar, que o PDF terá a legibilidade verificada, o que falta para comparar (o texto do anúncio com os requisitos) e oferece **Colar a descrição no detalhe da candidatura**. O quadro de sugestões e o destaque das competências da vaga somem, e a aba Requisitos da vaga explica que não há o que comparar. |
| Idioma indeterminado | "Idioma da vaga: não confirmado". O aviso explica que o texto é curto e mistura idiomas e pede a confirmação: **A vaga está em português** ou **A vaga está em inglês**. Até confirmar, sugestões e requisitos ficam indisponíveis. Confirmar um idioma diferente do currículo mostra o aviso de idiomas diferentes. |

## Pontos em aberto

- Se a nova versão começa do zero ou parte da seleção da versão anterior. O protótipo parte de uma seleção já iniciada para mostrar os estados.
- Se **Cancelar** pede confirmação quando há alterações não salvas.
- Se a pessoa pode remover itens individuais de uma experiência (uma atividade) sem reescrever o texto.
- Se trabalho voluntário e certificações entram como seções do currículo.
