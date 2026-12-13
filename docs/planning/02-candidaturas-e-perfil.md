# Candidaturas e perfil

## Candidaturas

Uma candidatura acompanha a relação da pessoa com uma oportunidade, desde a triagem até o encerramento. Pela interface e pelo MCP, cargo e empresa são os campos obrigatórios do cadastro. Descrição e link podem ser informados depois. A comparação de conteúdo exige uma descrição.

| Informação | Uso |
| --- | --- |
| Cargo, empresa, URL e fonte | Identificar a oportunidade e voltar à origem |
| Descrição original e data de captura | Consultar o anúncio mesmo quando o link expirar |
| Localidade, modalidade, tipo de vínculo e faixa salarial | Registrar condições quando constarem do anúncio ou forem confirmadas |
| Benefícios | Lista de textos curtos (vale-refeição, plano de saúde…) que o anúncio oferece. O agente preenche a partir da descrição e a pessoa pode ajustar nos detalhes da vaga. |
| Situação atual e histórico de movimentações | Acompanhar etapa, data e origem da mudança |
| Etapas do processo seletivo | Lista própria de cada candidatura, com quantidade variável, ordem, data prevista, comentário e conclusão. As etapas são concluídas em ordem. Quando o anúncio descreve o processo, o agente cadastra as etapas na ordem em que aparecem, sem datas inventadas. Detalhes em [Etapas dinâmicas](interface/07-etapas-dinamicas.md). |
| Retornos e contatos do processo | Registrar data, canal e conteúdo relevante informado pela pessoa |
| Próximas ações e entrevistas | Registrar ação, data opcional, status de conclusão e contexto |
| Notas privadas | Guardar preparação para entrevistas e observações pessoais |
| Registro de envio | Identificar a versão gerada ou a referência declarada a um arquivo externo, a data e o canal |

### Situações da candidatura

**Salva → Em preparação → Enviada → Em processo → Oferta → Encerrada.**

- A pessoa pode cadastrar uma candidatura que já está em andamento e registrar acontecimentos anteriores.
- **Em processo** abrange triagem, entrevistas e testes. Cada marco aparece no histórico com data e descrição.
- **Encerrada** pode registrar motivos como recusa, desistência, vaga cancelada ou oferta aceita.
- Uma correção da situação fica no histórico. Arquivar e recuperar são ações da interface que retiram ou devolvem o registro à lista ativa e preservam o histórico. Pedidos aceitos continuam. Se a candidatura estiver arquivada na publicação, o resultado fica no histórico, preservando a etapa e os envios. A exclusão ocorre na interface com confirmação, remove os dados da candidatura e de suas revisões e cancela as gerações abertas. Essas ações preservam os PDFs já baixados no sistema de arquivos.

### Regras e fluxos

