# Jornadas e telas

O agente é o ponto de entrada principal para preparar um currículo. A interface também oferece montagem manual e concentra a revisão, a geração do PDF e o registro de envio.

## Primeiro uso

1. Abrir o aplicativo e preencher o perfil com as experiências e competências disponíveis.
2. Conhecer o MCP e escolher **Instalar serviço MCP** para instalar e iniciar o componente local com um clique, ou **Agora não** para seguir pela interface.
3. Se instalar o serviço, escolher Claude Desktop, Claude Code ou Codex e seguir os passos de conexão. O agente chega com as cinco permissões marcadas, e a pessoa desmarca as que não quiser.
4. Colar a descrição e o link da vaga na interface ou no agente. A conexão com leitura pode consultar registros e receber o identificador da candidatura. Com acesso só de edição, acompanhar o pedido pelo agente e abrir no desktop a candidatura associada após a confirmação.
5. Começar a montar o currículo com os dados disponíveis. A pessoa pode atualizar o perfil antes de concluir a revisão.

## Preparar um currículo com o agente

| Momento | Ação da pessoa | Resposta do Apply Nook |
| --- | --- | --- |
| Informar a vaga | Colar a descrição e o link e pedir um currículo para a vaga | Guardar o anúncio ou pedir confirmação no desktop. Retornar a candidatura quando a conexão puder consultá-la. |
| Conferir a seleção | Consultar as experiências e competências selecionadas e as lacunas | Mostrar as fontes do perfil, o vínculo com os requisitos e as sugestões de dependência |
| Revisar | Ajustar o rascunho ou pedir mudanças ao agente e aprovar a versão | Registrar a aprovação e permitir ao agente consultar a revisão com **Ler candidaturas**. A pessoa pode copiar a referência da revisão no desktop para uma conexão que tenha as permissões de geração e edição. |
| Gerar e analisar | Solicitar ao agente o PDF da versão aprovada | O serviço processa a revisão aceita mesmo com o desktop fechado. Indica se o resultado ficou no histórico e aplica o envio presumido quando cabível. |
| Corrigir ou baixar | Pedir ajustes quando necessário ou escolher onde salvar o PDF | Apresentar a análise da geração que está disponível para baixar. Se houver perda relevante de texto comprovada, oferecer a correção. |
| Documentar o envio | Informar como e quando o currículo foi enviado | Completar o registro vinculado à versão gerada |

