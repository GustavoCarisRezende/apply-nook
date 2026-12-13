# Detalhe da candidatura

Tela aberta ao clicar no cargo de uma candidatura na lista. Ela reúne o que a pessoa precisa para acompanhar o processo e se preparar para a próxima etapa. O conteúdo segue a linha "Detalhe da candidatura" de [Jornadas e telas](../06-jornadas-e-telas.md#telas-do-mvp).

O protótipo usa a candidatura **Desenvolvedora Front-end Sênior · Rota Fintech**, em **Em processo**, com entrevista técnica hoje às 15:00.

## Estrutura

| Área | Conteúdo |
| --- | --- |
| Trilha | "Candidaturas / cargo", com link de volta para a lista |
| Cabeçalho | Empresa, cargo, modalidade, origem do cadastro (ex.: "Cadastrada em 10 nov pelo Claude Desktop"), link **Abrir anúncio original**, situação e etapas no formato X/Y |
| Ações do cabeçalho | **Mudar situação**, **Arquivar** e **Excluir** (em vermelho) |
| Próxima ação | Faixa em destaque com a ação e o prazo. Os links para a descrição e para a versão enviada trocam de aba. Botões **Reagendar** e **Marcar como concluída**. |
| Aba **Vaga** (padrão) | À esquerda (5/8), a descrição da vaga; à direita (3/8), Etapas do processo e Detalhes da vaga |
| Aba **Currículo e histórico** | À esquerda, Currículo para esta vaga e Histórico; à direita, Envios e Notas privadas. A aba mostra quantos envios estão sem o documento. |

Em telas estreitas, as duas colunas ficam uma embaixo da outra (abaixo de cerca de 900 px de conteúdo).

## Etapas do processo

Aplicação das [etapas dinâmicas](07-etapas-dinamicas.md):

- Lista numerada das etapas da candidatura, cada uma com nome, data de conclusão ou data prevista e uma caixa de seleção para marcar como concluída.
- A primeira etapa não concluída é a **Atual**: fica com fundo azul suave e o rótulo "Atual".
- Etapas concluídas têm o número preenchido em azul e o nome em tom secundário.
- A descrição da etapa aparece abaixo da data, quando houver.
- Só a etapa atual pode ser marcada e só a última concluída pode ser desmarcada. As outras caixas ficam desabilitadas ([ordem obrigatória](07-etapas-dinamicas.md#ordem-obrigatória)).
- A marcação é feita pela área à direita de cada etapa, do rótulo "Atual" até a borda. O texto da etapa não é clicável.
- Marcar ou desmarcar uma etapa atualiza na hora o X/Y do cabeçalho.
- Ao concluir uma etapa, abre a janela "Etapa concluída" com um campo de comentário opcional ([regras](07-etapas-dinamicas.md#comentário-ao-concluir)).
- **Marcar como concluída**, na faixa de próxima ação, conclui a etapa atual.
- **Gerenciar etapas** abre o painel lateral de edição: título, descrição, datas, ordem, inclusão e remoção ([regras](07-etapas-dinamicas.md#gerenciar-etapas)). O painel cobre a coluna lateral, alinhado à divisória entre as colunas, e trava a rolagem da página enquanto está aberto.

Comportamentos a definir na implementação:

- Concluir uma etapa registra um evento no histórico e conta como atividade.
- Se a próxima ação estiver ligada a uma etapa, concluir a etapa conclui a ação, e a próxima etapa com data prevista passa a ser a próxima ação.
- Desmarcar uma etapa pede confirmação ou fica no histórico como correção, conforme a regra de correções da especificação.

## Histórico

Linha do tempo em ordem decrescente. Cada item mostra a data, o que aconteceu e quem registrou (a pessoa ou o cliente MCP). Os tipos de evento que aparecem no protótipo:

- Retorno da empresa, com canal.
- Etapa concluída.
- Mudança de situação, com o motivo (ex.: "Primeira geração apta da versão 2").
- Envio documentado ou presumido.
- Cadastro da candidatura, com a origem.

O botão **Registrar retorno** abre o registro de um contato do processo (data, canal e conteúdo), como previsto em [Candidaturas e perfil](../02-candidaturas-e-perfil.md).

## Descrição da vaga

- Mostra a data de captura, o idioma da vaga e a versão do anúncio.
- Aparece inteira, formatada em [markdown](../03-curriculos-e-ats.md#texto-formatado): títulos em negrito, listas e parágrafos. Uma linha só vira item de lista quando começa com `- ` (ou `1. `).
- **Editar** abre o texto com as abas **Editar** e **Prévia**. Mudar o texto cria uma nova versão do anúncio, guarda a anterior e retira as aprovações que a usam. Mudar só a formatação mantém a versão e as aprovações.

## Currículo para esta vaga

- Lista de versões, da mais recente para a mais antiga.
- A versão mais recente fica no topo, com destaque. No protótipo é a versão 3, com selo **Aprovada** e **Ver revisão**.
- **Geração em andamento:** enquanto o PDF é gerado, a versão mostra um indicador que pulsa, quem pediu (ex.: Claude Desktop) e a etapa ("Analisando o texto extraído"), com **Cancelar geração**. Cancelar mostra "Geração cancelada por você agora", lembra que a versão continua aprovada e que nenhum envio foi registrado, e oferece **Gerar o PDF de novo**. Com movimento reduzido, o indicador não pulsa.
- A versão enviada (versão 2) tem selo **Enviada**, datas de aprovação e de geração do PDF, nome do arquivo salvo e resumo da análise. Botões **Ver análise** e **Ver conteúdo**.
- Versões substituídas aparecem com o selo **Substituída**.
- **Criar nova versão** abre a [Montagem de currículo](10-montagem-de-curriculo.md) para a vaga.

## Envios, notas e detalhes

- **Envios:** cada envio com data, canal, versão e se foi documentado ou presumido, mais **Registrar envio**.
- **Envio sem documento identificado:** um envio informado pelo agente sem dizer qual arquivo foi enviado aparece com o selo **Documento pendente** e **Completar a referência**. O campo oferece as versões geradas ou "Outro arquivo, fora do Apply Nook", que pede o nome do arquivo. Ao salvar, o selo sai e o envio mostra o documento informado.
- **Notas privadas:** campo de texto livre com salvamento automático, indicado por "Salvas automaticamente".
- **Detalhes da vaga:** modalidade, local, vínculo, faixa salarial, fonte, idioma da vaga e **benefícios**. Campos sem informação mostram "Não informado".

## Candidatura arquivada

- O mesmo detalhe, aberto pela tela [Arquivadas](13-arquivadas.md). A trilha começa em **Arquivadas**.
- Um aviso no topo informa a data do arquivamento e que a candidatura não aparece na lista nem no Início e não gera lembretes, mas o histórico, as versões e os envios continuam ali.
- O quadro da próxima ação some. No cabeçalho, **Arquivar** dá lugar a **Recuperar** (botão principal). Recuperar troca o aviso por "Candidatura recuperada" e devolve a trilha para Candidaturas.
- No canvas, o exemplo usa os dados da Rota Fintech, embora ela esteja ativa na lista.

## Hierarquia

Aplica as regras de [Hierarquia](02-padroes-de-design.md#hierarquia) ao detalhe:

- **Cabeçalho:** a **empresa vem primeiro**, em Space Grotesk 20 px/600, com a modalidade e o link **Abrir anúncio original** na mesma linha; abaixo, o cargo em 30 px. A situação (selo `--info-bg`, barra de progresso e "X/Y etapas concluídas") e a origem do cadastro (13 px `--muted`) ficam juntas numa linha sob o cargo. O cabeçalho ganha uma linha de altura em relação ao desenho anterior.
- **Ações:** só **Mudar situação** fica à vista. **Arquivar** e **Excluir candidatura** ficam no menu **⋯** (`aria-haspopup="menu"`; Esc ou clique fora fecham), com **Excluir** separada por divisor e em `--danger`. Em candidatura arquivada, **Recuperar** (primário) aparece ao lado e o menu só tem **Excluir**.
- **Exclusão:** pede confirmação em diálogo, com o que será removido, e o botão **Excluir definitivamente** é o único preenchido em `--danger`. O foco inicial vai para **Cancelar**.
- **Abas por papel.** **Vaga** reúne o que se consulta (descrição, etapas, detalhes); **Currículo e histórico**, o que foi feito (versões, envios, notas, registros).
- **Mudar situação:** diálogo com as seis situações em duas colunas (Salva, Em preparação e Enviada à esquerda; Em processo, Oferta e Encerrada à direita), rótulo **SITUAÇÃO** em maiúsculas de 12 px e, só com Encerrada, o motivo obrigatório.
- **Etapas:** a regra "as etapas são concluídas em ordem…" deixa de ser texto fixo; fica como descrição acessível e como dica das caixas bloqueadas. O nome da etapa atual sobe para 15 px/600; as demais usam 14,5 px/500.
- **Histórico:** o filtro **Importantes** (padrão) mostra retornos, mudanças de situação, etapas concluídas, envios, aprovações e o cadastro; **Tudo** inclui rascunhos salvos, edições de etapas e PDFs gerados, em 13 px e sem a segunda linha. Mostra 5 eventos e **Ver mais N** expande o restante.
- **Currículo:** a versão mais recente e a enviada ficam visíveis, como linhas separadas por divisor (sem cartão dentro do painel). As **Versões anteriores (N)** ficam recolhidas. **Nova versão** vai para o cabeçalho do painel.
- **Descrição:** texto formatado, sem recolher. **Editar** é um botão de ícone.
- **Detalhes da vaga:** não repetem a modalidade, que já está no cabeçalho. Mostram local, vínculo, faixa salarial, fonte e idioma e, abaixo de um divisor, a lista de **Benefícios** (um por linha, com marcador; "Nenhum benefício informado." quando vazia). O agente preenche a lista a partir da descrição da vaga; a pessoa edita no painel *Editar detalhes da vaga*, no grupo **Benefícios** (um por linha).
- **Painéis de edição agrupados.** *Editar detalhes da vaga*: **Vaga** (cargo*, empresa*, link), **Local e vínculo** (modalidade e local lado a lado; vínculo e faixa salarial lado a lado) e **Origem** (fonte). *Editar descrição*: aviso de que as aprovações que usam a descrição atual serão retiradas e um único campo de texto, obrigatório.

## Pontos em aberto

- Se uma candidatura arquivada pode ser editada (etapas, notas, versões) ou fica só para leitura até ser recuperada. O protótipo deixa os controles como estão.

- Onde ficam **Recuperar** (para arquivadas) e a confirmação de **Excluir**, que precisa avisar que revisões e gerações abertas serão removidas.
- Se **Mudar situação** é um menu com as seis situações ou um fluxo com motivo, obrigatório para **Encerrada**.
- Estados ainda não desenhados nesta tela: geração em andamento com **Cancelar geração**, rascunho pendente de revisão, legibilidade reprovada e descrição incompleta.
- Como a tela fica para uma candidatura sem descrição e sem currículo, como a de status **Salva**.
