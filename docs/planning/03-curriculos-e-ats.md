# Currículos e análise ATS

## Fluxo do currículo

1. Selecionar a candidatura e a versão da descrição da vaga, quando disponível.
2. Quando houver descrição, identificar requisitos explícitos, preferências e possíveis dependências. Guardar o trecho da vaga que fundamenta cada requisito explícito.
3. Selecionar no perfil as experiências, projetos e competências mais relevantes. A pessoa ou o agente pode adaptar a redação e a ordem de apresentação preservando cargos, datas, resultados e demais fatos.
4. Mostrar o rascunho, as fontes e as lacunas à pessoa. A geração inicial exige aprovação humana de uma revisão. Se a pessoa editar o conteúdo aprovado, a nova versão volta à revisão.
5. Gerar o PDF e analisar o texto extraído do arquivo. A jornada assistida pode processar o pedido em segundo plano. Na primeira geração apta da revisão atual de uma candidatura ativa, aplicar as [regras de envio presumido](02-candidaturas-e-perfil.md#documentar-o-envio). Salvar o resultado da verificação associado à geração.
6. Na interface, apresentar a análise do PDF disponível para salvar. Se houver melhorias, abrir uma revisão do rascunho e gerar outro PDF após a aprovação. A pessoa escolhe nome e destino quando o [estado da verificação](#estado-da-verificação-e-download) permite o download.
7. Completar o registro com a data, o canal e os detalhes de como a pessoa enviou o currículo. A versão gerada já aparece associada a esse registro.

Com uma candidatura sem descrição, a pessoa pode montar o currículo manualmente e usar os testes de legibilidade. A comparação de conteúdo fica disponível quando houver uma descrição.

## Montagem manual a partir do perfil

No detalhe da candidatura, **Criar currículo para esta vaga** abre uma seleção de experiências, projetos, formação, competências e dados de contato do perfil. A pessoa escolhe os itens, ajusta o texto e a ordem e salva o rascunho. Os itens selecionados mantêm a referência ao perfil. A revisão, a aprovação e a geração do PDF seguem o mesmo fluxo do rascunho criado pelo agente.

## Piloto de sugestões por regras locais

- Detectar competências técnicas citadas na descrição da vaga, usando os nomes e equivalências conhecidas. Procurar essas competências entre os itens confirmados do perfil e priorizar experiências ou projetos vinculados a elas.
- Mostrar por que cada item foi sugerido, com o trecho da vaga e o item do perfil. Por exemplo, se o anúncio cita Spring Boot e PostgreSQL e um projeto do perfil está associado a ambas as tecnologias, sugerir esse projeto.
- A pessoa decide quais sugestões incluir e pode selecionar qualquer outro item do perfil. Com poucas evidências ou termos ambíguos, mostrar somente as correspondências sustentadas pelos dados disponíveis e oferecer a seleção manual.
- Testar o piloto com anúncios de tecnologia em `pt-BR` e `en-US`. O objetivo é reduzir o tempo de seleção e o retrabalho, mantendo sugestões relevantes e fielmente apoiadas pelo perfil.

## Ciclo de vida do arquivo

- Cada geração identifica a revisão, a versão do anúncio usada quando houver, o hash SHA-256 do PDF e as versões do motor, do template, das fontes e das regras de análise. Cada relatório identifica a geração e o PDF de que extraiu evidências.
- A geração em segundo plano guarda o relatório e os metadados e libera os bytes do PDF. O resultado vale para o PDF já analisado. Para baixar depois, o desktop recria o arquivo a partir da mesma revisão e guarda uma geração com a análise dos novos bytes. O resultado mostrado pelo MCP orienta a pessoa sobre o que aconteceu em segundo plano. A autorização para salvar vem da verificação do arquivo disponível no desktop. A ação de salvar usa exatamente os bytes dessa geração.
- Quando o hash mudar, a interface identifica a nova geração. Se a legibilidade, a cobertura ou a disponibilidade da análise mudar, a pessoa vê o novo resultado antes de escolher se quer salvar, conforme as regras de download.
- Após salvar, registrar a geração, o hash e o nome do arquivo, mantendo o PDF apenas no destino escolhido. Cancelar o download libera os bytes e preserva a versão aprovada, os resultados de análise e o registro de envio presumido. A pessoa pode corrigir esse registro se o envio não ocorrer.
- Ao documentar um envio, a pessoa pode indicar qual geração baixada enviou. Se ela identificar só a revisão ou um arquivo externo, o histórico registra a referência que ela efetivamente informou.

### Concluir ou recuperar um download

- Revalidar o resultado e os bloqueios da revisão e de sua origem de correção na finalização do download, após a escolha do destino. Se uma reprovação registrada durante o diálogo tornar o arquivo inelegível, interromper a gravação final e mostrar o novo estado. Verificação e publicação da reprovação devem compartilhar a mesma coordenação local usada para finalizar o arquivo.
- Preparar a gravação num arquivo temporário no destino escolhido. Publicar o arquivo final somente com os bytes completos. Uma falha na gravação preserva um arquivo anterior no destino e oferece nova tentativa. Remover o temporário quando a operação terminar ou ao recuperar uma interrupção.
- Registrar no banco a intenção de download, com referência da geração e hash, antes de publicar o arquivo. Se o PDF for salvo e o registro final falhar, informar que o arquivo foi salvo e que a referência está pendente. Na recuperação, a pessoa pode selecionar o arquivo para validar o hash e concluir a referência sem gerar outro PDF.

## Aprovação e versões históricas

A aprovação fixa o conteúdo selecionado do perfil, o idioma e o layout do currículo, e a versão da descrição disponível. Uma nova solicitação de primeira geração usa a revisão atual com aprovação válida. Editar a descrição, o rascunho ou um dado do perfil usado invalida imediatamente a aprovação para pedidos novos e retira a revisão afetada da condição de atual para envio presumido. Isso ocorre na edição, inclusive quando ainda não existe uma revisão substituta. Mudanças em dados do perfil que a revisão não usa preservam a aprovação atual.

Um pedido aceito termina com a cópia aprovada na solicitação, inclusive se as fontes forem editadas enquanto ele estiver na fila ou em execução. Se a revisão perder a condição de atual ou a candidatura estiver arquivada na publicação, a geração e a análise ficam no histórico e preservam a situação e o envio presumido existentes. Cancelar explicitamente o pedido, excluir a candidatura ou revogar uma permissão necessária impede publicar o resultado. No MVP, as revisões aprovadas ficam no histórico da candidatura. A remoção ocorre com a exclusão da candidatura. Baixar pelo histórico uma revisão já gerada usa a cópia aprovada e a descrição original, com nova análise do PDF recriado e sem efeito no envio presumido.

## Requisitos do PDF

- Manter texto selecionável, pesquisável e extraído na mesma ordem de leitura.
- Usar uma coluna, títulos de seção claros e dados de contato no corpo do documento. Evitar elementos que interrompam a leitura, como caixas de texto, tabelas de layout, gráficos e ícones usados no lugar de palavras.
- Testar a extração de nomes, contato, acentos, marcadores, datas, tecnologias e conteúdo que atravessa a quebra de página.
- Mostrar como falha a perda de conteúdo relevante, a presença de texto ilegível ou a ordem de leitura que muda o sentido. Se o arquivo for legível mas houver limitações menores, informar avisos com ação sugerida.
- Comparar com o conteúdo estruturado que o renderizador deveria colocar no PDF. Uma extração que conclui a leitura das páginas com suporte ao formato e retorna texto vazio para um currículo com conteúdo obrigatório previsto comprova perda relevante. Uma extração que retorna erro, expira ou indica que não consegue interpretar o arquivo é inconclusiva quando falta outra evidência de perda. A ausência comprovada de um trecho relevante ou a ordem extraída que altera seu sentido justifica reprovação.

O compromisso verificável é gerar um PDF que passa nas verificações documentadas do Apply Nook. Cada ATS pode aplicar limites, formatos e regras de leitura próprios, então 100% de compatibilidade universal fica fora do critério de aceite. [Formatação e parsing no Greenhouse](https://support.greenhouse.io/hc/en-us/articles/200989175-Unsuccessful-resume-parse) · [Formatos e parsing no Lever](https://help.lever.co/s/article/Understanding-Resume-Parsing)

## Texto formatado

Descrições de vaga, atividades de experiência e descrições de projeto aceitam um markdown reduzido: `**negrito**`, `*itálico*`, `- ` para item de lista e `1. ` para lista numerada.

- Uma linha é item de lista **só** quando começa com `- ` (lista numerada: `1. `). `* ` e outros sinais não fazem tópico. O app não transforma outras linhas em tópicos, na tela nem no PDF. Atividades gravadas antes dessa regra receberam o marcador na atualização do banco, e cópias já aprovadas continuam gerando o mesmo PDF.
- Negrito e itálico aparecem só no app. O PDF e a comparação usam o texto sem marcação.
- Mudar só a formatação da descrição (mesmas palavras e mesmos requisitos lidos) mantém a versão e as aprovações. Juntar ou separar linhas pode mudar o que é lido e conta como mudança de texto.
- Links aparecem como texto e nada no conteúdo é aberto ou executado.

## Comparador interno

O relatório apresenta dois resultados distintos. A cobertura depende do texto legível extraído do PDF.

| Resultado | O que verifica |
| --- | --- |
| Legibilidade do PDF | Disponibilidade, integridade e ordem do texto extraído em relação ao conteúdo preparado |
| Cobertura da vaga | Presença e clareza das evidências no texto extraído, quando os documentos têm o mesmo idioma |

A cobertura da vaga é apresentada em apontamentos por requisito, sem pontuação geral. Para cada requisito, o relatório local mostra o trecho ou contexto da vaga, a classificação, a evidência encontrada no PDF quando houver e uma ação sugerida. O perfil fundamenta sugestões de correção. As evidências de cobertura vêm do texto extraído do PDF. As respostas MCP incluem somente os trechos permitidos pela conexão, conforme as [regras de acesso aos dados](04-integracao-mcp.md#acesso-e-registro).

| Classificação | Regra |
| --- | --- |
| Coberto | O texto legível atende à condição explícita. Para alternativas como “Java ou Kotlin”, basta comprovar uma. Usar somente equivalências de termos conhecidas. |
| Parcial | Uma competência citada só na lista de competências, sem experiência ou projeto que a descreva, atende o requisito só em parte. A evidência legível permite determinar que a condição foi atendida em parte. Exemplos incluem Java comprovado e SQL ausente em texto legível para “Java e SQL”, ou dois anos comprovados diante de um mínimo de três. Mostrar o que falta. |
| Ausente no PDF | O texto pertinente foi extraído e a condição ficou sem evidência positiva. Sugerir onde inserir um fato já confirmado no perfil, quando houver. |
| Depende de revisão | O requisito é ambíguo, excede as regras do comparador ou tem evidência insuficiente para chegar a uma classificação conclusiva. Identificar o motivo, como extração incompleta ou duração indeterminada, e mostrar a evidência legível disponível. |

Requisitos explícitos, preferências e dependências sugeridas aparecem identificados no relatório. O relatório pode propor a inclusão de termos corretos e evidências, com o motivo de cada apontamento.

Se uma extração incompleta puder mudar a classificação, prevalece **Depende de revisão**. Por exemplo, em “Java e SQL”, Java legível e um trecho sobre SQL perdido pedem revisão, com a evidência de Java ainda visível. Se uma alternativa já comprovada satisfizer integralmente um “ou”, a condição continua **Coberta**. Diferenciar no relatório a falta de evidência em texto legível, a extração incompleta e a condição fora das regras.

Para requisitos de duração, usar o total declarado no PDF ou intervalos de tempo explícitos vinculados à competência. Somar períodos comprovados descontando sobreposições. Se o texto menciona a tecnologia sem duração verificável, classificar como **Depende de revisão**. Termos negados, como “sem experiência com AWS”, ficam sem evidência positiva.

### Cobertura mínima da primeira versão

O conjunto de aceite deve ter 24 pares de vaga e currículo no mesmo idioma, metade em português do Brasil e metade em inglês dos EUA, com o trecho e o resultado esperado de cada requisito. Cobrir termo explícito e alias conhecido, requisito obrigatório e desejável, alternativa simples com “ou”, conjunto simples com “e”, negação, mínimo de duração, intervalos sobrepostos, termo técnico com símbolos e evidência afetada pela extração. Testar também a disponibilidade da comparação quando os idiomas divergirem ou forem indeterminados.

Os casos de referência devem produzir as classificações esperadas. Condições aninhadas ou implícitas, equivalência fora do vocabulário conhecido e duração sem evidência suficiente têm como resultado esperado **Depende de revisão** quando identificadas como requisitos. A amostra do piloto de sugestões avalia outro fluxo e tem critérios próprios.

## Idiomas no comparador

A vaga e o currículo devem estar no mesmo idioma para a comparação de conteúdo. Uma pessoa pode usar o Apply Nook em português para analisar uma vaga e um currículo em inglês. O relatório apresenta rótulos e recomendações no idioma da interface e cita os trechos originais da vaga e do PDF.

A primeira versão valida pares em `pt-BR` e pares em `en-US`. Os dois casos passam pelas mesmas etapas de identificação de requisitos e verificação de evidências, com regras de interpretação para cada idioma. Cada requisito conserva a competência ou condição solicitada, a prioridade e o mínimo aplicável, quando explícito.

| Etapa | Impacto do idioma |
| --- | --- |
| Identificar requisitos | Reconhecer expressões como “obrigatório” e “required”, “desejável” e “nice to have”, “pelo menos três anos” e “at least three years”. Preservar a prioridade e o mínimo definidos na vaga. |
| Comparar com o PDF | Tratar diferenças de grafia e acentos quando fizer sentido, preservando nomes técnicos como `C++`, `C#` e `.NET`. Verificar se o contexto sustenta a competência. “Sem experiência em AWS” e “no AWS experience” indicam falta de experiência. |
| Apresentar o resultado | Mostrar o trecho da vaga e a evidência extraída do PDF no texto original. Usar o idioma da interface para a classificação e a ação sugerida. |

As regras de separação de palavras podem depender do idioma e da pontuação. O comparador precisa testar os termos técnicos cujo significado muda quando um símbolo é removido. [Segmentação de texto Unicode](https://www.unicode.org/reports/tr29/)

Registrar o idioma da vaga e o idioma escolhido para a revisão do currículo. A pessoa pode confirmar o idioma quando o texto for curto, misto ou indeterminado. Até a confirmação, a cobertura fica indisponível. Se os idiomas confirmados divergirem, a interface e o MCP mostram os idiomas e orientam a correção. A análise de legibilidade continua disponível. Termos técnicos em inglês dentro de um texto em português, como Spring Boot, fazem parte dos casos de teste em português.

Se a pessoa confirmar ou corrigir o idioma de um documento após a geração, registrar o novo estado na descrição ou no currículo e criar uma revisão para aprovação. A geração e a análise seguintes usam essa revisão aprovada. O relatório anterior fica no histórico. Alterar somente o idioma da interface muda a apresentação do relatório existente.

Os resultados são armazenados com classificações e evidências originais. A interface usa o idioma escolhido ao apresentar o relatório, inclusive quando a geração ocorreu com a janela fechada. O MCP devolve classificações estruturadas e usa o idioma de resposta solicitado ou a preferência salva.

## Dependências entre competências

O MCP orienta o agente a trazer as competências que dão contexto às tecnologias pedidas, consultando relações conhecidas e as informações confirmadas do perfil.

- Se a vaga pede Spring Boot e o perfil confirma Java, sugerir Java junto de Spring Boot, com a referência à experiência ou declaração confirmada. Se a vaga exigir Java explicitamente, exibir Java como requisito próprio.
- Se a vaga cita apenas Spring Boot e Java não está confirmado, levantar a possível dependência como ponto para revisão. O agente pede confirmação, sem afirmar domínio da linguagem nem alterar o perfil.
- Se o contexto do perfil aponta outra linguagem, preservar esse contexto e permitir que a pessoa revise a sugestão. Tratar aliases de uma mesma competência separadamente de relações entre competências distintas.
- Datas, senioridade, certificações, resultados e tecnologias precisam vir de fatos confirmados. Se um requisito não tiver base, o relatório apresenta a lacuna e o rascunho preserva os fatos conhecidos.

## Validade do relatório

Uma edição no rascunho ou na descrição torna históricos os relatórios das versões anteriores. Cada relatório continua associado à geração que analisou.

## Estado da verificação e download

| Resultado do arquivo atual | O que a pessoa pode fazer |
| --- | --- |
| PDF gerado e legibilidade verificada | Baixar o arquivo e consultar os apontamentos. Avisos menores, como uma limitação que preserva o sentido do texto, aparecem na tela. |
| PDF gerado e análise inconclusiva por falha de processamento | Ver o aviso **Não foi possível concluir a análise ATS** e tentar novamente. Oferecer **Baixar PDF mesmo assim** quando a revisão estiver livre da exigência de verificação conclusiva descrita abaixo. |
| PDF legível com comparação indisponível | Baixar com indicação de que a cobertura está indisponível por falta de descrição, idioma não confirmado ou divergência de idioma. Ver como corrigir a causa. |
| PDF com perda relevante de texto ou ordem de leitura comprovada | Ver o que foi perdido e corrigir o problema antes de baixar. A cobertura é incompleta. Requisitos cuja evidência foi afetada ficam **Depende de revisão**. |
| Falha de geração e PDF indisponível | Ver o motivo disponível e tentar gerar novamente. |

A reprovação por perda relevante fica vinculada à revisão analisada. A revisão reprovada e suas substitutas no mesmo currículo exigem verificação conclusiva para cada PDF a salvar. Na finalização, consultar a reprovação da própria revisão e das revisões que ela substitui, inclusive se a reprovação tiver sido publicada depois de criar a substituta. A exigência vale para download tardio, mudança do renderizador e download pelo histórico. Se a regeneração ou a correção ficar inconclusiva, manter o bloqueio. Uma verificação conclusiva bem-sucedida libera os bytes que passaram e preserva a reprovação no histórico. Revisões históricas anteriores seguem os bloqueios da própria origem.
