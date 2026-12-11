# Padrões de design

Padrões usados nas telas **Início** e **Candidaturas** do canvas de design. Este documento é um registro provisório: o design system formal será montado depois que as telas forem fechadas.

Os nomes entre crases são os nomes das variáveis CSS usadas nas telas do canvas. No app, eles viram propriedades do `global Theme` do Slint com o mesmo nome, sem o prefixo `--`. Os valores mudam por tema; a estrutura é a mesma.

## Princípios

- **Azul-marinho como base.** É a cor predominante nos dois temas: no fundo do modo escuro, e no menu e nos botões principais do modo claro.
- **Poucas cores com significado.** Vermelho só para prazos vencidos e verde só para oferta. As situações não têm uma cor cada.
- **Contraste alto no escuro.** O texto do modo escuro é branco ou quase branco, nunca cinza.
- **A próxima ação em primeiro lugar.** O que pede atenção vem antes do resto, com números grandes que levam aos itens.
- **Sem elementos decorativos.** Nada de degradês, emojis ou bordas coloridas só de enfeite.

## Cores

### Superfícies e texto

| Papel | Variável | Escuro | Claro |
| --- | --- | --- | --- |
| Fundo da página | `--bg` | `#0A1122` | `#F3F5F9` |
| Superfície (cards, tabela) | `--surface` | `#101A30` | `#FFFFFF` |
| Superfície rebaixada (cabeçalho da tabela, itens) | `--surface2` | `#0C1529` | `#F5F7FB` |
| Hover de linhas e botões | `--hover` | `#16233F` | `#EEF2F9` |
| Fundo de campo | `--input` | `#0A1324` | `#FFFFFF` |
| Borda | `--border` | `#22304F` | `#DCE2EC` |
| Borda forte (campos, botões secundários) | `--border-strong` | `#33456D` | `#C5CEDD` |
| Texto principal | `--text` | `#FFFFFF` | `#0D1830` |
| Texto secundário | `--muted` | `#DDE4F1` | `#46536B` |
| Texto terciário, placeholders | `--faint` | `#C2CCDF` | `#56627A` |

### Menu lateral

| Papel | Variável | Escuro | Claro |
| --- | --- | --- | --- |
| Fundo | `--side` | `#070D1B` | `#0E1B3D` |
| Texto ativo | `--side-text` | `#FFFFFF` | `#FFFFFF` |
| Texto dos itens | `--side-muted` | `#D3DBEA` | `#C3CDE3` |
| Hover | `--side-hover` | `#111B33` | `#16264F` |
| Item ativo | `--side-active` | `#1A2A55` | `#26407F` |
| Borda | `--side-border` | `#16213A` | `#1A2A55` |

O menu é escuro nos dois temas.

### Ação e destaque

| Papel | Variável | Escuro | Claro |
| --- | --- | --- | --- |
| Botão principal | `--primary` | `#2A5FE8` | `#1D3B8F` |
| Hover do botão principal | `--primary-hover` | `#3A6CF0` | `#243F9C` |
| Texto sobre o botão principal | `--on-primary` | `#FFFFFF` | `#FFFFFF` |
| Links e destaques em azul | `--link` | `#A9C2FF` | `#1F44B8` |
| Contorno de foco | `--focus` | `#A9C2FF` | `#1F44B8` |
| Fundo de ícone informativo | `--info-bg` | `rgba(110,150,255,.16)` | `#E8EFFD` |
| Aviso do agente: fundo | `--banner-bg` | `#12204A` | `#E9EEFB` |
| Aviso do agente: borda | `--banner-border` | `#2B4385` | `#C3D0F2` |

### Cores com significado

| Significado | Variável | Escuro | Claro | Onde |
| --- | --- | --- | --- | --- |
| Vencido | `--danger` | `#FFA3A3` | `#B42318` | Prazo vencido, card "Ações vencidas" |
| Vencido: fundo do ícone | `--danger-bg` | `rgba(255,107,107,.14)` | `#FDECEA` | Ícone do card "Ações vencidas" |
| Erro que bloqueia | `--danger` e `--danger-bg` | os mesmos | os mesmos | Avisos de legibilidade reprovada, falha ao gerar o PDF e falha na restauração, e o botão de exclusão. Fora isso, o vermelho continua reservado para atrasos. |
| Oferta | `--ok` | `#5AD3A6` | `#0E7A52` | Situação **Oferta** e seu ícone |
| Citado na vaga | `--job` | `#FFD27A` | `#7A4E00` | Texto das competências citadas na vaga e ainda não marcadas (Montagem de currículo) |
| Citado na vaga: fundo | `--job-bg` | `rgba(245,184,61,.14)` | `#FFF3D6` | Fundo dessas etiquetas; no hover, `--job-bg-hover` (`rgba(245,184,61,.24)` / `#FFE9B8`) |
| Citado na vaga: borda | `--job-border` | `#C98F1C` | `#B57A0C` | Borda dessas etiquetas |