1. Colar a descrição e salvar o link da vaga. No cadastro rápido, esses dados podem ser completados depois, antes de comparar a vaga com o currículo. Ao alterar a descrição, guardar a versão anterior para preservar a análise e a preparação já feitas.
2. Registrar etapas, retornos e ações futuras mesmo quando a vaga foi cadastrada sem descrição. Na lista, destacar ações pendentes com data próxima ou vencida.
3. Na primeira geração apta para download publicada para a revisão atual de uma candidatura ativa, registrar um **envio presumido** com detalhes pendentes. Se a candidatura estiver em **Salva** ou **Em preparação**, mudar para **Enviada**. Preservar as etapas posteriores. Uma geração bloqueada pela legibilidade mantém a situação e as indicações existentes enquanto a pessoa corrige o PDF. Uma análise inconclusiva que permite baixar com aviso conta como geração apta. O registro presumido pode ser criado quando o resultado da geração em segundo plano indica que os bytes examinados estavam aptos. Baixar mais tarde exige verificar o novo arquivo no desktop.
4. Alertar sobre possíveis duplicatas por URL ou combinação de cargo e empresa. A pessoa pode selecionar uma candidatura existente ou confirmar uma vaga distinta. Todo cadastro solicitado por uma conexão MCP sem leitura aguarda confirmação no desktop. [Revisão de cadastro no MCP](04-integracao-mcp.md#cadastro-e-repetição-de-operações)
5. Preservar a versão do conteúdo e os dados históricos quando o perfil for editado, quando uma nova versão de currículo for gerada ou quando o anúncio mudar. Exibir o nome registrado do arquivo e a versão associada para ajudar a pessoa a encontrá-lo onde salvou.

### Documentar o envio

- Na candidatura, registrar a data do envio, o canal usado e, quando útil, uma nota ou referência ao envio. A data de geração do PDF fica registrada em campo próprio.
- No cadastro, **Já enviei o currículo** registra um envio informado pela pessoa, inclusive quando comunicado pelo agente. Data, canal, nota e nome do arquivo externo podem ficar desconhecidos. A situação inicial é **Enviada**, salvo quando a pessoa informa uma etapa posterior.
- A candidatura tem até um envio presumido ativo. Quando uma nova revisão atual tiver a primeira geração apta para download, registrar a nova presunção e manter a anterior no histórico como substituída. Os envios documentados continuam vinculados à versão efetivamente indicada pela pessoa.
- Descartar uma indicação presumida preserva a ação no histórico. Se a situação ainda for **Enviada** e a presunção for sua única causa, restaurar a etapa anterior, inclusive quando a indicação mais recente substituiu outra. Um envio documentado ou uma transição posterior mantém a situação atual.
- Reprocessar, reanalisar ou baixar novamente a mesma revisão preserva o registro, inclusive quando a indicação anterior foi descartada. A pessoa ainda pode documentar um envio que aconteceu depois do descarte.
- Se um pedido em andamento terminar depois que sua revisão se tornou histórica, manter a geração e a análise no histórico. A pessoa pode documentar um envio dessa versão pelo histórico. O pedido histórico preserva a situação da candidatura e o envio presumido da revisão atual.

## Perfil profissional

O perfil é a fonte de verdade sobre a pessoa. Cada informação é gerenciável pela interface e reutilizável em currículos. Campos vazios podem ser completados ao longo do uso.

| Seção | Informações iniciais |
| --- | --- |
| Identificação e contato | Nome de exibição, e-mail, telefone, localização e links profissionais |
| Experiências | Empresa, cargo, período, atividades, realizações e competências relacionadas |
| Formação | Instituição, curso, período e situação |
| Projetos | Nome, contexto, contribuição, período, resultados, links e competências relacionadas |
| Competências | Nome preferido, aliases e vínculos com experiências, projetos ou formação |
| Informações complementares | Idiomas, certificações e trabalho voluntário, conforme prioridade da primeira versão |

- Uma competência pode ser declarada pela pessoa e receber evidências relacionadas ao longo do tempo. Uma associação sugerida pelo agente fica pendente até confirmação.
- Cada experiência, projeto e competência tem uma referência estável para que um rascunho possa indicar de onde veio a informação.
- Editar um currículo altera aquela versão. Se um fato estiver errado ou faltar no perfil, a pessoa pode corrigi-lo no perfil e atualizar o rascunho.
- Ao excluir ou corrigir um item do perfil, rascunhos afetados precisam de nova revisão para novas solicitações. Pedidos já aceitos usam a cópia aprovada, e o histórico de envios continua apontando para a revisão registrada.

## Relações entre registros

| Registro | Relação |
| --- | --- |
| Candidatura | Tem versões do anúncio, eventos, ações, notas e currículos |
| Currículo da vaga | Tem rascunho editável e revisões aprovadas com uma cópia fixa do conteúdo, referências às fontes do perfil e versão da descrição usada |
| Geração de PDF | Identifica a revisão, a descrição analisada quando houver, a data, o hash do PDF e o resultado da análise. |
| Download | Registra o nome do arquivo salvo e a geração usada. O PDF fica no destino escolhido pela pessoa. |
| Evento de envio | Identifica se o envio foi presumido, substituído, descartado ou documentado. Aponta para a revisão e, quando identificável, para a geração baixada e enviada. Para arquivo externo, guarda a referência informada. |
