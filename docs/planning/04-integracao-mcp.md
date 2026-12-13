# Integração MCP

O MCP é o fluxo principal para a pessoa pedir ao agente escolhido que use operações do Apply Nook. Os registros do aplicativo ficam na instalação local. Se o cliente de IA enviar conteúdo a um provedor remoto, os dados devolvidos pela integração podem ser processados fora do dispositivo. A interface deve explicar esse fluxo ao habilitar o acesso.

## Primeira configuração

No primeiro uso, o aplicativo apresenta o MCP e a opção **Instalar serviço MCP**. Um clique instala e inicia o componente local separado. A pessoa pode escolher **Agora não** e usar a interface para montar, revisar e baixar currículos. Na configuração, a pessoa pode consultar o estado, tentar novamente e desativar o serviço. Desativar cancela as gerações pendentes ou em execução.

Os clientes prioritários são Claude Desktop, Claude Code e Codex em execução local. Após instalar o serviço, a interface apresenta os passos de conexão e teste para cada cliente. O Codex e o Claude Code têm configuração para comandos MCP locais. O Claude Desktop oferece um fluxo de extensões locais. [MCP no Codex](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) · [MCP no Claude Code](https://code.claude.com/docs/en/mcp) · [MCP local no Claude Desktop](https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop)

## Capacidades do MCP

Os nomes abaixo descrevem o contrato funcional do MCP. Os nomes de API e os esquemas dos campos serão definidos na implementação.

| Capacidade | Entrada principal | Resultado para o agente |
| --- | --- | --- |
| Consultar candidaturas | Filtros ou identificador | Registros permitidos, situação, descrição usada, referências de versão e o bloco de [fluxo por etapas](#fluxo-por-etapas) |
| Criar candidatura | Cargo, empresa e chave da solicitação. Descrição, URL, situação, envio anterior, **etapas do processo** e **benefícios** são opcionais. | Candidatura criada ou identificador da solicitação aguardando confirmação |
| Consultar solicitação de cadastro | Identificador de uma solicitação da conexão | Estado atual e resultado conforme as permissões de leitura |
| Propor resolução de cadastro | Identificador da solicitação, ação sugerida, referência da revisão apresentada e chave da proposta | Proposta registrada para confirmação no desktop |
| Atualizar candidatura | Identificador, versão conhecida e mudanças (detalhes, inclusive a lista completa de benefícios; situação; descrição; etapas; retorno; próxima ação; envio informado) | Registro atualizado, evento no histórico ou conflito |
| Consultar fatos do perfil | Termos, filtros e finalidade | Fatos permitidos, identificadores, vínculos e dependências relevantes. A formação e todas as experiências voltam sempre (cada experiência indica se combina com os termos ou a vaga), para que nenhuma seja perdida por causa da busca. Um filtro explícito de tipo continua valendo. |
| Revisar o perfil | Candidatura opcional (a vaga orienta a revisão) e quantidade de tópicos (padrão 5, no máximo 8) | Completude do perfil e poucos tópicos para perguntar à pessoa, em ordem de prioridade: competências ligadas a uma experiência que nenhum item descreve, competências da vaga sem experiência ligada, competências da vaga que faltam no perfil, experiências com poucos itens e seções vazias. Tópicos que a pessoa já recusou não voltam. Não altera nada. |
| Sugerir itens para uma experiência | Experiência existente, de 1 a 5 itens com a redação da pessoa (até 300 caracteres cada), competências existentes que eles mostram e candidatura opcional | Proposta em Notificações; só entra no perfil se a pessoa confirmar |
| Sugerir projeto | Nome, contexto, período, descrição, competências existentes e candidatura opcional | Proposta em Notificações; competência nova passa antes pela sugestão de competência |
| Sugerir outros nomes | Competências existentes e os nomes propostos para cada uma | Proposta única em Notificações, aplicada só se a pessoa confirmar |
| Criar ou revisar rascunho | Candidatura, versão esperada para edição, itens do perfil e redação proposta. A versão da descrição é usada quando disponível. | Rascunho, referências de origem, lacunas e estado de revisão |
| Consultar revisão atual | Identificador da candidatura | Identificador da revisão, versão esperada e estado da aprovação quando disponíveis |
| Solicitar geração e análise do PDF | Identificador da revisão com aprovação válida, versão esperada e chave da solicitação | Identificador do pedido e estado inicial de processamento em segundo plano |
| Consultar geração | Identificador do pedido | Estado do pedido, inclusive cancelamento, e resultado da análise em segundo plano quando disponível |
| Aguardar o lote | Identificador da candidatura e tempo máximo de espera (até 50 s) | Estado do lote (resolvido, aberto ou nenhum) e o que a pessoa decidiu em cada item |
| Consultar análise | Identificador da geração e versão da descrição | Resultado da verificação de legibilidade e apontamentos por requisito, com classificação, ação sugerida e evidências permitidas |

O agente pode consultar, cadastrar e atualizar candidaturas conforme as permissões. **Candidatura completa a partir do anúncio:** sempre que tiver o texto da vaga, o agente registra o que ele afirma, sem inventar nada. Isso inclui as etapas do processo seletivo na ordem do anúncio (títulos curtos, detalhes na descrição da etapa, data só quando o anúncio a informa), os benefícios (um texto curto cada) e, quando constarem, local, modalidade, vínculo e faixa salarial. Em uma candidatura existente, o agente lê as etapas antes, envia as que faltam (uma etapa com o mesmo título é ignorada, então repetir a lista não duplica o processo) e envia a lista completa de benefícios, que substitui a anterior. A escrita autorizada inclui movimentações, retornos e envios anteriores informados pela pessoa. Arquivamento, recuperação, exclusão e alteração de fatos do perfil ocorrem na interface. A primeira geração apta de uma revisão atual segue as [regras de envio presumido](02-candidaturas-e-perfil.md#documentar-o-envio). O MCP pode sugerir correções ao perfil para a pessoa aplicar.

Rascunhos criados pela interface ou pelo agente seguem as mesmas regras de versão e aprovação. A pessoa aprova a revisão, pode cancelar o pedido e escolhe o destino do download pela interface. O serviço pode concluir o trabalho com o desktop fechado. O agente consulta o resultado disponível, e o desktop avalia o PDF recriado antes de oferecer o download.

A comparação de conteúdo exige que vaga e currículo estejam no mesmo idioma. O MCP informa divergências e preserva o idioma original dos trechos permitidos. O idioma de apresentação do relatório é independente.

## Fluxo por etapas

Decisão de 11 de dezembro de 2026. Cada candidatura tem uma **etapa do fluxo do agente**, calculada a cada chamada a partir dos dados salvos. Ela não é gravada, então não pode divergir do que a interface mostra. As respostas de candidatura, rascunho e geração trazem o bloco `workflow`, e o agente decide o próximo passo por ele, e não escolhendo entre todas as capacidades.

| Etapa | Código | Como é identificada | Quem age | Capacidades da etapa | Passa para a próxima quando |
| --- | --- | --- | --- | --- | --- |
| 1. Registrar a vaga | `register` | Não há candidatura para a vaga, ou a solicitação de cadastro está pendente | Agente. A pessoa decide só se houver possível duplicata ou a conexão não puder ler. | Consultar candidaturas, criar candidatura, consultar e propor resolução de cadastro, atualizar candidatura | A candidatura existe |
| 2. Preparar o currículo | `prepare` | A candidatura existe e não tem versão de currículo | Agente | Consultar candidaturas, consultar fatos do perfil, sugerir ao perfil, criar rascunho | O rascunho foi salvo |
| 3. Aprovar | `approval` | A versão mais recente é um rascunho, ou uma edição retirou a aprovação | Pessoa | Consultar revisão atual. Revisar o rascunho só a pedido da pessoa. | A pessoa aprova no desktop |
| 4. Gerar e analisar | `pdf` | A revisão atual está aprovada e sua geração não existe, está pendente ou em execução, ou falhou | Agente e serviço | Solicitar geração, consultar geração, consultar análise | A análise da revisão está disponível |
| 5. Ajustar | `adjust` | A análise da revisão atual reprovou a legibilidade ou aponta requisitos com ação sugerida | Agente propõe, pessoa decide | Consultar análise e fatos do perfil, criar ou revisar rascunho | Uma nova versão é salva (volta à etapa 3) ou a pessoa decide seguir com o PDF atual |
| Concluída | `done` | A análise da revisão atual está disponível, sem reprovação e sem ação sugerida | Pessoa (salvar o PDF e documentar o envio) | Consultar | Uma edição cria nova versão (volta à etapa 3) |

A etapa só usa dados que o serviço já guarda: a solicitação de cadastro, a candidatura, o estado da versão mais recente e da atual, o pedido de geração e a análise. Por isso **alinhar o perfil não é uma etapa**: não há como saber se o agente consultou o perfil. As sugestões ao perfil acontecem durante a etapa 2 e não bloqueiam nada. Elas ficam pendentes para a pessoa e chegam junto com o rascunho (ver [Notificações](interface/05-notificacoes.md#pacote-da-candidatura)).

Campos do bloco `workflow`:

| Campo | Conteúdo |
| --- | --- |
| `stage` | Código e número da etapa |
| `waiting_on` | `agent`, `person` ou `service`. Com `person` ou `service`, o agente não repete o pedido e só informa. |
| `next_step` | A capacidade recomendada e o motivo, ou a ação que depende da pessoa, em texto curto |
| `registration_gaps` | Etapas 1 e 2: o que falta no registro (descrição, etapas do processo, benefícios, local, modalidade, vínculo, faixa salarial). É uma dica. O agente só preenche o que o anúncio afirma. |
| `pending_for_person` | Quantidade do que espera a pessoa nesta candidatura: cadastro, sugestões ao perfil, rascunho e avisos de PDF. Serve para o agente dizer numa frase o que fazer no desktop. |

Regras:

- **Não bloqueia.** Consultas funcionam em qualquer etapa. As escritas mantêm os portões que já existem: permissão, versão esperada e aprovação. Uma capacidade fora da etapa funciona, e a resposta traz o bloco atualizado e a orientação `out_of_stage`. Chamar a geração na etapa 2, por exemplo, continua falhando por falta de aprovação.
- **Atualizar candidatura segue direto.** Movimentações, etapas do processo, retornos e envios informados são gravados na hora e aparecem no histórico com o nome do agente. Vale em qualquer etapa e não gera a orientação `out_of_stage`. A etapa do fluxo não muda por isso. Só criar ou revisar rascunho fora das etapas 2, 3 e 5 devolve essa orientação.
- **Sem Ler candidaturas**, o bloco traz só o que a própria operação da conexão já revelaria: o estado da solicitação de cadastro, a etapa e `waiting_on`. Não inclui `registration_gaps`, e `pending_for_person` traz só o total.
- **Em cada etapa**, as regras de conteúdo continuam as mesmas: registrar só o que o anúncio afirma, referenciar a origem de cada fato, manter as lacunas visíveis e nunca declarar uma competência sem confirmação no perfil.

Em aberto:

- Se mudanças de situação e de etapas do processo feitas pelo agente devem pedir confirmação no desktop, em vez de seguir direto como hoje.
- Se, com a experiência de uso, as capacidades fora da etapa devem passar a ser recusadas em vez de só orientadas.

## Lote de pedidos

Decisão de 11 de dezembro de 2026. O rascunho e as sugestões ao perfil que um agente envia para uma candidatura formam um **lote**. O agente não precisa informar identificador: o serviço atribui o lote ao primeiro pedido e junta nele os seguintes, desde que o lote ainda tenha algum pedido pendente. Quando todos os pedidos do lote estão respondidos (confirmados, recusados, aprovados ou descartados), o lote fica **resolvido**. Responder um item isolado não dispara nada, então o agente não revisa a candidatura a cada aprovação.

O MCP não deixa o serviço iniciar uma conversa: quem pergunta é o agente. Por isso o aviso tem dois caminhos, que funcionam em qualquer cliente:

- **No bloco `workflow`** (sinal passivo): `batch` traz o estado, os itens e o que a pessoa decidiu em cada um, enquanto o lote está aberto ou resolvido e ainda não visto. Com o lote resolvido, `next_step` manda revisar a candidatura (consultar o perfil de novo, revisar o rascunho se os fatos confirmados fecham lacunas) e `waiting_on` passa a ser o agente. Se o rascunho ainda espera aprovação, o agente continua esperando.
- **Aguardar o lote** (espera no mesmo turno): a capacidade espera até a pessoa responder tudo e devolve o resultado na hora. Cada chamada espera no máximo 50 s, porque os clientes cortam chamadas longas, e o agente pode chamar de novo no máximo três vezes antes de avisar a pessoa e parar. Devolver **resolvido** marca o resultado como visto.

O resultado também é marcado como visto quando o agente salva um novo rascunho, que é a revisão. Um pedido novo depois disso abre outro lote. Pedidos de cadastro e avisos de PDF não entram em lotes. O agente só vê os lotes da própria conexão, e só com **Ler candidaturas**.

Ponto em aberto: se o lote deve fechar só depois de alguns minutos sem novos pedidos, para o caso de a pessoa responder antes de o agente terminar de enviar.

## Revisão do perfil e entrevista

Decisão de 11 de dezembro de 2026. O agente ajuda a completar o perfil, que é o que mais melhora as candidaturas: um currículo só diz o que o perfil sabe, e o agente não pode inventar fatos. Três capacidades sustentam isso: **Revisar o perfil**, **Sugerir itens para uma experiência** e **Sugerir projeto** (ver [capacidades](#capacidades-do-mcp)).

- **Quando entrevistar.** Na etapa de preparação, só quando o perfil estiver raso onde a vaga pede. Sem nada ligado à vaga, o agente oferece a revisão uma vez, no fim, e uma resposta negativa encerra o assunto.
- **Quanto.** A revisão devolve poucos tópicos (padrão 5, no máximo 8), os ligados à vaga primeiro. O agente conta o que encontrou numa mensagem e pergunta sobre no máximo três tópicos por vez, uma pergunta de cada vez. Tópico pulado ou recusado não volta.
- **O que escrever.** Só o que a pessoa disse, com as palavras dela. Nada de números, tecnologias ou resultados inventados. O agente mostra a redação no chat e só sugere depois do OK.
- **Como chega à pessoa.** Cada proposta é uma notificação com **Confirmar** e **Recusar**. Com a candidatura informada, ela entra no mesmo lote e no mesmo pacote do rascunho; sem ela, vira um cartão avulso. Confirmar itens de uma experiência que um currículo aprovado usa retira essa aprovação, como qualquer edição de um fato usado, e o cartão avisa.
- **Competências novas** passam antes pela sugestão de competência. Itens e projetos só se ligam a competências que já existem no perfil.
- **Formação.** A consulta do perfil devolve sempre a formação e todas as experiências, e o rascunho deve incluir toda a formação, a superior na área primeiro, mesmo sem competência da vaga ligada a ela. A resposta do rascunho lista em `omitted` o que ficou de fora.

## Descrição formatada

- O agente envia a descrição da vaga em [markdown](03-curriculos-e-ats.md#texto-formatado), sem mudar as palavras.
- `description.format` vem como `plain` quando ninguém formatou o texto, e `registration_gaps` inclui `description_format`. O agente formata com `update_application` e avisa a pessoa.
- A resposta diz se as aprovações foram mantidas (`formatting_kept_approvals`) ou retiradas (`description_changed`).
- Nas atividades sugeridas e nos textos ajustados de rascunho, o agente começa com `- ` as linhas que são itens de lista.

## Pendente

| Item | Situação |
| --- | --- |
| Análise de ATS já no rascunho | Depois da primeira versão. Rodar a análise por requisito sobre o rascunho e devolvê-la na resposta de salvar, sem nota global, para o agente corrigir antes da aprovação. |
| Mudanças feitas pelo agente | Decidir se mudanças de situação e de etapas do processo devem pedir confirmação no desktop. |
| Ferramentas fora da etapa | Decidir se passam a ser recusadas em vez de só orientadas. |
| Fechamento do lote | Decidir se o lote fecha só depois de alguns minutos sem novos pedidos. |

## Cadastro e repetição de operações

- O MCP aceita cadastro rápido e rascunho sem descrição. O serviço pode gerar o PDF e analisar a legibilidade nesse caso. A cobertura da vaga fica indisponível até cadastrar a descrição e aprovar a revisão correspondente.
- Para um envio anterior, receber a confirmação **Já enviei o currículo** e guardar os detalhes conhecidos.
- Com **Editar candidaturas** e **Ler candidaturas**, criar diretamente quando não houver possível duplicata. Quando houver coincidência, manter a solicitação pendente e mostrar os registros e campos permitidos. O agente pode propor usar um registro existente, criar uma vaga distinta ou cancelar. A pessoa confirma a decisão no desktop.
- Com **Editar candidaturas** sem **Ler candidaturas**, todos os cadastros do MCP aguardam confirmação no desktop. O MCP retorna o mesmo estado inicial, tenha ou não encontrado uma coincidência. Se a pessoa escolher usar um registro ou criar outro, o MCP retorna **Resolvida**. A resposta só inclui registros, identificadores de candidatura e detalhes do desfecho quando a conexão puder lê-los. A pessoa pode cancelar no desktop, e o MCP retorna **Cancelada**.
- A confirmação gravada pelo desktop se vincula à solicitação, à escolha e aos dados apresentados. Uma declaração de confirmação enviada pelo agente deixa a solicitação pendente. Antes de aplicar a escolha, revalidar **Editar candidaturas** e os dados apresentados. Se os dados mudarem, reapresentar a escolha no desktop. A revogação da escrita cancela as solicitações de cadastro pendentes no mesmo momento. Uma nova concessão preserva o cancelamento. Alterações em uma candidatura existente passam pelo fluxo de atualização. Ao criar uma vaga distinta, usar os dados do pedido original.
- A chave da criação identifica a solicitação. Repetir a criação com o mesmo conteúdo ou consultar seu identificador recupera o estado atual nos escopos vigentes. A proposta pode ser repetida com sua própria chave e a mesma ação. Reutilizar uma chave com conteúdo diferente retorna conflito. Depois de resolver a solicitação, as repetições devolvem apenas o resultado permitido. Nas edições, comparar a versão esperada com a versão atual antes de alterar o registro.
- Uma conexão sem leitura recebe o estado da própria solicitação. Depois de resolvê-la, a pessoa pode continuar no registro aberto pelo desktop ou conceder **Ler candidaturas** e consultar novamente a solicitação para obter a candidatura vinculada.

## Da aprovação à geração

- Depois da aprovação no desktop, **Consultar revisão atual** fornece ao agente com **Ler candidaturas** o identificador da revisão aprovada e a versão esperada. Para uma conexão com **Gerar PDF** e **Editar candidaturas** sem leitura, a pessoa pode copiar na interface a referência dessa revisão e informá-la ao agente. Em ambos os casos, validar vínculo, atualidade e aprovação no pedido de geração.
- A chave de geração pertence à conexão, à operação e ao conteúdo original do pedido. Validar a identidade da conexão e consultar essa chave antes de avaliar a aprovação para uma nova geração. Repetir a mesma solicitação devolve o estado permitido do pedido original, inclusive após edição, cancelamento, perda da resposta ou revogação seguida de nova concessão. Aplicar as permissões de consulta vigentes. Uma chave reutilizada com dados diferentes retorna conflito. Uma chave nova exige aprovação atual e as permissões de geração e edição.

## Acesso e registro

A pessoa autoriza cada conexão para um perfil local ao escolher **Conectar** no desktop. **Uma conexão nova nasce com as cinco permissões concedidas** (decisão de 11 de dezembro de 2026, que substitui "começa sem escopos"), e a pessoa pode desmarcar qualquer uma, na hora ou depois. A concessão é sempre feita pelo desktop: o agente nunca concede nem amplia as próprias permissões. O aviso de que o que o agente lê pode ser processado fora do dispositivo aparece no painel de **Conectar**, antes de a conexão existir, e é o momento de consentimento. Conexões já existentes mantêm os escopos que têm. Reconectar depois de revogar ou de restaurar uma cópia cria a conexão com as cinco permissões. O adaptador usa uma credencial revogável vinculada à conexão. Os escopos se aplicam aos registros do perfil vinculado. Rascunhos, revisões, gerações e relatórios seguem o vínculo com a candidatura e o perfil de origem, inclusive quando consultados por identificadores opacos. O nome declarado pelo cliente serve para apresentação. Conferir o vínculo e os escopos vigentes a cada chamada.

| Operação | Permissão |
| --- | --- |
| Consultar candidaturas, descrições e referências da revisão atual | **Ler candidaturas** |
| Criar, atualizar ou consultar o estado da própria solicitação de cadastro e registrar movimentação ou envio anterior | **Editar candidaturas**. Para ler campos da candidatura na resposta, exigir **Ler candidaturas**. |
| Propor resolução de cadastro | **Editar candidaturas** e **Ler candidaturas**. A confirmação da decisão ocorre no desktop. |
| Consultar fatos confirmados do perfil | **Ler perfil** |
| Criar ou revisar rascunho | **Preparar currículos**. Para devolver conteúdo já salvo e evidências de origem, aplicar os escopos de leitura correspondentes. |
| Solicitar geração e análise de um PDF aprovado | **Gerar PDF** e **Editar candidaturas**, inclusive quando a etapa atual deve ser preservada |
| Consultar estado básico da geração | **Gerar PDF** para pedidos da própria conexão. Para consultar gerações da interface ou de outra conexão do mesmo perfil, exigir também **Ler candidaturas**. |
| Consultar apontamentos de conteúdo do relatório | **Gerar PDF**, **Ler candidaturas** e **Ler perfil**, com filtragem dos campos protegidos. Com acesso apenas ao estado básico, devolver o estado técnico da geração e da análise. |

O pedido registra a conexão autorizada. O serviço valida **Gerar PDF** e **Editar candidaturas** ao iniciar o trabalho e na transação de publicação. Revogar uma permissão necessária grava **Cancelado** para os pedidos pendentes ou em execução daquela conexão na mesma transação da revogação. Uma nova concessão mantém o estado terminal dos pedidos antigos. Tentativas retomadas ou em curso descartam os bytes se encontrarem o pedido cancelado. Alterações já publicadas permanecem no histórico. Aprovar uma revisão e salvar um PDF no disco são ações da pessoa na interface.

| Escopo ou combinação | Dados e ações |
| --- | --- |
| **Ler candidaturas** | Ler referências e versões, cargo, empresa, URL, descrição, etapa, datas, retornos e próximas ações permitidas. Consultar identificador, versão esperada e estado da aprovação da revisão atual. |
| **Editar candidaturas** | Enviar cargo, empresa, anúncio, URL, situação, dados do processo e informações conhecidas sobre um envio. Sem leitura, receber o estado e a referência da própria operação. |
| **Ler perfil** | Ler os fatos profissionais confirmados, como cargo, empresa, período, formação, projetos, competências e vínculos de evidência. |
| **Preparar currículos** | Selecionar fontes confirmadas e propor a redação e a ordem do rascunho. Retornar estado e referências da própria operação. Para devolver texto salvo e evidências profissionais do rascunho, exigir **Ler candidaturas** e **Ler perfil**. |
| **Gerar PDF** | Consultar estados técnicos e referências permitidas da geração. Com **Editar candidaturas**, solicitar geração local da revisão aprovada. Com **Ler candidaturas** e **Ler perfil**, consultar classificação, ação e trechos permitidos por requisito. |

Identificação pessoal do perfil, dados de contato, notas privadas, PDF completo e destino de download ficam na interface. No MVP, os escopos MCP preservam essa regra. Ela vale também para trechos da vaga, evidências do PDF, rascunhos, recomendações, respostas de conflito e diagnósticos. Quando um trecho misturar conteúdo permitido e protegido, filtrar os campos protegidos. Ocultar o trecho quando a filtragem for inconclusiva. Decisão de 13 de dezembro de 2026: nos textos da própria vaga (descrição, requisitos, etapas) a cidade da pessoa não é escondida e o trecho só é ocultado quando duas partes do nome aparecem juntas; nos textos sobre a pessoa, a cidade é substituída e o primeiro nome sozinho oculta o trecho, mas um sobrenome sozinho não. Números só contam como telefone quando têm formato de telefone, para não alterar anos, datas e salários. Uma escrita do agente que contenha `[protected]` é recusada, e candidaturas arquivadas não são alteradas por agentes. A geração local usa os dados aprovados no currículo. Em conflitos, retornar a versão atual apenas com os escopos de leitura correspondentes. Erros devolvem códigos e ações seguras. Logs técnicos registram operação, data, origem e identificadores operacionais.

Anúncios, anexos e retornos externos são fontes de dados da candidatura. As autorizações vêm da pessoa e das permissões da conexão.

## Instruções para o agente

Ler o bloco `workflow` de cada resposta e seguir a etapa indicada ([fluxo por etapas](#fluxo-por-etapas)). Quando `waiting_on` for a pessoa ou o serviço, informar numa frase o que falta (usando `pending_for_person`) e parar, sem repetir o pedido.

1. **Registrar a vaga.** Consultar a candidatura existente quando houver acesso, ou solicitar o cadastro com os dados recebidos. Quando houver confirmação pendente, apresentar a solicitação e encaminhar a pessoa ao desktop. Após resolver com acesso só de edição, indicar a continuação na interface ou a autorização de leitura para seguir pelo agente. Se a pessoa indicar que já enviou um currículo, incluir os detalhes informados. Com o texto da vaga, registrar também as etapas, os benefícios e os demais dados que ele afirma (ver `registration_gaps`).
2. **Preparar o currículo.** Ler os requisitos e buscar somente os fatos profissionais relevantes. Trazer também as tecnologias dependentes pertinentes que tenham confirmação no perfil. Por exemplo, sugerir Java quando a vaga pedir Spring Boot e houver base para incluir Java. Referenciar a origem de cada fato selecionado, pedir confirmação quando faltar evidência e manter as lacunas visíveis no rascunho. Reunir as sugestões ao perfil numa só rodada, com outros nomes de várias competências numa única chamada. Incluir sempre todas as formações do perfil, mesmo que nenhuma competência da vaga esteja ligada a elas (a graduação na área pesa para quem recruta e para os filtros), com a formação superior na área primeiro, e as experiências que cabem na vaga. A resposta do rascunho lista o que ficou de fora (`omitted`) para corrigir numa revisão só. Ser proativo sem exagero: quando o perfil estiver raso onde a vaga pede, revisar o perfil com a candidatura, contar numa mensagem o que encontrou e entrevistar a pessoa sobre no máximo três tópicos, uma pergunta por vez, começando pelos ligados à vaga. Escrever só o que a pessoa disser, mostrar a redação e obter o OK no chat antes de sugerir, e enviar sempre com a candidatura para entrar no mesmo lote. Tópico pulado não volta. Sem nada ligado à vaga, oferecer a revisão do perfil uma vez, no fim. Salvar o rascunho e informar que ele espera a aprovação.
3. **Aprovar.** Aguardar. Obter a revisão aprovada pela consulta ou pela referência que a pessoa copiou no desktop.
4. **Gerar e analisar.** Solicitar a geração em segundo plano e consultar o estado. Apresentar o resultado da análise disponível e indicar onde abrir a revisão. O PDF recriado passa por verificação antes do download.
5. **Ajustar.** Se a legibilidade tiver sido reprovada ou houver requisitos com ação sugerida, recomendar ajustes apoiados no relatório. Uma mudança gera outra versão e a aprovação anterior vale apenas para o conteúdo aprovado.

## Respostas que permitem retomar o fluxo

| Situação | O que a resposta informa |
| --- | --- |
| Dados ausentes | Campo necessário e quais operações continuam disponíveis |
| Duplicata possível com acesso | Registros e campos coincidentes que a conexão pode consultar |
| Cadastro aguardando confirmação no desktop | Identificador da própria solicitação, estado e instrução para revisar. A resposta inicial é igual com ou sem coincidência. |
| Versão em conflito | Estado do conflito e ação sugerida. Incluir a referência da revisão atual quando a conexão puder consultá-la. |
| Permissão ou revisão pendente | Ação específica que depende da pessoa |
| Evidência insuficiente | Fato ou requisito que precisa de confirmação |
| Idiomas divergentes | Idiomas da vaga e do currículo e ação necessária para comparar |
| Serviço indisponível | Estado do serviço e indicação de onde verificar a instalação ou tentar novamente |
| Análise em segundo plano inconclusiva | Estado, etapa da falha e referência da revisão. O desktop recria e verifica o PDF para decidir se permite salvar com aviso. |
| Legibilidade reprovada | Estado e orientação para corrigir e verificar a revisão. Evidências dependem das permissões de leitura. |
| Geração cancelada | Estado final do pedido. Uma nova geração exige uma nova solicitação válida. |
| Falha de geração do PDF | Etapa da falha, possibilidade de nova tentativa e referência ao conteúdo aprovado quando existir |