### Paleta dos gráficos

As cores dos gráficos seguem uma ordem fixa, validada para daltonismo nos dois temas:

| Ordem | Cor | Escuro | Claro | Uso atual |
| --- | --- | --- | --- | --- |
| 1 | Azul | `#338CED` | `#257DE0` | Salva / Candidaturas cadastradas |
| 2 | Laranja | `#E76624` | `#F47230` | Em preparação / Currículos gerados |
| 3 | Verde-água | `#00A888` | `#00B894` | Enviada / Etapas e retornos registrados |
| 4 | Amarelo | `#D28E05` | `#F2A600` | Em processo |
| 5 | Rosa | `#E24D8B` | `#EE7FAC` | Oferta |

- As cores são atribuídas sempre nessa ordem, nunca sorteadas.
- No modo claro, as cores 2 a 5 têm menos de 3:1 de contraste com o fundo branco. Por isso todo gráfico mostra os valores em texto: legenda com valores e balão ao passar o mouse.
- Textos e valores dos gráficos usam as cores de texto, nunca a cor da série.
- Ponto em aberto: os dois gráficos do Início reaproveitam as mesmas cores com significados diferentes.

## Tipografia

| Uso | Fonte | Tamanho | Peso |
| --- | --- | --- | --- |
| Título da tela | Space Grotesk | 30 px, espaçamento −0,4 px | 600 |
| Número de destaque (cards) | Space Grotesk | 48 px, altura de linha 1 | 600 |
| Números da legenda e de contagem | Space Grotesk | 15–18 px | 600–700 |
| Nome do produto | Space Grotesk | 18 px | 600 |
| Título de bloco | Inter | 16 px | 600 |
| Texto padrão, botões, campos | Inter | 14 px | 500–600 |
| Texto secundário | Inter | 13–13,5 px | 400–500 |
| Rótulos pequenos, eixos dos gráficos | Inter | 12–12,5 px | 500–600 |
| Cabeçalho da tabela, grupo do menu | Inter | 11,5–12 px, maiúsculas, espaçamento 0,4–0,6 px | 600 |

- Números em tabelas e legendas usam algarismos de largura fixa (`font-variant-numeric: tabular-nums`).
- O logo é o símbolo oficial em SVG (a letra "a" e o ponto), com 24 × 16 px, centralizado num quadrado de 36 px com cantos de 9 px e fundo `--side-active`, seguido do nome "Apply Nook" em Space Grotesk 18 px. No menu, as duas partes usam `--side-text` (branco). O arquivo permite cores separadas pelas variáveis `--an-letter` e `--an-dot`. O SVG é decorativo (`aria-hidden`), porque o nome ao lado já identifica o app.

## Espaçamento e forma

| Item | Valor |
| --- | --- |
| Margem do conteúdo | 32 px no topo e de 20 a 40 px nas laterais, conforme a largura |
| Espaço entre blocos da tela | 24 px |
| Espaço entre cards de uma grade | 16 px |
| Espaçamento interno dos cards | 22–24 px |
| Largura do menu lateral | 248 px |
| Raio de cards, tabela e avisos | 12 px |
| Raio de botões, campos e itens do menu | 8 px |
| Raio de quadros de ícone | 10 px (44 px) ou 8–9 px (36 px) |
| Raio de abas e etiquetas | totalmente arredondado |

## Hierarquia

Regras da refatoração de Perfil, Candidaturas e Detalhe (dez/2026), aprovadas no canvas e implementadas no app. Onde diferem dos valores das seções acima, valem estas.

**Princípio:** no modo escuro `--text`, `--muted` e `--faint` são quase brancos, então a cor não carrega hierarquia. Ela vem de **tamanho, peso e espaço**.

| Nível | Uso | Estilo |
| --- | --- | --- |
| 1 | Título da tela | Space Grotesk 30 px, 600 |
| 2 | Identidade da página (nome do perfil) e título de painel lateral | Space Grotesk 20–22 px, 600 |
| 3 | Título de item de lista, título de grupo | Inter 16 px, 600 |
| 4 | Linha secundária do item (empresa, instituição) | Inter 14,5 px, 500 |
| 5 | Corpo | Inter 14 px, 400, linha 1,55–1,6 |
| 6 | Apoio (período, duração, "Também: …") | Inter 13 px, `--muted` |
| 7 | Rótulo de grupo | Inter 12 px, maiúsculas, 600 |

