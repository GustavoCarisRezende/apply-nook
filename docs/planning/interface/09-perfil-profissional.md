# Perfil profissional

Tela aberta pelo item **Perfil profissional** do menu. O perfil é a fonte de verdade sobre a pessoa e alimenta todos os currículos, como descrito em [Candidaturas e perfil](../02-candidaturas-e-perfil.md#perfil-profissional).

O cabeçalho lembra a regra de versões: editar o perfil não altera versões aprovadas, e rascunhos afetados pedem nova revisão.

## Estrutura

O perfil é dividido em abas. O bloco **Identificação e contato** fica sempre visível acima delas, como cabeçalho do perfil, e cada aba mostra uma seção por vez.

| Área | Conteúdo |
| --- | --- |
| Identificação e contato (fixo) | Iniciais, nome de exibição, título profissional, e-mail, telefone e localização |
| Abas | **Experiências**, **Formação**, **Projetos**, **Competências**, **Links e publicações** e **Complementares**, cada uma com a quantidade de itens. A aba aberta por padrão é Experiências. |
| Aba Experiências | Cargo, empresa, modalidade ou local, período com duração calculada, atividades, realizações e competências demonstradas |
| Aba Formação | Curso, instituição, período e situação |
| Aba Projetos | Nome, contexto e ano, descrição com a contribuição, link e competências demonstradas |
| Aba Competências | Abas **Com evidência** e **Sem evidência** e busca por nome ou outros nomes |
| Aba Links e publicações | Lista livre de endereços, cada um com tipo, título, endereço e observação |
| Aba Complementares | Idiomas com nível, certificações e trabalho voluntário |

Cada seção tem a sua ação de inclusão ("Adicionar experiência", "Adicionar projeto"…) e cada item tem **Editar**. Campos vazios aparecem como "Não informado", em itálico, sem impedir o uso do perfil.

## Abas

- As abas seguem o padrão de teclado: setas para a esquerda e para a direita trocam de aba, e Home e End vão para a primeira e a última.
- Decisão: separar em abas deixa cada seção mais fácil de ler e editar. O custo é não ver o perfil inteiro de uma vez. Essa visão completa fica para a montagem do currículo, que já seleciona itens de todas as seções.

## Links e publicações

Os links saíram do bloco de contato e ganharam uma aba própria. O objetivo é atender qualquer área, e não só tecnologia: uma pessoa da medicina pode listar artigos publicados, e uma da pesquisa, o currículo acadêmico.

| Campo | Uso |
| --- | --- |
| Tipo | Perfil profissional, Repositório de código, Portfólio, Artigo ou publicação, Currículo acadêmico ou Outro |
| Título | Nome exibido, por exemplo "GitHub", "Lattes" ou o título do artigo. Obrigatório. |
| Endereço | URL. Obrigatório. |
| Observação | Complemento livre, por exemplo "Publicado em mar 2024" |

**A confirmar:** se o currículo escolhe quais links incluir e se o tipo influencia a posição do link no PDF, como links de contato no cabeçalho e publicações em uma seção própria.

## Painel de edição

**Editar** e as ações de inclusão abrem um painel lateral, com o mesmo comportamento do painel de etapas: fundo escurecido e desfocado, rolagem da página travada, e Esc, o botão de fechar ou um clique fora fecham sem salvar.

| Item | Campos (* obrigatório) |
| --- | --- |
| Identificação e contato | Nome de exibição*, título profissional, e-mail, telefone, localização |
| Experiência | Cargo*, empresa ou organização*, local ou modalidade, início* (mês e ano), "Trabalho aqui atualmente", fim (oculto se atual), atividades e realizações (uma por linha), competências demonstradas |
| Formação | Tipo (Ensino fundamental, Ensino médio, Ensino técnico, Ensino superior, Pós-graduação, Mestrado, Doutorado, Curso livre ou Outro, que abre um campo de texto livre obrigatório), curso*, instituição*, ano de início, ano de conclusão ou previsão, situação (Concluído, Em andamento, Trancado, Incompleto) |
| Projeto | Nome*, contexto, ano ou período, descrição e contribuição, link, competências demonstradas |
| Competência | Nome preferido*, outros nomes (separados por vírgula), onde foi demonstrada (experiências e projetos) |
| Link | Tipo, título*, endereço*, observação |
| Idioma | Idioma*, nível (Básico, Intermediário, Avançado, Fluente, Nativo) |
| Certificação | Certificação*, emissor, ano, link de verificação |
| Trabalho voluntário | Função*, organização, período |

Regras:

- O telefone aceita só números e recebe a máscara ao digitar: `(41) 3333-4444` ou `(41) 93333-4444`, com ou sem o 9 adicional. Um número de outro país começa com `+`. Um número incompleto bloqueia o salvamento.
- Campos obrigatórios vazios bloqueiam o salvamento e mostram "Preencha este campo." abaixo do campo.
- **Nova competência sem sair do formulário:** no cadastro ou na edição de experiência e de projeto, a lista de competências termina com a etiqueta **+ Nova competência**. Ela abre um segundo painel, sobreposto ao primeiro, com nome preferido* e outros nomes. **Criar e marcar** adiciona a competência ao perfil e já a deixa marcada no item em edição. A competência é criada na hora, mesmo que depois o formulário da experiência ou do projeto seja cancelado.
- O painel de nova competência não aceita um nome que já exista no perfil, nem como nome preferido nem como outro nome (sem diferenciar maiúsculas). A mensagem indica qual competência já existe.
- Esc, o botão de fechar ou um clique fora fecham só o painel de nova competência, sem fechar o formulário de baixo.
- A seleção de competências e de evidências é feita com etiquetas que se marcam e desmarcam. O vínculo é o mesmo nos dois sentidos: marcar uma competência em uma experiência equivale a marcar a experiência como evidência da competência.
- A duração da experiência é calculada a partir do início e do fim, ou até o mês atual quando "Trabalho aqui atualmente" está marcado.
- Itens existentes têm **Excluir**. Excluir uma competência remove o vínculo dela com experiências e projetos. Identificação e contato não podem ser excluídos.
- Ao editar experiência, formação, projeto ou competência, o painel avisa que rascunhos de currículo que usam o item vão pedir nova revisão.

## Competências e evidências

- Cada competência mostra em quantos lugares é usada ("2 lugares"). A edição mostra quais.
- Uma competência sem vínculo fica na aba **Sem evidência**, com o botão **Ligar a uma experiência ou projeto**. É neutra, sem cor de alerta.
- Os outros nomes (aliases) aparecem abaixo do nome preferido, por exemplo "Também: React.js, ReactJS". O comparador ATS usa esses nomes ao procurar a competência no anúncio.
- **Sem categoria:** a competência não tem campo de categoria. A especificação previa o campo, mas não definia nenhum uso para ele: o comparador ATS, as dependências entre competências e a montagem do currículo usam só o nome e os outros nomes. Usar a categoria para agrupar o currículo obrigaria a criar e manter categorias que mudam de uma área para outra. Decisão: remover o campo para simplificar o cadastro.
- Nas experiências e nos projetos, a lista mostra só a contagem ("4 competências demonstradas").

- **Adicionar várias** abre um painel para colar uma lista, separada por vírgula, ponto e vírgula ou uma por linha. Antes de salvar, ele mostra quantas são novas e quais já existem. As que já existem não são repetidas. Também aparece no passo a passo.
- Mudar só os outros nomes não retira a aprovação de currículos, porque eles não aparecem no PDF.

## Sugestões do agente

A especificação diz que uma associação sugerida pelo agente fica pendente até a pessoa confirmar. As sugestões não aparecem mais no Perfil: cada uma vira uma notificação em [Notificações](05-notificacoes.md), com **Confirmar** e **Recusar**. Ao confirmar, a competência ou a nova evidência entra no perfil.

## Hierarquia

Aplica as regras de [Hierarquia](02-padroes-de-design.md#hierarquia) ao perfil:

- **Identificação** vira uma faixa compacta (avatar, nome em 22 px, título e, em uma linha, e-mail, telefone e localização com ícone, mais **Editar**). Sem título de bloco. Valores vazios aparecem em itálico ("Telefone não informado"). Em janelas estreitas os contatos descem para uma coluna.
- **Abas** não ficam mais dentro de um painel: cada uma tem uma linha de **resumo** à esquerda ("3 experiências, da mais recente para a mais antiga.") e a **única ação primária preenchida** à direita ("Adicionar experiência").
- **Experiências, Formação e Projetos** usam o mesmo item de linha do tempo, num só cartão com divisores: período e duração à esquerda (168 px), título em 16 px/600 e linha secundária em 14,5 px/500 no meio, botão de ícone **Editar** à direita. As atividades mostram 3 linhas e **Ver mais N** expande; linhas com `- ` aparecem como itens de lista, as demais como parágrafos. Abaixo de 800 px o período vai para cima do título.
- **Competências**: uma linha por competência, com o nome, os outros nomes e a quantidade de lugares, ordenadas da mais usada para a menos usada e depois por nome. A busca vale dentro da aba aberta. Na aba **Sem evidência**, cada linha tem o botão tracejado **Ligar a uma experiência ou projeto**.
- **Links e publicações** seguem o mesmo cartão de linhas, com ícone, título, selo do tipo, endereço e observação.
- **Complementares**: três cartões (Idiomas, Certificações, Trabalho voluntário) lado a lado quando há largura, cada um com título, contagem e **Adicionar**; cada item mostra o nome e, abaixo, o complemento.
- **Painel de edição em grupos** com divisor e rótulo em maiúsculas de 12 px, e campos curtos lado a lado (início e fim; ano e contexto; e-mail e telefone). A experiência tem os grupos **Cargo e empresa**, **Período**, **Atividades e realizações** e **Competências demonstradas**. Na seleção de etiquetas, as **marcadas** vêm primeiro e as demais ficam sob "Outras competências do perfil"; a busca com retorno ao campo continua valendo.
- Atividades e realizações são **um único campo**, uma por linha, com as abas **Editar** e **Prévia**. A descrição do projeto usa o mesmo campo. O painel de edição tem até 760 px.
- Uma linha só é item de lista quando começa com `- `. O app nunca acrescenta o marcador sozinho.

## Pontos em aberto

- Como tratar períodos de experiência sobrepostos.
- Se **Excluir** pede confirmação antes de remover o item.
- Se recusar uma sugestão impede o agente de sugerir de novo a mesma associação.
- Como sinalizar que uma edição no perfil afetou rascunhos de currículo em andamento.
