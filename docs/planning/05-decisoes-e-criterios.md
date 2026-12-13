# Decisões e critérios de aceite

## Decisões confirmadas

| Decisão | Primeira versão |
| --- | --- |
| Papel do MCP | Fluxo principal para a pessoa gerir candidaturas e montar currículos com seu agente |
| Entrada da vaga | Colar a descrição e salvar o link quando disponíveis. Cargo e empresa bastam para o cadastro rápido pela interface ou pelo MCP. |
| Revisão do currículo | Revisar o rascunho antes de gerar o PDF |
| Pedido aprovado | Um pedido aceito termina com a revisão e a descrição aprovadas na solicitação, mesmo se as fontes mudarem. Quando a revisão se tornar histórica, a geração fica no histórico. Cancelamento, exclusão ou revogação de acesso são tratados separadamente. |
| Arquivo PDF | A análise apresentada no download identifica a geração e o hash do arquivo que será salvo. O PDF fica no destino escolhido pela pessoa. |
| Download após falha da análise | O desktop decide a liberação para os bytes a salvar. Análise inconclusiva permite baixar com aviso quando a revisão não exige verificação conclusiva. Perda relevante comprovada exige correção e verificação. |
| Uso sem agente | Gerenciar perfil e candidaturas, montar do zero, revisar e baixar currículos pela interface |
| Envio de currículo gerado | Para candidatura ativa, a primeira geração apta da revisão atual cria um envio presumido e avança de Salva ou Em preparação para Enviada. Um PDF bloqueado preserva a etapa e os envios existentes. |
| Envio anterior | A opção **Já enviei o currículo** no cadastro da vaga permite documentar um envio anterior. O agente pode fazer o mesmo cadastro pelo MCP. |
| Detalhes do envio | Guardar data, canal, nota e referência ao documento quando conhecidos. Para arquivos externos, registrar o nome informado pela pessoa. |
| Relatório ATS | Apontamentos por requisito com classificação, ação sugerida e evidência quando disponível e permitida, sem pontuação geral. |
| Idiomas da plataforma | Interface, mensagens e apresentação dos relatórios em português do Brasil (`pt-BR`) e inglês dos EUA (`en-US`) |
| Idiomas do comparador | Vaga e currículo no mesmo idioma, com pares em `pt-BR` ou em `en-US`. A interface pode estar em outro idioma. |
| Lançamento e clientes MCP | Primeira versão para Windows e Linux. Claude Desktop, Claude Code e Codex como clientes prioritários. |
| Serviço MCP | Instalação opcional em um clique a partir do primeiro uso. Um serviço local separado gera e analisa o PDF aprovado com o desktop fechado. |
| Autorização para gerar via MCP | O agente precisa das permissões Gerar PDF e Editar candidaturas. Revogar qualquer uma antes da publicação cancela o pedido. |
| Framework da interface | Interface nativa em Rust com Slint, no lugar de Tauri e WebView. Visual igual em Windows e Linux e memória abaixo da meta. O app não mostra o PDF gerado dentro da janela. [Motivos e prova de conceito](07-proposta-tecnica.md#interface-em-slint) |
| Testes multiplataforma | CI da interface Slint em Linux e Windows, com testes de interface sem janela e comparação de capturas de tela. Os testes de instalação do serviço e de distribuição cobrem os mesmos sistemas. |
| Tema da interface | Modo escuro como padrão e modo claro como opção, com azul-marinho como cor predominante. A escolha fica em Configurações e é salva na instalação. |
| Propostas dos agentes | Pedidos que dependem de decisão da pessoa e resultados de gerações pedidas por agentes ficam reunidos em Notificações. |
| Etapas do processo | Cada candidatura tem sua própria lista de etapas, concluídas em ordem, mostradas como X/Y. A situação continua sendo o ponto geral da candidatura. |
| Competências | Sem categoria. Cada competência tem nome preferido, outros nomes e vínculos com evidências. |
| Logo na primeira versão | O símbolo `a.` atual, em versão de ícone para a janela, a barra de tarefas, o atalho e o executável. O redesenho fica para depois. |
| Atualizações | O app consulta um JSON em uma branch de atualizações, avisa que há versão nova e abre a página de download. A pessoa pode desligar a consulta. Sem troca automática de binários na primeira versão. |
| Pacotes | AppImage para Linux e instalador `.exe` para Windows, gerados pelo CI a partir da tag. Versão `1.0.0`. |
| Ordem do fechamento | Telas no canvas, implementação, CI com Windows e lançamento, documentação (inglês e pt-BR) e auditoria em sessão sem contexto anterior. |
| Telas com muita informação | Candidatura e revisão em abas, com o principal na primeira. Descrição da vaga em markdown. |
| Lacunas e pontos fortes | Na revisão, os requisitos comprovados pelo currículo ficam em um bloco separado das lacunas, e o título das lacunas fica em amarelo. |
| Competências na tela do perfil | Abas **Com evidência** e **Sem evidência**, com a contagem de usos, ordenadas pela contagem. |
| Força da evidência | Competência citada só na lista de competências conta como **Parcial** na análise. |
| Marcas na primeira versão | Só os nomes dos clientes MCP, sem os ícones do Claude e da OpenAI, enquanto não houver autorização. |
| Itens de lista | Uma linha só é item de lista quando começa com `- `. O app não cria tópicos sozinho, na tela nem no PDF (decisão de 12 de dezembro de 2026). |
| Datas no PDF | Manter "ago 2022 – atual". A pesquisa de 12 de dezembro de 2026 não achou fonte neutra que mostre vantagem do formato numérico; o que importa é usar um só formato. |

## Decisões em aberto

| Decisão | Ponto a confirmar | Impacto |
| --- | --- | --- |
| Perfil e portabilidade | Confirmar o limite de um perfil por instalação e o alcance da transferência entre instalações. | Define continuidade de uso e recuperação de arquivos |
| Distribuição | Confirmar versões de Windows, distribuições Linux e arquiteturas | Define os alvos de validação |
| Superfícies locais do Codex | Confirmar quais superfícies do Codex entram nos testes de lançamento | Define os passos de conexão e a matriz de testes para o Codex |
| Interface | Pontos em aberto listados em cada documento de [Interface](interface/README.md) | Detalham comportamento e textos das telas |
| Atualização ao vivo da Revisão | Desenhar como a Revisão passa a mostrar sozinha o rascunho que o agente acabou de gravar (**pendente**). Ver [Pendente em Integração MCP](04-integracao-mcp.md#pendente). | O serviço MCP é outro processo, então o desktop precisa perceber a mudança |
| Logo do Apply Nook | Redesenhar a logo e o símbolo `a.` depois da primeira versão | Afeta ícone do app, instaladores, tela inicial e o sistema de design |
| CI/CD | Definir o cache dos binários do Skia e a matriz de testes | Define o tempo e o custo de cada compilação |

## Planejamento da montagem manual

| Etapa | Escopo | Esforço acumulado estimado |
| --- | --- | --- |
| Primeira versão | Editor manual por vaga que usa o perfil e reaproveita a revisão e a geração de PDF | 1–2 semanas |
| Piloto | Sugestões por regras locais para competências explícitas em vagas de tecnologia, com motivos e seleção manual | 3–6 semanas |
| Evolução condicionada ao piloto | Sugestões para mais profissões e requisitos implícitos | 8–14 semanas ou mais |

As estimativas são para uma pessoa desenvolvedora em tempo integral, com perfil, candidaturas, revisão e geração de PDF já funcionando.

Proposta de avaliação do piloto. Usar 30 cenários de vagas de tecnologia com perfis de teste e correspondências revisadas, metade em cada idioma. Comparar o editor manual com o editor assistido em cenários equivalentes, alternando a ordem dos fluxos. Registrar tempo de montagem, sugestões aceitas ou descartadas e correções. Antes de ampliar o piloto, buscar redução de pelo menos 20% no tempo mediano, pelo menos 85% das sugestões consideradas relevantes e apoiadas no perfil, e zero sugestões que afirmem fatos sem evidência no conjunto revisado.

## Cenários de aceite

| Cenário | Resultado esperado |
| --- | --- |
| Cadastrar uma oportunidade | A pessoa salva cargo, empresa e anúncio, encontra o registro por busca e lê o anúncio sem acessar o link original. |
| Acompanhar o processo | Uma resposta e uma entrevista aparecem no histórico e a próxima ação pendente aparece na lista de candidaturas. |
| Preservar a referência do envio | A pessoa documenta o envio do PDF A, atualiza o perfil e gera o PDF B. O envio documentado continua associado à versão A. |
| Registrar um envio anterior | Pela interface ou pelo MCP, o cadastro da vaga pode criar o registro do envio anterior e salvar os detalhes conhecidos. |
| Trabalhar sem agente | Sem instalar o serviço MCP, a pessoa cadastra a vaga, seleciona itens do perfil, salva o rascunho, revisa e baixa o PDF no local escolhido. |
| Trabalhar com agente | Um agente autorizado cadastra a vaga, recupera os fatos permitidos e cria um rascunho vinculado à descrição e às fontes do perfil. |
| Instalar o serviço no primeiro uso | Nas combinações verificadas de Windows e Linux, o app explica o MCP. Um clique instala e inicia o serviço separado e apresenta os passos de conexão do cliente compatível. |
| Gerar em segundo plano | Depois da aprovação no desktop, o agente recebe a referência da revisão pela consulta autorizada ou pela cópia fornecida pela pessoa. Com o desktop fechado, o serviço gera o PDF e o MCP retorna o resultado permitido. O desktop recria e verifica o arquivo antes de permitir o download. |
| Retomar um pedido após interrupção | Depois de reiniciar o serviço, o pedido pode ser concluído ou retomado de forma controlada. O histórico registra no máximo uma presunção por revisão elegível. |
| Validar a revisão | Uma primeira geração, manual ou pelo MCP, exige aprovação da revisão atual ao solicitar. Uma edição posterior pede nova aprovação para pedidos novos. |
| Sugerir conteúdo no piloto | A vaga pede Spring Boot e PostgreSQL e o perfil tem um projeto vinculado a ambas. A interface sugere o projeto com o trecho da vaga e a referência ao perfil. A pessoa decide se quer incluí-lo. |
| Montar currículo quando faltam correspondências | Sem descrição ou evidência no perfil, a pessoa pode continuar escolhendo itens manualmente. O piloto limita suas sugestões a correspondências sustentadas pelos dados disponíveis. |
| Marcar o envio na geração | Uma candidatura em preparação passa para Enviada ao concluir a primeira geração apta para download da revisão atual. O histórico identifica a revisão, a data da geração apta e os detalhes pendentes. A pessoa completa os detalhes depois. |
| Gerar de novo | Repetir a geração da mesma versão preserva o registro de envio. Uma candidatura já em entrevista continua em processo. |
| Baixar o PDF | O hash do PDF salvo no destino escolhido corresponde ao hash da geração apresentada no download. Permanecem na instalação a versão do conteúdo, os metadados e o relatório. |
| Baixar quando a análise estiver inconclusiva | Com o PDF gerado no desktop e sem exigência de verificação conclusiva, uma falha de processamento permite **Baixar PDF mesmo assim** com aviso. A análise permanece inconclusiva para os bytes salvos. |
| Distinguir falha de geração | Se a geração falhar e o arquivo estiver indisponível, a interface oferece uma nova tentativa de geração. |
| Cancelar o download | Cancelar a seleção de destino preserva a revisão, o relatório e o registro presumido quando houver. A pessoa pode corrigir o registro. |
| Corrigir envio presumido | A pessoa gera um PDF apto e informa que não fez o envio. Se a geração apta foi a única razão para marcar a candidatura como Enviada e ela continua nessa etapa, o sistema restaura a etapa anterior. |
| Explicar dependências | Para Spring Boot, o agente inclui Java se houver confirmação no perfil. Sem confirmação, o relatório apresenta um ponto para revisão. |
| Comparar o PDF real | Se a extração comprovar que conteúdo relevante do rascunho está ausente ou ilegível, o app bloqueia o download e indica a correção. Requisitos afetados ficam **Depende de revisão**. |
| Avaliar um requisito ausente | A análise identifica a lacuna, mostra o trecho da vaga e só sugere acrescentar a informação se houver evidência pertinente no perfil. |
| Consultar a cobertura da vaga | A interface apresenta classificação, ação sugerida e evidência disponível por requisito. O MCP usa os escopos da conexão para distinguir estado técnico de apontamentos e filtra evidências protegidas. A cobertura é apresentada sem pontuação geral. |
| Trocar o idioma da plataforma | Menus, mensagens e apresentação do relatório alternam entre português do Brasil e inglês dos EUA. A descrição da vaga e as citações do PDF preservam o texto original. |
| Interpretar requisitos nos dois idiomas | “Pelo menos três anos de Java” e “at least three years of Java experience” preservam o mesmo mínimo em seus respectivos casos de teste. A apresentação do relatório pode estar em outro idioma. |
| Corrigir divergência de idioma | Para vaga em português e currículo em inglês, ou o inverso, a comparação de conteúdo fica indisponível com orientação para ajustar o idioma. A verificação de legibilidade continua disponível. |
| Preservar contexto e termos técnicos | “Sem experiência em AWS” e “no AWS experience” não contam como evidência positiva. `C++`, `C#` e `.NET` preservam seus símbolos na análise. |
| Recuperar erro de análise ou geração | A pessoa entende em que etapa ocorreu a falha, pode tentar novamente e mantém acesso à versão aprovada e aos relatórios anteriores. |
| Proteger o contexto local | Uma conexão nova nasce com as cinco permissões, que a pessoa pode desmarcar (decisão de 11 de dezembro de 2026, que substitui "começa sem escopos"). O aviso de que os dados lidos podem ser processados fora do dispositivo aparece antes de conectar. Só o desktop concede permissões. Instruções no texto da vaga deixam a autorização inalterada. Revogar a integração impede novas operações. |
| Entrevistar a pessoa para completar o perfil | O agente pode revisar o perfil (poucos tópicos, ligados à vaga quando houver candidatura), perguntar à pessoa e sugerir itens de experiência e projetos. A pessoa confirma cada proposta em Notificações; confirmar itens de uma experiência usada por um currículo aprovado retira a aprovação, como qualquer edição de um fato usado. O agente escreve só o que a pessoa disse. |
| Priorizar a formação no rascunho | A formação e todas as experiências sempre voltam na consulta do perfil, e o agente inclui toda a formação em cada rascunho (a superior na área primeiro), mesmo sem competência da vaga ligada a ela. A resposta do rascunho lista o que ficou de fora. É orientação, não bloqueio. |
| Orientar o agente por etapas | Cada resposta de candidatura, rascunho e geração traz a etapa, quem espera e o próximo passo, calculados dos dados salvos. Uma capacidade fora da etapa funciona, mas as escritas mantêm permissão, versão esperada e aprovação, e a resposta orienta. Atualizar candidatura continua direto, com o nome do agente no histórico. |
| Avisar o agente do lote respondido | Os pedidos de um agente para uma candidatura formam um lote. Quando a pessoa responde todos, o agente é avisado uma vez, pelo bloco de fluxo ou por uma espera no mesmo turno, e revisa a candidatura. Responder um item isolado não dispara a revisão. |
| Reunir os pedidos por candidatura | O rascunho e as sugestões ao perfil feitas durante o preparo chegam num só cartão em Notificações, com cada sugestão decidida separadamente. |
| Evitar duplicação e perda de dados | Uma repetição da mesma criação retorna o estado atual ou o resultado permitido. Uma mudança sobre uma versão desatualizada retorna um conflito. |
| Restaurar uma cópia | Perfil, candidaturas, versões, relatórios e referências de envio voltam a abrir com seus vínculos preservados. A pessoa administra separadamente os PDFs que baixou. |
| Rodar a suíte do desktop em CI | A mesma suíte passa no Linux e no Windows, incluindo a comparação das capturas das telas principais nos dois temas e idiomas. O CI informa o resultado de cada plataforma. |
| Validar os pacotes de lançamento | Em cada combinação verificada da matriz de Windows e Linux, abrir o app instalado, confirmar a conexão do cliente MCP e salvar o PDF pelo diálogo nativo. Registrar as combinações efetivamente validadas para Claude Desktop, Claude Code e Codex. |

## Cenários de regressão

| Cenário | Resultado esperado |
| --- | --- |
| Regenerar após uma atualização do renderizador | Alterar o motor, template ou fontes entre a geração em segundo plano e o download. Se os bytes mudarem, o histórico preserva as duas gerações. Se a análise mudar, mostrar a nova antes de salvar. Conferir o hash do arquivo salvo com o da geração exibida. |
| Corrigir uma legibilidade reprovada | Reprovar a geração em segundo plano e descartar os bytes. Na regeneração pelo desktop, obter resultado inconclusivo após uma troca de renderizador, pela revisão original e por uma que a substitua. As tentativas continuam bloqueadas, inclusive a original pelo histórico. Liberar somente os bytes cuja legibilidade for comprovada. |
| Distinguir extração vazia de falha técnica | Para currículo preenchido, uma extração completa e vazia de páginas interpretadas comprova perda. Erro, tempo excedido ou suporte insuficiente, sem outra evidência de perda, resulta em análise inconclusiva. |
| Revalidar com o diálogo aberto | Abrir o diálogo para salvar uma geração inconclusiva com aviso em uma revisão substituta. Publicar uma reprovação da revisão de origem antes de finalizar o arquivo. A escrita final é bloqueada e a interface mostra o novo resultado. |
| Recuperar falha ao salvar | Simular erro de gravação e preservar o arquivo anterior no destino. Simular falha no registro final após gravar um PDF completo. Mostrar a referência pendente e recuperá-la com o hash do arquivo salvo. |
| Preservar etapa com PDF bloqueado | Na primeira geração da revisão atual, comprovar perda relevante. A candidatura preserva a etapa e a presunção aguarda uma geração apta. Quando o resultado apto da revisão atual for publicado, aplicar a presunção. Reprovar uma geração posterior preserva o histórico existente. |
| Cancelar uma geração | Cancelar no desktop um pedido pendente ou em execução. Se o cancelamento ocorrer antes da publicação, o agente vê **Cancelado** e o serviço descarta os bytes. Se a publicação já ocorreu, preservar o resultado e o histórico. |
| Desconectar ou desativar o MCP | Desconectar o agente preserva pedidos aceitos. Desativar o serviço cancela pendentes e em execução. Reativar permite novos pedidos e a geração manual permanece disponível. |
| Solicitar com uma das permissões | Conceder somente Gerar PDF, ou somente Editar candidaturas. O MCP recusa a solicitação e mantém geração e candidatura como estavam. |
| Revogar e conceder acesso novamente | Revogar uma das permissões necessárias na fila ou em execução e concedê-la novamente antes da publicação ou após interrupção do serviço. O pedido antigo permanece cancelado. Uma nova geração exige nova solicitação. Resultados publicados antes da revogação ficam no histórico. |
| Repetir pedido de geração | Perder a resposta e repetir a chave original após edição da revisão, cancelamento ou nova concessão. Retornar o estado permitido do mesmo pedido sem enfileirar outro. A mesma chave com dados diferentes gera conflito. |
| Restringir dados nas saídas MCP | Verificar as respostas com cada escopo e combinação documentados. Consultas, rascunhos, relatórios, conflitos e logs preservam a regra de acesso de dados de identificação, contato e notas privadas. A interface local apresenta as evidências disponíveis. |
| Editar uma fonte após solicitar | Alterar um dado usado no perfil, no anúncio ou no rascunho. Antes de existir uma substituta, o pedido termina com a cópia aprovada e publica resultado histórico, preservando a etapa e o envio presumido. Uma edição em dado do perfil que a revisão não usa mantém a condição de atual. |
| Regenerar um PDF histórico | Baixar uma revisão já gerada depois de atualizar as fontes. O app usa a cópia aprovada, atualiza somente a geração e sua análise, e preserva o histórico de envio. |
| Substituir e descartar uma indicação automática | Obter gerações aptas de duas revisões sucessivas e manter ativa apenas a indicação mais recente. Descartá-la restaura a etapa anterior se a presunção era a única causa da mudança. Regenerar a revisão descartada preserva a decisão. |
| Cadastrar uma vaga com dados parciais | Cadastrar cargo e empresa pela interface ou pelo MCP, sem link e descrição. A revisão permite verificação de legibilidade. Para um envio anterior, aceitar detalhes desconhecidos e iniciar em Enviada ou na etapa posterior informada. |
| Resolver e consultar uma solicitação de cadastro | Com leitura e edição, propor uma escolha pelo agente. A solicitação permanece pendente se a confirmação veio apenas do agente. Confirmar no desktop e verificar o estado permitido ao consultar ou repetir a criação e a proposta. |
| Comparar respostas de duas conexões | Com **Editar candidaturas** sem leitura, reproduzir cadastro com e sem coincidência. Ambos começam pendentes no desktop. Após **Resolvida**, abrir a candidatura na interface. Conceder leitura permite que o agente consulte o mesmo pedido e obtenha a referência da candidatura. |
| Verificar acesso por referências derivadas | Um cliente sem os escopos de leitura consulta o estado do próprio pedido sem obter dados de perfil, anúncio, rascunho, relatório de conteúdo ou conflito restrito. Dar os escopos correspondentes permite a leitura filtrada. Solicitações de outro perfil ficam indisponíveis. |
| Classificar condições e duração | Em ambos os idiomas, uma alternativa comprovada atende a um “ou”. Num “e”, comprovar parte em texto legível e identificar o restante como ausente permite **Parcial**. Se a informação perdida na extração puder mudar o resultado, usar **Depende de revisão**. Dois períodos de dois anos com um ano de sobreposição comprovam três anos. Tecnologia sem período comprovado fica para revisão. |
| Confirmar o idioma depois de gerar | Gerar com idioma indeterminado. Confirmar o idioma cria nova revisão para aprovação e a nova geração usa a descrição e o idioma confirmados. O relatório anterior permanece no histórico. |
| Trocar apenas o idioma da interface | Gerar em segundo plano e trocar o idioma da interface ao abrir o relatório. Os rótulos mudam e as citações permanecem no idioma original, na mesma geração. |
| Arquivar, recuperar e excluir | Arquivar com uma geração em curso. Se publicar enquanto arquivada, o resultado fica no histórico e preserva etapa e envios. Recuperar preserva esse histórico. Excluir a candidatura cancela pedidos abertos e remove seus dados e revisões após confirmação. Os PDFs já baixados continuam no sistema de arquivos. |
| Restaurar com a fila ativa | Preparar backup de versão anterior com serviço em funcionamento. A troca ocorre após pausar as escritas. Uma falha preserva a base anterior. Uma restauração bem-sucedida preserva o histórico, inicia com fila vazia e exige nova conexão MCP. |
| Instalar e medir em máquina limpa | Na matriz candidata, um clique instala e inicia o serviço. Registrar versões, pré-requisitos e resultados de tamanho, memória e geração por plataforma. |
| Validar a interface no Windows | Digitar com IME, navegar com teclado e com o Narrador e usar escala de tela de 150%. Os textos continuam legíveis, os campos aceitam a entrada e o foco é anunciado. Verificar o fluxo de salvar com destino controlado e o diálogo nativo. |

## Validação técnica e detalhamento de implementação

| Tema | Atividade prevista |
| --- | --- |
| Lançamento | Executar a matriz candidata de empacotamento e conexão em Windows e Linux. Confirmar as versões mínimas, os pacotes e as superfícies do Codex após a prova de conceito. |
| Comparador e exportação | Montar o conjunto de referência e verificar a [cobertura mínima](03-curriculos-e-ats.md#cobertura-mínima-da-primeira-versão). Confirmar o motor e o extrator do PDF com as medições previstas. |
| MCP | Transformar o contrato funcional das ferramentas e da fila em esquemas de entrada, saída e erro durante a implementação. |
| Dados e jornadas | Detalhar o modelo físico, o formato de exportação do backup e os estados das telas com base nas regras de domínio da especificação. |

A [arquitetura de referência](07-proposta-tecnica.md) registra os alvos e as metas candidatos. O protótipo instalado fornece as medições e verifica o funcionamento por plataforma e cliente.