**Contêineres**

- No máximo dois níveis: fundo da tela e um cartão. Item de lista é **linha com divisor** dentro do cartão da lista, nunca cartão dentro de cartão.
- O título da seção não repete o nome da aba ou do bloco que a contém. Se precisar de contexto, usa uma linha de resumo (`--muted`, 14 px) à esquerda da barra de ferramentas.

**Ações**

- **Primária** (preenchida): uma por área, a ação de criar da seção ("Adicionar experiência").
- **Secundária** (contorno): ação do bloco que não é a principal ("Adicionar várias", "Editar" da identidade).
- **Discreta** (botão de ícone sem borda, borda no hover): editar um item de lista. Sempre com `aria-label` com o nome do item.
- **Destrutiva**: nunca ao lado de ações comuns no cabeçalho. Fica no rodapé do painel lateral, à esquerda e separada, ou num menu "⋯".

**Divulgação progressiva**

- Listas de marcadores mostram 3 itens e **Ver mais N** (`aria-expanded`).
- Seleção por etiquetas separa **marcadas** (no topo) das **outras** (abaixo), em vez de uma lista única.
- Formulários longos em painel lateral são divididos em **grupos** com rótulo de 12 px e divisor; campos curtos pares (início e fim, ano e contexto) ficam lado a lado.

**Item de linha do tempo** (Experiências, Formação, Projetos): coluna esquerda de 168 px com o período e a duração, coluna central com título, linha secundária, marcadores e etiquetas, botão de editar à direita. Abaixo de 760 px de largura o período vai para cima do título.

## Componentes

### Botões

| Tipo | Aparência | Uso |
| --- | --- | --- |
| Principal | Fundo `--primary`, texto branco, 44 px de altura, peso 600 | Uma ação principal por bloco ("Adicionar candidatura", "Revisar cadastro") |
| Secundário | Contorno `--border-strong`, fundo transparente, 40 px | Ações alternativas ("Cancelar pedido") |
| Link | Texto `--link`, peso 600, sem fundo | Ações leves ("Limpar filtros", "Ver todas") |

### Campos

- 44 px de altura, contorno `--border-strong`, raio de 8 px.
- Sempre com rótulo visível acima do campo. A busca tem rótulo oculto para leitores de tela e um ícone de lupa.
- Campos de data colocam a `/` sozinhos ao digitar (`03/2022`, `05/12/2026`) e aceitam só números. Digitar `3/` completa para `03`. O erro de data inválida só aparece depois que a pessoa termina de digitar ou sai do campo.
- Campos só de ano aceitam até 4 dígitos. Num campo de uma linha, o texto desliza para o cursor ficar sempre visível.
- Placeholders com um exemplo real (ex.: "Ex.: Desenvolvedor Back-end Pleno").

### Menu lateral

- Itens com 44 px de altura, ícone de 18 px e texto de 14 px.
- Item ativo com fundo `--side-active`. Itens sem contadores, menos **Notificações** (veja Contador do menu).
- O menu não tem mais seletor de tema. Ele fica em Configurações (veja Seletor de tema).

### Card de número (Início)

- Linha de cima: quadro de ícone de 44 px, nome à direita do ícone e seta no canto direito.
- Embaixo: o número em 48 px.
- O card inteiro é um link. No hover, o fundo e a borda ficam mais fortes e a seta fica azul.
- Grade de 4 colunas, que vira 2×2 quando o conteúdo tem menos de cerca de 820 px.

### Aviso do agente

- Não é mais usado no Início. Os pedidos dos agentes ficam em [Notificações](05-notificacoes.md), no cartão de notificação.

### Abas de situação

- Botões em formato de pílula com nome e contagem.
- A aba ativa tem fundo `--surface` e borda `--border-strong`, e a contagem fica em `--link`.

### Filtros de próxima ação

- Botões com contorno e raio de 8 px, 36 px de altura, com nome e contagem.
- O filtro ativo fica preenchido com `--primary` e texto branco.
- O grupo começa com o rótulo "Próxima ação".

### Tabela de candidaturas

- Grade de 5 colunas: Vaga, Situação, Próxima ação, Currículo, Atualizada.
- Cabeçalho em `--surface2`, em maiúsculas e 12 px.
- Linhas separadas por `--border`, com hover em `--hover`.
- Dentro de uma caixa com rolagem horizontal quando a tela é estreita (largura mínima de 1000 px).