O agente segue o [fluxo por etapas](04-integracao-mcp.md#fluxo-por-etapas): registrar a vaga, preparar o currículo, aprovar, gerar e analisar, e ajustar. A pessoa decide em dois momentos: no cadastro, se houver duplicata, e uma vez por candidatura no [pacote em Notificações](interface/05-notificacoes.md#pacote-da-candidatura), com o rascunho e as sugestões ao perfil.

## Preparar um currículo sem agente

1. Abrir a candidatura e selecionar **Criar currículo para esta vaga**.
2. Escolher as experiências, formação, projetos, competências e dados de contato do perfil. No piloto, consultar sugestões por regra e optar por incluir ou ignorar cada item.
3. Ordenar o conteúdo, ajustar a redação e salvar o rascunho para revisão.
4. Aprovar a versão, gerar o PDF e escolher onde baixá-lo. Completar na candidatura os detalhes do envio.

## Cadastrar uma vaga com envio anterior

Na interface ou pelo MCP, a pessoa pode cadastrar a vaga com cargo e empresa. Se marcar **Já enviei o currículo**, o app registra os detalhes que ela souber. Descrição, link, data, canal e nome do documento podem ser completados depois. Se houver possíveis duplicatas, a pessoa escolhe usar um registro existente, criar outro ou cancelar. Quando o agente não tem acesso aos registros pertinentes, o app apresenta essa escolha no desktop.

## Acompanhar e preparar a entrevista

A pessoa encontra a candidatura na lista, revisa a descrição original e a versão registrada como enviada, acrescenta respostas do processo e agenda a próxima ação no registro. Quando precisa do PDF já baixado, pode consultá-lo no local em que o salvou. Uma revisão feita depois do envio aparece como outra versão, sem alterar a referência histórica.

## Telas do MVP

O desenho de cada tela e as decisões de interface estão em [Interface](interface/README.md).

| Tela | Conteúdo e ações |
| --- | --- |
| Primeiro uso | Boas-vindas e escolha entre **Instalar serviço MCP** e **Agora não**. Instalação, escolha do agente e teste da conexão. |
| Início | Próximas ações por prazo (vencidas, hoje, próximos 7 dias e envios a documentar), gráficos de situação e atividade e cadastro rápido. |
| Notificações | Pedidos e propostas dos agentes que dependem de decisão: cadastros com possível duplicata, sugestões para o perfil, rascunhos e resultados de gerações de PDF. |
| Lista de candidaturas | Busca, filtros por situação e por próxima ação, situação com o progresso das etapas e próxima ação. |
| Detalhe da candidatura | Descrição e link, etapas do processo, histórico de retornos, próximas ações, notas privadas, criação de currículo, versões, geração em andamento e documentação dos envios. Ações de arquivar, recuperar e excluir pela interface. |
| Perfil profissional | Dados de contato, experiências, projetos, formação e competências com suas evidências. |
| Montagem de currículo | Seleção e ordenação de itens do perfil, edição do conteúdo e criação do rascunho. Mostra quais requisitos da vaga a seleção cobre. No piloto, exibe os motivos das sugestões. |
| Revisão de currículo | Rascunho com as mudanças em relação à versão anterior, fontes, lacunas, ajustes e aprovação da versão atual. |
| Análise e download | Resultado da análise do PDF, apontamentos por requisito, revisão da versão e escolha do local de download. |
| Arquivadas | Candidaturas arquivadas, com recuperar e excluir. |
| Agente e MCP | Instalação, estado e recuperação de falha, instruções de conexão, permissões e revogação. Fila de gerações e ação de desativar o serviço. |
| Configurações | Idioma da interface e tema. Na aba Backup e restauração, escolha de onde guardar uma cópia e de qual arquivo restaurar, com o aviso da pausa nas operações e da necessidade de reconectar os clientes MCP após restaurar. |

## Estados que precisam aparecer na interface

- **Conexão do agente indisponível.** Oferecer a montagem manual e a opção de reconectar.
- **Cadastro aguardando confirmação no desktop.** Mostrar a solicitação, uma eventual proposta do agente e os registros coincidentes. A pessoa pode usar um registro existente, criar uma vaga distinta ou cancelar. Após resolver, oferecer a ação de abrir a candidatura na interface.
- **Serviço instalando ou indisponível.** Mostrar progresso ou a ação para tentar novamente. Oferecer o uso manual.
- **Descrição incompleta.** Indicar o que falta para comparar o currículo com a vaga.
- **Idiomas diferentes na vaga e no currículo.** Mostrar os idiomas e orientar o ajuste antes da comparação.
- **Idioma indeterminado.** Pedir a confirmação do idioma da vaga ou do currículo. Mostrar a verificação de legibilidade quando disponível.
- **Sem sugestões locais.** No piloto, indicar que a pessoa pode continuar selecionando itens do perfil.
- **Rascunho pendente de revisão.** Mostrar as mudanças da versão atual e o controle para aprová-la.
- **Revisão substituída durante a geração.** Mostrar no histórico o resultado da revisão aprovada na solicitação e oferecer a revisão da versão atual.
- **Geração pendente ou em processamento.** Indicar a etapa e oferecer **Cancelar geração** no detalhe da candidatura e na fila do serviço.
- **Geração cancelada.** Mostrar o estado e permitir uma nova solicitação para a revisão atual aprovada.
- **Serviço desativado.** Mostrar os cancelamentos dos pedidos que estavam pendentes ou em execução. Manter o fluxo de geração manual disponível.
- **Análise ATS inconclusiva.** Exibir o aviso e oferecer nova tentativa. Mostrar **Baixar PDF mesmo assim** quando os bytes estiverem disponíveis e a revisão estiver livre da exigência de verificação conclusiva.
- **Legibilidade reprovada.** Mostrar a perda comprovada, bloquear o download e oferecer a ação de correção. A candidatura preserva sua etapa e seus envios. A correção precisa passar pela verificação antes de liberar o PDF.
- **Análise mudou após regenerar.** Mostrar o novo resultado antes da escolha de salvar.
- **Download bloqueado com o diálogo aberto.** Ao concluir a seleção do destino, mostrar a reprovação publicada durante a operação e voltar para a correção.
- **Falha ao gerar o PDF.** Exibir a falha e oferecer nova tentativa de geração.
- **Falha de gravação do PDF.** Mostrar o erro e oferecer nova tentativa. Se o arquivo já foi salvo e faltou gravar o histórico, oferecer a recuperação da referência pelo hash.
- **Download cancelado.** Manter a versão e o relatório disponíveis para nova tentativa. Mostrar o registro de envio aberto na geração para que a pessoa possa completá-lo ou corrigi-lo.
- **Envio com detalhes pendentes.** Mostrar a origem do registro e oferecer os campos para documentar como o envio ocorreu.
- **Envio sem documento identificado.** Mostrar a data e os detalhes disponíveis, com campo para completar a referência do documento.
