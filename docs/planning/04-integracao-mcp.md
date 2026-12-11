# Integração MCP

O MCP é o fluxo principal para a pessoa pedir ao agente escolhido que use operações do Apply Nook. Os registros do aplicativo ficam na instalação local. Se o cliente de IA enviar conteúdo a um provedor remoto, os dados devolvidos pela integração podem ser processados fora do dispositivo. A interface deve explicar esse fluxo ao habilitar o acesso.

## Primeira configuração

No primeiro uso, o aplicativo apresenta o MCP e a opção **Instalar serviço MCP**. Um clique instala e inicia o componente local separado. A pessoa pode escolher **Agora não** e usar a interface para montar, revisar e baixar currículos. Na configuração, a pessoa pode consultar o estado, tentar novamente e desativar o serviço. Desativar cancela as gerações pendentes ou em execução.

Os clientes prioritários são Claude Desktop, Claude Code e Codex em execução local. Após instalar o serviço, a interface apresenta os passos de conexão e teste para cada cliente. O Codex e o Claude Code têm configuração para comandos MCP locais. O Claude Desktop oferece um fluxo de extensões locais. [MCP no Codex](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) · [MCP no Claude Code](https://code.claude.com/docs/en/mcp) · [MCP local no Claude Desktop](https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop)

## Capacidades do MCP

Os nomes abaixo descrevem o contrato funcional do MCP. Os nomes de API e os esquemas dos campos serão definidos na implementação.

| Capacidade | Entrada principal | Resultado para o agente |
| --- | --- | --- |
| Consultar candidaturas | Filtros ou identificador | Registros permitidos, situação, descrição usada e referências de versão |
| Criar candidatura | Cargo, empresa e chave da solicitação. Descrição, URL, situação, envio anterior, **etapas do processo** e **benefícios** são opcionais. | Candidatura criada ou identificador da solicitação aguardando confirmação |
| Consultar solicitação de cadastro | Identificador de uma solicitação da conexão | Estado atual e resultado conforme as permissões de leitura |
| Propor resolução de cadastro | Identificador da solicitação, ação sugerida, referência da revisão apresentada e chave da proposta | Proposta registrada para confirmação no desktop |
| Atualizar candidatura | Identificador, versão conhecida e mudanças (detalhes, inclusive a lista completa de benefícios; situação; descrição; etapas; retorno; próxima ação; envio informado) | Registro atualizado, evento no histórico ou conflito |
| Consultar fatos do perfil | Termos, filtros e finalidade | Fatos permitidos, identificadores, vínculos e dependências relevantes |
| Sugerir outros nomes | Competências existentes e os nomes propostos para cada uma | Proposta única em Notificações, aplicada só se a pessoa confirmar |
| Criar ou revisar rascunho | Candidatura, versão esperada para edição, itens do perfil e redação proposta. A versão da descrição é usada quando disponível. | Rascunho, referências de origem, lacunas e estado de revisão |
| Consultar revisão atual | Identificador da candidatura | Identificador da revisão, versão esperada e estado da aprovação quando disponíveis |
| Solicitar geração e análise do PDF | Identificador da revisão com aprovação válida, versão esperada e chave da solicitação | Identificador do pedido e estado inicial de processamento em segundo plano |
| Consultar geração | Identificador do pedido | Estado do pedido, inclusive cancelamento, e resultado da análise em segundo plano quando disponível |
| Consultar análise | Identificador da geração e versão da descrição | Resultado da verificação de legibilidade e apontamentos por requisito, com classificação, ação sugerida e evidências permitidas |

O agente pode consultar, cadastrar e atualizar candidaturas conforme as permissões. **Candidatura completa a partir do anúncio:** sempre que tiver o texto da vaga, o agente registra o que ele afirma, sem inventar nada. Isso inclui as etapas do processo seletivo na ordem do anúncio (títulos curtos, detalhes na descrição da etapa, data só quando o anúncio a informa), os benefícios (um texto curto cada) e, quando constarem, local, modalidade, vínculo e faixa salarial. Em uma candidatura existente, o agente lê as etapas antes, envia as que faltam (uma etapa com o mesmo título é ignorada, então repetir a lista não duplica o processo) e envia a lista completa de benefícios, que substitui a anterior. A escrita autorizada inclui movimentações, retornos e envios anteriores informados pela pessoa. Arquivamento, recuperação, exclusão e alteração de fatos do perfil ocorrem na interface. A primeira geração apta de uma revisão atual segue as [regras de envio presumido](02-candidaturas-e-perfil.md#documentar-o-envio). O MCP pode sugerir correções ao perfil para a pessoa aplicar.

Rascunhos criados pela interface ou pelo agente seguem as mesmas regras de versão e aprovação. A pessoa aprova a revisão, pode cancelar o pedido e escolhe o destino do download pela interface. O serviço pode concluir o trabalho com o desktop fechado. O agente consulta o resultado disponível, e o desktop avalia o PDF recriado antes de oferecer o download.

A comparação de conteúdo exige que vaga e currículo estejam no mesmo idioma. O MCP informa divergências e preserva o idioma original dos trechos permitidos. O idioma de apresentação do relatório é independente.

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

A pessoa autoriza cada conexão para um perfil local no desktop e seleciona os escopos. Uma conexão nova começa sem escopos concedidos. O adaptador usa uma credencial revogável vinculada à conexão. Os escopos se aplicam aos registros do perfil vinculado. Rascunhos, revisões, gerações e relatórios seguem o vínculo com a candidatura e o perfil de origem, inclusive quando consultados por identificadores opacos. O nome declarado pelo cliente serve para apresentação. Conferir o vínculo e os escopos vigentes a cada chamada.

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

Identificação pessoal do perfil, dados de contato, notas privadas, PDF completo e destino de download ficam na interface. No MVP, os escopos MCP preservam essa regra. Ela vale também para trechos da vaga, evidências do PDF, rascunhos, recomendações, respostas de conflito e diagnósticos. Quando um trecho misturar conteúdo permitido e protegido, filtrar os campos protegidos. Ocultar o trecho quando a filtragem for inconclusiva. A geração local usa os dados aprovados no currículo. Em conflitos, retornar a versão atual apenas com os escopos de leitura correspondentes. Erros devolvem códigos e ações seguras. Logs técnicos registram operação, data, origem e identificadores operacionais.

Anúncios, anexos e retornos externos são fontes de dados da candidatura. As autorizações vêm da pessoa e das permissões da conexão.

## Instruções para o agente

1. Consultar a candidatura existente quando houver acesso, ou solicitar o cadastro com os dados recebidos. Quando houver confirmação pendente, apresentar a solicitação e encaminhar a pessoa ao desktop. Após resolver com acesso só de edição, indicar a continuação na interface ou a autorização de leitura para seguir pelo agente. Se a pessoa indicar que já enviou um currículo, incluir os detalhes informados.
2. Ler os requisitos e buscar somente os fatos profissionais relevantes. Trazer também as tecnologias dependentes pertinentes que tenham confirmação no perfil. Por exemplo, sugerir Java quando a vaga pedir Spring Boot e houver base para incluir Java.
3. Referenciar a origem de cada fato selecionado. Pedir confirmação quando faltar evidência e manter as lacunas visíveis no rascunho.
4. Salvar o rascunho, apresentar as mudanças e aguardar a aprovação da pessoa. Obter a revisão aprovada pela consulta ou pela referência que a pessoa copiou no desktop. Solicitar a geração em segundo plano e consultar o estado. Apresentar o resultado da análise disponível e indicar onde abrir a revisão. O PDF recriado passa por verificação antes do download. Se a legibilidade tiver sido reprovada, orientar a correção.
5. Recomendar ajustes apoiados no relatório. Uma mudança gera outra versão e a aprovação anterior vale apenas para o conteúdo aprovado.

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