### Situação e etapas

- Texto da situação em 13,5 px, na cor de texto padrão.
- Etiqueta X/Y: pílula de 22 px de altura com fundo `--hover`, borda `--border`, texto `--muted` em 12 px.
- Oferta: texto em `--ok`, peso 700, com ícone de dinheiro de 24 px em `--ok` quando todas as etapas estão concluídas.
- Encerrada: texto em `--muted`, com ícone de check de 18 px em `--muted`.
- Vale para toda tabela que lista candidaturas: a lista de Candidaturas e as Arquivadas. Não usar as barras de progresso nessas tabelas.

### Gráficos

- Ficam dentro de cards (`chart-card`) com título e, quando fizer sentido, um link "Ver todas".
- Pizza: fatias separadas por 2,5 px da cor da superfície, sem número dentro das fatias e legenda sempre abaixo.
- Linhas: traço de 2 px com pontas arredondadas, grade horizontal em `--border` e eixos em `--border-strong`. Os rótulos dos eixos ficam fora do gráfico, em 12 px, e a legenda fica acima.
- Ao passar o mouse: na pizza, a fatia e o item da legenda em foco são destacados juntos, nos dois sentidos. A fatia mantém a cor, o item ganha fundo `--hover` e nome em negrito, e as demais fatias ficam com 35% de opacidade e os demais itens com 45%; nas linhas, aparecem a linha vertical, os pontos (4,5 px de raio com contorno da superfície) e um balão com os valores.
- Lado a lado, em proporção 3/8 e 5/8. Em telas estreitas, um embaixo do outro.

### Painel (Detalhe da candidatura)

- Card com espaçamento interno de 22–24 px, título de 16 px e ações no canto direito do cabeçalho.
- Duas colunas em proporção 5/8 e 3/8, empilhadas abaixo de cerca de 900 px.

### Lista de etapas

- Número da etapa em círculo de 28 px: com contorno quando pendente, preenchido com `--primary` quando concluída e com contorno `--link` quando é a atual.
- Etapa atual com fundo `--info-bg` e rótulo "ATUAL" em `--link`.
- Caixa de seleção de 20 px à direita, com rótulo ligado ao nome da etapa.

### Foco do teclado em diálogos e painéis

- Com um diálogo ou painel lateral aberto, o Tab e o Shift+Tab circulam só pelos controles dele e nunca alcançam a página atrás. Ao abrir, o foco entra no diálogo.

### Painel lateral (drawer)

- Abre pela direita sobre um fundo escurecido e desfocado (desfoque de 4 px).
- A borda esquerda do painel coincide com a divisória entre a coluna principal e a lateral da tela, no meio do espaço entre elas, e o painel vai até a borda direita da janela. Quando as colunas estão empilhadas ou sobra pouco espaço (menos de 360 px), o painel usa até 560 px de largura.
- Com o painel aberto, a página por trás não rola: a rolagem do mouse fica restrita ao corpo do painel.
- Cabeçalho com título (Space Grotesk 20 px), contexto e botão de fechar; corpo com rolagem própria; rodapé fixo com resumo, **Cancelar** e a ação principal.
- Clicar no fundo, no botão de fechar ou apertar Esc fecha sem salvar.
- Usado para editar listas com mais de um campo por item, como as etapas.

### Item editável (Gerenciar etapas)

- Recolhido por padrão: o cabeçalho é um botão com número, título, resumo (estado e data) e uma seta que gira ao expandir. Ao lado, botões de ícone de 36 px para subir, descer e remover.
- Expandido, mostra os campos abaixo do cabeçalho. O botão indica o estado aos leitores de tela (`aria-expanded`).
- Só um item expandido por vez (acordeão).
- A opção de conclusão fica no fim dos campos, em um quadro próprio com caixa de seleção, rótulo "Etapa concluída" e uma dica que explica quando ela está disponível.
- Comentários aparecem na lista de etapas em itálico, com ícone de balão.
- Botões indisponíveis ficam com 35% de opacidade e cursor de bloqueio.
- O botão de adicionar fica no fim da lista, com borda tracejada e a largura toda.

### Área de clique da etapa

- Cada item da lista de etapas tem, à direita, uma área invisível de pelo menos 136 px de largura e da altura do item, que vai do rótulo "Atual" até a borda. Essa área contém a caixa de seleção e é a única parte do item que muda o estado.

### Janela de diálogo

- Centralizada, com até 480 px de largura, cantos de 14 px e o mesmo fundo escurecido e desfocado do painel lateral. Também trava a rolagem da página.
- Cabeçalho com quadro de ícone, título (Space Grotesk 20 px), contexto em `--link` e botão de fechar; texto explicativo; campos; rodapé com a ação secundária e a principal à direita.
- O primeiro campo recebe o foco ao abrir. Esc, um clique fora ou o botão de fechar equivalem à ação secundária.

### Caixa de seleção bloqueada

- Quando uma ação não é permitida pela regra de ordem, a caixa fica desabilitada (45% de opacidade) e a regra aparece em texto visível no topo do painel.

### Linha do tempo

- Coluna de data (56 px, alinhada à direita), marcador circular de 12 px com contorno `--link` e uma linha vertical de 2 px em `--border` ligando os eventos.
- Título do evento em 14 px, peso 600, e origem em 13 px, `--muted`.

### Selos

- Pílula de 24 px: azul (`--info-bg` e `--link`) para o estado ativo ("Enviada") e neutra (`--hover` e `--muted`) para o histórico ("Substituída").

### Botão de exclusão

- Botão secundário com texto e ícone em `--danger` e hover com fundo `--danger-bg`.

### Abas de seção (Perfil)

- Linha de abas sobre uma borda inferior `--border`. Cada aba tem 48 px de altura, nome em 14,5 px e a contagem ao lado.
- A aba ativa tem texto em peso 600, contagem em `--link` e uma barra de 3 px em `--link` sobre a borda.
- Contador de pendências: pílula de 20 px preenchida com `--primary`.
- São diferentes das abas de situação da lista, que têm formato de pílula. As abas de seção trocam de conteúdo; as pílulas filtram uma lista.
- Seguem o padrão de abas para leitores de tela (`tablist`, `tab`, `tabpanel`) e para teclado (setas, Home, End).

### Item de seção (experiência, formação, projeto)

- Card em `--surface2` com borda `--border`, raio de 10 px e espaçamento interno de 16–18 px.
- Título em 15 px (peso 600), organização em 14 px e período em 13 px `--muted`. **Editar** como link no canto superior direito.
- Blocos internos com rótulo em maiúsculas de 12 px ("ATIVIDADES", "REALIZAÇÕES") e lista com marcadores.

### Etiqueta de competência

- Pílula de 26 px de altura com contorno `--border-strong`, texto de 12,5 px e sem cor de preenchimento.

### Etiqueta "na vaga" (seleção de competências)

- Uma competência citada na vaga e ainda não marcada usa o âmbar do significado "citado na vaga": fundo `--job-bg`, borda `--job-border`, texto `--job` em peso 600 e ícone de alvo antes do nome. A etiqueta não leva texto extra.
- Para leitores de tela, a etiqueta inclui "(citada na vaga)" em texto oculto.
- O âmbar foi escolhido por se destacar do azul da interface, principalmente no tema escuro, sem usar o vermelho (reservado para atrasos) nem o verde (reservado para oferta).
- Quando a competência é marcada, o destaque e o ícone saem e a etiqueta fica igual às outras selecionadas (fundo `--info-bg`, borda `--link` e ✓). O âmbar indica só o que ainda falta considerar.
- A cor nunca aparece sozinha: o ícone de alvo acompanha o destaque, e o botão de ajuda explica o significado.
- Contraste: texto 9,2:1 no escuro e 6,5:1 no claro; borda de 3,3:1 ou mais sobre o fundo nos dois temas.

### Botão de ajuda com dica

- Botão redondo de 32 px com "?", na cor do destaque que ele explica (no caso da vaga: `--job-bg`, `--job-border` e `--job`). Fica na mesma linha do controle relacionado, logo à direita. Na montagem, é a barra de busca de competências.
- Ao passar o mouse ou ao receber foco pelo teclado, mostra uma dica acima do botão: caixa de até 280 px com fundo `--surface`, borda `--border-strong`, sombra e seta apontando para o botão.
- A dica é ligada ao botão por `aria-describedby` e tem `role="tooltip"`, para leitores de tela lerem o texto junto com o nome do botão ("O que significa o destaque").
- A dica explica o significado em uma ou duas frases. Ela não deve trazer ações nem links, porque some quando o mouse sai.

### Cartão de notificação

- Cartão `--surface` com borda `--border`: iniciais do agente num quadro de 40 px, linha de topo com o tipo em caixa alta e `--link`, o agente e a hora, título de 15,5 px e explicação.
- Cadastro com registro parecido: duas caixas lado a lado, **Pedido do agente** e **Registro parecido**, que empilham em telas estreitas. A proposta do agente aparece numa linha com o ícone de conector.
- Ações: a principal em botão principal, a alternativa em botão secundário e o cancelamento em botão de link.
- Resolvida: fundo `--surface2`, sem ações, com o resultado ao lado de um visto e um link para o que mudou.

### Contador do menu

- Pílula de 22 px com fundo `--side-text` e número `--side`, à direita do item **Notificações**. Texto oculto " pendentes" para leitores de tela. Some quando não há pendências.

### Formulário em painel lateral

- Campos empilhados com rótulo acima, em 13 px `--muted`. Obrigatórios marcados com * em `--danger`.
- Erro: borda do campo em `--danger` e mensagem em 12,5 px abaixo do campo.
- Dica: texto de 12,5 px `--muted` abaixo do campo.
- Seleção múltipla por etiquetas: pílulas de 36 px com contorno, que ao serem marcadas ganham fundo `--info-bg`, borda `--link` e um ✓.
- Rodapé: **Excluir** (botão de exclusão) à esquerda, **Cancelar** e a ação principal ("Adicionar" ou "Salvar alterações") à direita.
- Criação rápida dentro de uma seleção: etiqueta tracejada em `--link` com "+" ao fim da lista ("+ Nova competência").

### Painel sobreposto

- Um segundo painel lateral, mais estreito (até 460 px), abre sobre o primeiro para uma tarefa curta ligada a ele.
- O painel de baixo fica coberto por um véu escuro e não pode ser usado até o de cima fechar.
- Fechar o painel de cima devolve a pessoa ao de baixo, com o que já estava preenchido.

### Linha de link

- Card com quadro de ícone de 40 px, título, selo neutro com o tipo, endereço como link e observação em `--muted`.

### Valor vazio

- "Não informado" e "Sem evidência" em `--muted` e itálico. Nunca em cor de alerta.

### Item selecionável (Montagem de currículo)

- Linha com caixa de seleção à esquerda, título, dados de apoio em `--muted` e, quando houver, o motivo da sugestão com o ícone de brilho em `--link`.
- A área de clique da seleção cobre a caixa e o texto. À direita ficam os botões de 36 px: ajustar o texto (lápis), subir e descer. Os botões de mover ficam desabilitados nas pontas.
- Selecionado: fundo `--surface2` e borda `--border-strong`. Não selecionado: fundo transparente, borda `--border` e título com peso 500.
- O campo de texto aberto fica dentro da própria linha, recuado para alinhar com o título, e começa com uma linha de fatos bloqueados (ícone de cadeado).

### Campo de busca

- Campo de 44 px com lupa à esquerda e, quando há texto, botão de limpar à direita. Largura máxima de 420 px.
- Linha de apoio abaixo do campo, anunciada a leitores de tela, com a quantidade de resultados e o que o Enter vai fazer.
- Sem resultado: texto em `--muted` e itálico, com um link para o lugar onde o item pode ser criado.
- Toda busca que serve para escolher itens segue a **busca ping-pong**, descrita abaixo.

### Busca ping-pong

Padrão para escolher vários itens de uma lista com busca. A pessoa vai da busca até o resultado e volta para a busca, como uma bola de pingue-pongue, sem precisar clicar no campo nem apagar o texto entre uma escolha e outra.

**Quando usar:** listas em que a pessoa marca vários itens em sequência, como competências na montagem do currículo. Também vale para etiquetas, vínculos de evidência e listas longas de seleção. Não use em buscas que só filtram uma lista para leitura, sem marcar itens. Nesses casos, o filtro continua até a pessoa apagá-lo.

**Comportamento:**

1. A pessoa digita no campo e a lista mostra só os resultados.
2. Ela escolhe um resultado com **Enter**, que marca o primeiro resultado ainda não marcado, ou com um clique em qualquer resultado.
3. O item é marcado ou desmarcado. O clique alterna o estado do item, então também serve para desmarcar.
4. A busca é apagada e a lista volta a mostrar todos os itens.
5. O foco volta para o campo de busca, pronto para a próxima digitação.

**Regras:**

- O retorno só acontece quando havia texto na busca. Sem filtro, clicar em um item só marca ou desmarca, e o foco fica no item.
- O botão de limpar também devolve o foco ao campo. **Esc** apaga a busca sem sair do campo.
- A busca nunca altera a seleção sozinha. Itens marcados e escondidos pelo filtro continuam marcados.
- A linha de apoio abaixo do campo explica o ciclo ("Enter ou um clique marcam a competência e trazem você de volta para a busca, já limpa") e, durante a busca, diz qual item o Enter vai marcar.
- Se não houver resultado, nada é marcado e o foco fica no campo.

**Implementação:** o campo guarda uma referência ao elemento (`ref`). Depois de marcar o item e limpar o texto, a tela devolve o foco ao campo no ciclo seguinte de renderização (`setTimeout` de 0 ms), para o foco não se perder enquanto a lista é redesenhada. Se a referência tiver sido recriada, a tela procura o campo pelo `id`.

**Onde já está:** busca de competências na [Montagem de currículo](10-montagem-de-curriculo.md).

### Lista de requisitos da vaga

- Cada linha tem ícone de 20 px, tipo em maiúsculas pequenas, trecho da vaga entre aspas, situação em negrito e detalhe em `--muted`.
- Ícones por situação: círculo com marca (Na seleção, em `--link`), círculo meio cheio (Em parte), círculo vazio (Fora da seleção), círculo tracejado (Sem evidência no perfil) e ponto de interrogação (Revisar por conta própria). As outras situações usam `--muted`; o texto da situação sempre acompanha o ícone.

### Folha de prévia

- Fundo branco e texto quase preto nos dois temas, porque representa o documento. Borda `--border` e sombra leve.
- Uma coluna. Nome em 19 px, seções com título em maiúsculas de 11 px e linha divisória cinza, itens em 12–12,5 px.

### Coluna lateral fixa

- A coluna de apoio acompanha a rolagem (`position: sticky`, 24 px do topo) e rola por dentro quando passa da altura da janela.
- Abaixo de cerca de 980 px de área de conteúdo, a coluna passa para baixo da principal e deixa de ser fixa.

### Botão de informação

- Botão redondo de 32 px com "i" em itálico, borda `--border-strong` e letra `--link`, ao lado do título da tela. No hover, a borda fica `--link`.
- Abre um painel lateral com a explicação, em vez de deixar textos de apoio fixos na tela. Nome acessível descritivo (ex.: "Como funcionam os dados e as permissões") e `aria-haspopup="dialog"`.
- Diferente do botão de ajuda com dica (?): a dica é curta e aparece ao passar o mouse; o botão de informação abre conteúdo mais longo ao clicar.

### Seletor de tema

- Dois botões com ícone e texto ("Escuro" com lua, "Claro" com sol) dentro de um contorno de 1 px com cantos de 8 px, 260 px de largura. Cada botão marca o estado com `aria-pressed`.
- Fica só na aba Geral de Configurações. Usa as cores do conteúdo: contorno `--border-strong`, texto `--muted`, hover `--hover`, e o selecionado com fundo `--side-active` e texto branco, como era no menu.

### Seletor de estado do protótipo

- Caixa com borda tracejada no topo da tela, com o rótulo "Simular … (só no protótipo)" e botões em formato de pílula, ou uma caixa de seleção.
- Serve para revisar no canvas os estados que dependem de algo externo: resultado da análise, estado do serviço MCP e falha na restauração.
- Não faz parte do aplicativo e sai na implementação.

### Aviso de situação

- Faixa com ícone, título em negrito e explicação, no topo do conteúdo. Usa `role="status"`.
- Informativo: fundo `--banner-bg`, borda `--banner-border` e ícone `--link`. Erro que bloqueia: fundo `--danger-bg`, borda e ícone `--danger`.

### Marcas de mudança (Revisão de currículo)

- Item novo ou com texto ajustado: borda `--link` e barra interna de 3 px à esquerda, mais um selo com o nome da mudança.
- Etiqueta nova: borda e texto `--link` com "· nova". Etiqueta removida: borda tracejada, texto `--muted` riscado e "· removida".
- A caixa **Destacar no rascunho** liga e desliga todas as marcas.

### Linha de fonte

- Ícone de link e "Fonte: Perfil › seção › item", em 12,5 px e `--muted`, no pé de cada item do rascunho.

### Referência copiável

- Código em fonte monoespaçada dentro de uma caixa com borda tracejada e o botão **Copiar**, que muda para **Copiada** (ou **Copiado**) depois do clique.
- Usado na referência da revisão e nos comandos de conexão do MCP.

### Apontamento por requisito (Análise e download)

- Grade com ícone de 20 px e corpo: tipo em caixa alta, classificação em negrito, trecho da vaga entre aspas e uma lista de pares rótulo e valor (No PDF, O que falta, Motivo, Ação sugerida).
- Ícones por classificação: **Coberto** círculo com visto em `--link`; **Parcial** círculo meio preenchido; **Ausente no PDF** círculo tracejado com traço; **Depende de revisão** círculo com interrogação. As três últimas são neutras. O nome da classificação sempre aparece.

### Lista de verificações

- Itens com ícone de 18 px: visto em `--link` (aprovado), triângulo neutro (aviso) e X em `--danger` (falha, em negrito). Cada ícone tem um texto oculto para leitores de tela ("Aprovado:", "Aviso:", "Falha:").
- Uma nota opcional em `--muted` explica a causa ou a ação.

### Etapas de progresso

- Lista numerada com círculos de 24 px: concluída preenchida com `--primary`, atual com borda e número `--link` e texto em negrito, futura neutra, falha com borda e texto `--danger`.
- Cada etapa diz o estado para leitores de tela ("concluída", "em andamento").
- Usada na instalação do serviço MCP e na restauração.

### Janela do sistema simulada

- Diálogo marcado com "Janela do sistema (simulada)" para representar o seletor de pasta do sistema operacional no protótipo. Na implementação, é o diálogo nativo.

### Cartão de conexão (Agente e MCP)

- Ícone com as iniciais do cliente, nome, estado e último acesso, e a ação **Conectar** ou **Revogar acesso**.
- Conectado: as permissões como caixas de seleção em grade, com uma nota quando nenhuma está marcada ou quando retirar uma permissão cancelou pedidos.
- O ícone do cliente ocupa o quadro de 40 px: ícone do app Claude sem moldura, e símbolo da OpenAI preto num quadro branco com borda `--border-strong`, nos dois temas. Ícones de marcas de terceiros são usados sem alterar cor nem proporção.

### Estado na fila

- Marcador de 8 px antes do nome: preenchido em `--link` para Em execução e Concluído, só a borda em `--link` para Pendente, e só a borda neutra para Falha de geração e Cancelado. O nome do estado sempre aparece.

### Mensagem de confirmação de ação

- Faixa informativa com ícone de visto, o resultado da ação, um link para o próximo passo quando houver e **Fechar**. Usada em Arquivadas ao recuperar ou excluir.

## Ícones

- Ícones de traço (contorno, sem preenchimento), com 1,8–2 px de espessura e pontas arredondadas.
- Tamanhos: 14 px no seletor de tema, 16–18 px em botões e no menu, 22 px em quadros de 44 px, 24 px no ícone de oferta.
- Os ícones herdam a cor do texto ao lado. Ícones decorativos ficam ocultos para leitores de tela. Ícones que carregam informação, como os de oferta e de encerrada, têm descrição.

## Acessibilidade

- Contraste mínimo de 4,5:1 para texto, inclusive rótulos pequenos.
- Áreas clicáveis com pelo menos 44 px, ou 36 px em filtros compactos.
- Foco visível: contorno de 2 px em `--focus`, com 2 px de afastamento.
- Elementos reais para cada ação: links para navegar, botões para agir, campos com rótulo.
- Abas e filtros indicam o item selecionado para leitores de tela (`aria-pressed`). O item de menu ativo usa `aria-current="page"`.
- Gráficos têm descrição textual com todos os valores. A legenda com números funciona como tabela.
- Cor nunca é o único sinal: prazo vencido tem o texto "Vencida há 2 dias", e oferta e encerrada têm ícone e nome.

## Responsividade

- O conteúdo é fluido e foi desenhado para janelas de 1280 a 1440 px de largura.
- O menu lateral fica fixo na altura da janela a partir de 820 px de largura; só o conteúdo rola.
- O menu lateral passa para cima do conteúdo quando não há espaço ao lado.
- Cards do Início: 4 colunas, ou 2×2 abaixo de cerca de 820 px de área de conteúdo.
- Gráficos: lado a lado, ou empilhados abaixo de cerca de 860 px.
- Legenda da pizza: 1 coluna, ou 2 quando o card tem mais de 640 px.
- Tabela: rolagem horizontal dentro da própria caixa.

## Textos

- Português do Brasil, frases curtas, em segunda pessoa implícita ("Você teve atividade em 8 delas").
- Datas por extenso e relativas quando ajudam: "Hoje, 15:00", "Ontem", "Vencida há 2 dias", "Sex, 5 dez".
- Botões com verbo no infinitivo: "Adicionar candidatura", "Revisar cadastro", "Limpar filtros".
- Nomes das situações iguais aos da especificação: Salva, Em preparação, Enviada, Em processo, Oferta, Encerrada.
