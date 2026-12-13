# Arquitetura e validação técnica

A primeira versão será distribuída para Windows e Linux. A interface desktop é nativa em Rust com Slint, sem WebView. O CI valida a interface em Linux e Windows. Esta arquitetura orienta a implementação. As opções de PDF e os alvos de distribuição marcados como candidatos serão verificados na prova de conceito.

## Stack de referência

| Área | Escolha | Motivo |
| --- | --- | --- |
| Aplicativo desktop | Slint 1.x com backend `winit`, renderizador Skia e renderizador por software como alternativa | A interface é desenhada pelo próprio app, igual em Windows e Linux, sem depender da WebView do sistema. Telas em `.slint` e lógica em Rust no mesmo processo do núcleo, sem ponte IPC. Fontes, ícones e traduções ficam embutidos no binário. A escolha e as medições estão em [Interface em Slint](#interface-em-slint). |
| Regras e contratos | Rust compartilhado entre desktop e MCP, com Serde para tipos de entrada e saída | Usar as mesmas validações de domínio para edição, permissões, revisão e versionamento. |
| Dados | SQLite local via `rusqlite`, com SQLite embutido, SQL explícito e migrações versionadas | Perfil, candidaturas, revisões e relatórios cabem em um banco local. Os dois binários usam a mesma versão do SQLite. |
| MCP e serviço local | SDK oficial Rust `rmcp`, transporte `stdio` e serviço opcional instalado pela interface | Claude Desktop, Claude Code e Codex são os clientes prioritários do adaptador MCP. O serviço separado processa tarefas em segundo plano mesmo com o desktop fechado. |
| Geração de PDF | Validar Typst em um único executável auxiliar Rust, com template e fontes locais | O desktop e o serviço chamam o mesmo motor local. O diálogo nativo do sistema, via `rfd`, escolhe onde salvar. |
| Análise do PDF | Validar `pdf-extract` para extrair o texto e implementar as regras locais em Rust | A análise usa o arquivo gerado. A escolha do extrator depende dos testes de ordem, caracteres e termos técnicos. |
| Idiomas | `@tr()` do Slint com catálogos gettext (`.po`) para `pt-BR` e `en-US`, compilados no binário | O idioma da interface pode ser alterado em tempo de execução, independentemente dos idiomas do anúncio e do currículo. Textos montados no Rust usam o mesmo catálogo. |
| Build e testes | Workspace Cargo, `slint-build`, `cargo test` e o backend de testes do Slint | Um repositório para interface, núcleo e MCP, só com ferramentas Rust. Produzir e testar os pacotes de lançamento por sistema operacional. |

Referências da stack. [Slint](https://slint.dev) · [Licenças do Slint](https://slint.dev/pricing) · [SQLite com rusqlite](https://github.com/rusqlite/rusqlite) · [SDK oficial Rust do MCP](https://github.com/modelcontextprotocol/rust-sdk) · [Exportação do Typst em Rust](https://github.com/typst/typst/blob/main/crates/typst-pdf/src/lib.rs) · [pdf-extract](https://github.com/jrmuizel/pdf-extract) · [Diálogos nativos com rfd](https://github.com/PolyMeilie/rfd)

## Arquitetura local

| Componente | Responsabilidades |
| --- | --- |
| `apps/desktop` | Telas em Slint (`ui/*.slint`) e camada Rust que liga as telas ao núcleo. Instala o serviço opcional, aprova revisões e oferece geração e download na jornada manual. |
| `apps/mcp` | Componente opcional Rust com um modo adaptador `stdio` iniciado pelo cliente e um modo serviço que processa a fila local em segundo plano. |
| `apps/pdf` | Executável auxiliar distribuído com o desktop. Gera e analisa PDFs a partir de dados passados localmente e devolve o resultado em memória. |
| `crates/core` | Regras de candidaturas, perfil e currículos, contratos de dados, persistência SQLite e regras de comparação reaproveitáveis. |

O desktop, o adaptador MCP e o serviço acessam a mesma base na pasta de dados da pessoa. A interface chama o núcleo diretamente no mesmo processo, por callbacks Rust registrados nas telas. O texto da vaga entra como dado e é exibido com o markdown reduzido (negrito, itálico e listas), sem interpretação de HTML. O MCP consulta as permissões a cada operação para que a revogação funcione em sessões abertas. Um único executável auxiliar contém o motor de PDF e é chamado pelo desktop e pelo serviço. O instalador deve validar a compatibilidade entre suas versões.

### Persistência e histórico

- Modelar perfil, competências, candidaturas e eventos como registros relacionais. A aprovação fixa a revisão do currículo, as fontes do perfil usadas e a versão do anúncio. Um pedido aceito referencia essa cópia. Geração, relatório e download têm referências próprias.
- Registrar data e tipo de cada evento (candidatura cadastrada, currículo gerado, etapa ou retorno registrado), porque o gráfico de atividade do Início agrupa os eventos por semana e tipo.
- Guardar as preferências da instalação, como tema e idioma da interface, e aplicá-las na próxima abertura.
- Usar transações curtas e controle de versão nas escritas. Gravar resultados idempotentes para operações que o cliente MCP pode repetir. Validar atualizações simultâneas entre o desktop e o MCP.
- Validar o modo WAL nos dois binários, com SQLite atualizado e tratamento de banco ocupado. Centralizar migrações na abertura do desktop. Um MCP incompatível com o esquema pede para abrir ou atualizar o aplicativo.

Usar a mesma dependência `rusqlite` no workspace e validar a versão efetivamente compilada nos pacotes de lançamento. [WAL do SQLite](https://www.sqlite.org/wal.html) · [Opção de SQLite embutido no rusqlite](https://github.com/rusqlite/rusqlite)

### Backup e restauração

- Exportar uma cópia lógica versionada, com leitura consistente do SQLite. Incluir perfil, candidaturas, notas, eventos, revisões, resultados e referências de envio e download. Os PDFs ficam nos locais escolhidos para cada download.
- Limitar o backup aos dados da pessoa e ao histórico. Fila, credenciais, permissões ativas, sessões e chaves de repetição são estados operacionais da instalação.
- Validar integridade, versão e vínculos do backup antes de restaurar. Preparar e migrar a base em uma área temporária. Copiar a base preparada para dentro do arquivo em uso numa única transação (API de backup do SQLite), sem renomear o arquivo: desktop, serviço e adaptadores esperam a escrita terminar e passam a ler os dados restaurados. Em caso de falha, retomar com a base anterior.
- Após uma restauração bem-sucedida, retomar com fila vazia e exigir nova conexão dos clientes MCP. Guardar aprovações anteriores como histórico. Novos pedidos de primeira geração exigem aprovação da versão atual na base restaurada. A pessoa pode baixar pelo histórico uma versão que já havia sido gerada, conforme as regras de análise e download.

### Serviço MCP local e instalação opcional

1. No primeiro uso, **Instalar serviço MCP** obtém o pacote opcional compatível, verifica sua autenticidade, instala no perfil da pessoa, registra a inicialização e testa se o serviço está pronto. Um clique inicia o fluxo após o desktop instalado. A proposta de validação é completá-lo com uma conta comum, sem terminal. A configuração de Claude Desktop, Claude Code ou Codex vem depois. Repetir a instalação ou recuperar uma falha deve resultar em uma única instância configurada.
2. Depois de conectado, o adaptador atende às operações autorizadas e grava na fila SQLite a conexão, a revisão aprovada, a descrição usada e a chave da solicitação. O agente recebe um identificador para consultar o progresso. O desktop e o serviço usam o [mesmo contrato de autorização e repetição](04-integracao-mcp.md#acesso-e-registro).
3. O serviço adquire cada pedido de forma exclusiva. A fila distingue **Pendente**, **Em execução**, **Concluído**, **Falha de geração** e **Cancelado**. Geração concluída tem um resultado de análise próprio, inclusive quando inconclusivo ou reprovado. O serviço verifica as permissões ao iniciar e na publicação, segue com a revisão aceita mesmo após edições e registra o resultado como histórico quando a revisão deixar de ser atual.
4. O desktop e o serviço usam a mesma função de geração e análise. Na jornada manual o desktop chama o executável de PDF diretamente, sem depender da instalação do serviço.

O serviço continua um pedido aceito após desconexão do agente ou fechamento da janela. Em caso de interrupção, a execução expira e pode ser retomada quando o pedido ainda estiver pendente ou em execução e autorizado. Só a tentativa vigente pode publicar. Na mesma transação, verificar o estado do pedido e as permissões, publicar o resultado, encerrar a execução e aplicar o envio presumido da primeira geração apta da revisão atual de uma candidatura ativa.

A pessoa pode cancelar um pedido pendente ou em execução no desktop. Desativar o serviço cancela todos os pedidos pendentes ou em execução antes de encerrar o processo. Cancelamentos e publicações disputam a mesma transação de estado. Quando o cancelamento vencer, descartar os bytes e preservar **Cancelado**. Quando a publicação já tiver sido concluída, preservar o resultado e o histórico. Reativar o serviço permite novas solicitações.

Gravar a revogação de acesso e o cancelamento de pedidos afetados na mesma transação. Conceder acesso novamente permite pedidos com uma nova chave e mantém os estados terminais. Repetir uma chave de geração consulta o pedido original nos escopos vigentes. Tratar uma edição de fonte usada e a perda de validade da revisão atual como uma única alteração.

As primeiras opções a validar são uma tarefa de início de sessão no Windows, executada com a conta da pessoa, e uma unidade `systemd --user` no Linux. A forma de distribuir o instalador opcional e os ambientes Linux contemplados ficam para a prova de conceito. Os pedidos e resultados permanecem na máquina. [Privilégios de tarefas agendadas](https://learn.microsoft.com/en-us/powershell/module/scheduledtasks/new-scheduledtaskprincipal) · [Serviços por usuário no systemd](https://www.freedesktop.org/software/systemd/man/latest/user%40.service.html) · [Transporte stdio do MCP](https://github.com/modelcontextprotocol/rust-sdk#transports)

### PDF e análise

1. Montar um documento de coluna única a partir da revisão aprovada e de um template local. Passar os dados da pessoa como texto estruturado para o template e carregar um conjunto pequeno de fontes locais.
2. Gerar o PDF em memória com um motor compartilhado pelos sistemas operacionais, independente da interface. Calcular o hash SHA-256 dos bytes.
3. Extrair o texto dos mesmos bytes e registrar o resultado, com as versões do motor, do template, das fontes, do extrator e das regras usadas. Na resposta MCP, aplicar a política de visibilidade da conexão.
4. Ao publicar o resultado, classificar a revisão como atual ou histórica e aplicar o envio presumido da primeira geração apta da revisão atual em uma candidatura ativa. Preservar os envios existentes quando a legibilidade for reprovada ou a candidatura estiver arquivada. Ao terminar um pedido em segundo plano, liberar os bytes e guardar os metadados e a análise.
5. Para baixar depois, recriar o PDF da cópia aprovada e aplicar a [regra de download para os bytes disponíveis](03-curriculos-e-ats.md#estado-da-verificação-e-download). Preparar o arquivo no destino indicado. Coordenar por transação ou bloqueio local entre processos a última checagem da revisão e de sua origem e a publicação do arquivo final. Uma reprovação registrada antes da publicação pode bloquear a gravação mesmo com o diálogo de salvar aberto. A intenção de download permite vincular o arquivo salvo ao histórico se o registro final no banco falhar. O download pelo histórico preserva a etapa e os envios.

O app não renderiza o PDF gerado dentro da janela. A aba **Prévia** da montagem é desenhada pela interface a partir do conteúdo selecionado, e a aparência final é vista no PDF salvo, aberto no leitor do sistema. É uma troca aceita na escolha do Slint.

O editor manual e as regras locais do comparador funcionam sem agente. A comparação de conteúdo usa pares no mesmo idioma, em português do Brasil ou em inglês dos EUA. As sugestões de montagem ficam no piloto definido nos [critérios de aceite](05-decisoes-e-criterios.md).

## Distribuição e prova de conceito

O desktop é um binário único com a interface, as fontes e as traduções embutidas, sem runtime de WebView a instalar. Ele depende das bibliotecas gráficas do sistema: no Linux, Wayland ou X11, fontconfig e xkbcommon, e no Windows, nenhuma dependência extra além do sistema. A escolha do motor de PDF e das fontes também afeta o tamanho final.

1. Empacotar o desktop e o componente MCP opcional para Windows e Linux. Instalar o desktop em ambiente limpo e verificar instalação e início do serviço em um clique. Confirmar a conexão com Claude Desktop, Claude Code e Codex.
2. Criar uma vaga e um rascunho pelo MCP, abrir a mesma candidatura no desktop, editar e aprovar. Confirmar que as operações locais funcionam com o MCP desligado.
3. Gerar, extrair e salvar um PDF de duas páginas com acentos, seções em português e inglês em amostras distintas, datas, links e termos como `C++` e `C#`. Conferir a ordem e a presença das informações extraídas e verificar que somente o destino escolhido recebe o PDF.
4. Encerrar o desktop após aprovar uma revisão. Solicitar ao MCP a geração, consultar o relatório pronto com o desktop ainda fechado e depois abrir o app para baixar. Exercitar atualizações concorrentes, revogação, cancelamento de download e retomada após interrupção do serviço.
5. Medir no pacote de lançamento o tamanho do download, o espaço instalado e o consumo de memória com o app ocioso e durante a geração, com os renderizadores Skia e por software. Medir o serviço em repouso e em processamento.
6. No Windows, validar entrada de texto com IME, leitor de tela (Narrador) e escala de tela acima de 100% na interface Slint.

Depois dessa validação, a ordem sugerida é perfil e candidaturas, editor manual com revisão e PDF, integração MCP sobre esses fluxos, comparador local e piloto de sugestões.

### Matriz inicial da prova de conceito

Os alvos abaixo são candidatos para a primeira rodada. Testar cada cliente no sistema correspondente e anotar a versão efetivamente usada e seus pré-requisitos.

| Plataforma candidata | Pacote candidato | Clientes a validar |
| --- | --- | --- |
| Windows 11 x64 | Instalador `.exe` por usuário | Claude Desktop, Claude Code e Codex CLI local |
| Ubuntu 24.04 LTS x64 | Pacote `.deb` para o desktop | Claude Desktop, Claude Code e Codex CLI local |

Em cada combinação, validar a instalação opcional em um clique e a conexão com o cliente. Conferir a geração com o desktop fechado e a atualização do executável auxiliar. No Linux, registrar se o serviço por usuário está disponível e se a interface abre em Wayland e em X11. A distribuição cobre as combinações verificadas. Demais distribuições, arquiteturas e interfaces locais do Codex ficam para validação específica.

### Metas propostas de leveza

| Medida em build de lançamento | Meta inicial para a prova de conceito |
| --- | --- |
| Tamanho do download | Desktop até 40 MiB e serviço opcional até 15 MiB. Medir separadamente dependências de sistema baixadas pelo instalador. |
| Memória em repouso | Até 200 MiB para o desktop e até 40 MiB para o serviço opcional. A prova de conceito da interface ficou em ~96 MiB de PSS com Skia e ~26 MiB com o renderizador por software. |
| Tempo de geração e extração | Até 3 segundos no percentil 95 para o currículo padrão de duas páginas, em 30 execuções locais por plataforma. |

Medir em máquinas de referência com 4 núcleos, 8 GiB de RAM e SSD. Registrar versão do sistema, arquitetura, método de medição de memória e tamanho instalado. Se uma meta ficar acima do esperado, medir a contribuição do motor, das fontes e do renderizador da interface e revisar a escolha técnica ou a meta com base no resultado.

## Testes multiplataforma no CI

O CI deve executar a mesma suíte em uma matriz com Linux e Windows, os alvos de lançamento. O desenvolvimento diário pode acontecer no Linux. Como o Slint desenha a interface com o mesmo código nos dois sistemas, a matriz procura diferenças de sistema (fontes, escala, diálogos, serviço e caminhos), não de renderização de WebView. [Runners por sistema operacional no GitHub Actions](https://docs.github.com/en/actions/how-tos/write-workflows/choose-where-workflows-run/choose-the-runner-for-a-job)

- Executar os testes do núcleo Rust e os testes de interface com o backend de testes do Slint, que localiza elementos pelos rótulos de acessibilidade e simula cliques e digitação sem abrir janela.
- Comparar capturas das telas principais nos dois temas e nos dois idiomas, geradas com o renderizador por software e `take_snapshot`, contra imagens de referência versionadas. Uma diferença acima da tolerância falha o CI e publica a imagem de diferença.
- A suíte comum cobre cadastro de vaga, montagem manual e revisão do currículo, geração e análise de PDF, download com aviso após falha de análise e troca entre `pt-BR` e `en-US`. Nos alvos de lançamento, Windows e Linux, a suíte também verifica instalação do serviço, geração com o desktop fechado e exibição na interface de rascunho e relatório criados via MCP.
- A matriz deve passar antes de integrar alterações que afetem os fluxos do aplicativo. Publicar os resultados por sistema operacional para identificar falhas específicas de um sistema.
- Antes de liberar os pacotes de Windows e Linux, instalar e abrir os artefatos. Verificar a conexão com Claude Desktop, Claude Code e Codex nos ambientes de lançamento compatíveis e testar o diálogo nativo de salvar PDF.

## Interface em Slint

### Por que Slint

A proposta anterior usava Tauri 2 com React. Em outro projeto, as WebViews de cada sistema (WebKitGTK no Linux em especial) deixaram de exibir elementos da tela, o que exigiria testar cada tela manualmente em cada sistema. O Electron resolveria a consistência, mas com consumo de memória estimado em 250–400 MiB, acima da meta. O Slint desenha a própria interface, então o visual é o mesmo em Windows e Linux, a memória fica bem abaixo da meta e toda a stack fica em Rust.

Trocas aceitas:

- O app não mostra HTML nem o PDF gerado dentro da janela. A **Prévia** é desenhada pela interface e o PDF final é aberto no leitor do sistema.
- Os componentes de interface são construídos no projeto. O HTML do canvas de design serve de referência visual, mas cada tela é reescrita em `.slint`.
- O ecossistema é menor que o da web e a API do Slint ainda muda entre versões menores. Fixar a versão no workspace e atualizar de forma planejada.

### Prova de conceito da interface

Em dezembro de 2026 foram montadas as telas **Início** e **Candidaturas**, com dados fictícios, temas escuro e claro, cor de destaque configurável e troca entre `pt-BR` e `en-US`. O código ficou fora do repositório (`poc/` está no `.gitignore`). O visual ficou muito próximo do canvas: cores, tipografia, medidas e comportamento de hover.

| Medida, build release no Linux (Fedora 44, Wayland) | Resultado |
| --- | --- |
| Memória ociosa, PSS / RSS | Skia: ~96 / 162 MiB. Por software: ~26 / 40 MiB. Com Skia, a maior parte do RSS são bibliotecas compartilhadas do driver de vídeo. |
| Pico de memória após uso | Skia: 179 MiB. Por software: 42 MiB. |
| Binário com fontes embutidas | Skia e software: 34 MB. Só software: 24 MB. As fontes respondem por ~1,8 MB. |
| Build limpo / após mudar um `.slint` | ~1 min 45 s / ~35 s em release |
| Tamanho do código | ~1.200 linhas de `.slint` e ~340 de Rust para as duas telas |

Windows não foi medido. A primeira rodada de empacotamento deve repetir as medições lá.

### Dificuldades encontradas e como foram resolvidas

| Dificuldade | Solução na prova de conceito | Orientação para o app |
| --- | --- | --- |
| **Loops de binding no layout responsivo.** Um componente que lê a própria largura, ou a do pai dentro de um `ScrollView`, para decidir o layout cria uma dependência circular, que o compilador recusa. | A janela calcula uma largura disponível a partir da área visível do `ScrollView` e a passa como propriedade (`avail`) a todos os componentes. Nenhum componente decide o layout pela própria largura. | Manter esse padrão: os breakpoints usam a largura disponível recebida do pai, definida em um único lugar. |
| **Sem quebra automática de linha no layout.** Não há `flex-wrap` como no CSS. A linha 3/8 + 5/8 do Início e os cards precisam empilhar em telas estreitas. | Cada breakpoint virou duas árvores alternadas com `if`. O `FlexboxLayout` do Slint 1.19 não foi testado. | Avaliar o `FlexboxLayout` antes de repetir o padrão. O `if` recria os componentes, e o texto digitado se perdeu ao cruzar um breakpoint. Guardar o estado de formulários em propriedades fora do bloco condicional ou no Rust. |
| **Sem camada por cima.** O `z` só vale entre elementos irmãos, então o balão da pizza ficava embaixo do card vizinho. | A posição do balão foi limitada para ficar dentro do card do gráfico. | Para balões, menus e listas suspensas que precisam sair do card, usar `PopupWindow`. Criar um componente de balão comum. |
| **Área de clique sempre retangular.** Não há hit-test por forma, o que atrapalha o hover em fatias da pizza. | Cálculo polar (ângulo e raio) a partir da posição do mouse, com a busca da fatia num callback em Rust. | Reaproveitar a função para outros gráficos circulares. |
| **Sem biblioteca de gráficos.** | Pizza desenhada com `Path` e `ArcTo`, com seno e cosseno no próprio `.slint`. O caminho do gráfico de linhas é montado como texto por uma função pura em Rust. | Manter os gráficos como componentes próprios com a paleta de [padrões de design](interface/02-padroes-de-design.md). Testar as funções de geometria em `cargo test`. |
| **Sem montagem de texto em laço no `.slint`.** | Textos compostos e caminhos de desenho gerados no Rust e passados prontos à tela. | Deixar formatação de datas, plurais compostos e caminhos no Rust. |
| **Hover compartilhado entre elementos.** A fatia e o item da legenda precisam destacar um ao outro. | Um estado de item destacado no componente pai, atualizado por `changed has-hover => { ... }` em cada elemento. | Usar o mesmo padrão em tabelas e listas com destaque cruzado. |
| **Widgets padrão não seguem os tokens.** Os estilos prontos (fluent, material) não aceitam bem as cores e medidas do design. | Campo de texto, checkbox, abas, chips e botões feitos à mão, todos lendo um `global Theme`. | Criar no início da implementação uma biblioteca de componentes em `.slint` a partir de [padrões de design](interface/02-padroes-de-design.md). Ainda faltam select, diálogo, toast, seletor de data e campo de várias linhas. |
| **Tema e cor de destaque.** | Um `global Theme` com os tokens da spec. Trocar tema ou cor de destaque restila tudo na hora. As cores `primary`, `link` e `info-bg` são derivadas do destaque. | Usar os mesmos nomes de token do canvas, sem o prefixo `--`, para facilitar a conferência. |
| **Tradução.** Textos vindos do Rust não passam pelo `@tr()`. | `@tr()` com o texto-fonte em `pt-BR` e um `.po` de `en-US` embutido no binário. A troca em tempo de execução usa `select_bundled_translation`, sem gettext no sistema. Datas e rótulos montados no Rust foram traduzidos à mão. | Usar um único catálogo também para os textos do Rust, por exemplo com `gettext-rs` ou uma camada própria. Os dados da pessoa não são traduzidos. |
| **Texto longo na tabela.** É cortado com reticências em vez de quebrar linha, e os filtros não quebram linha em telas estreitas. | Aceito na prova de conceito. | Definir por coluna se o texto quebra ou corta, e mostrar o texto completo num balão quando cortar. |
| **Ciclo de build lento em release.** | Desenvolvimento em build debug. | Usar o live-preview do Slint (extensão do editor ou `slint-viewer`) para ajustar telas sem recompilar. |
| **Download do Skia no build.** O renderizador Skia baixa binários pré-compilados durante a compilação. | Nenhuma. | Fazer cache desses binários no CI. O renderizador por software fica disponível como alternativa (`SLINT_BACKEND=winit-software`) e não tem essa dependência. |
| **Nomes e APIs.** `col` é palavra reservada e `viewport-width` foi substituído por `content-width`. | Ajustes pontuais. | Fixar a versão do Slint e ler as notas de cada atualização. |

### Licença

O Apply Nook usa Apache 2.0. A licença GPLv3 do Slint exigiria distribuir o app como GPLv3, então o projeto usa a **Slint Royalty-free License 2.0**, gratuita para apps desktop. Ela exige atribuição: mostrar o selo ou o widget `AboutSlint` numa área "Sobre" das Configurações ou no site do projeto. As fontes embutidas devem ter licença que permita redistribuição, como a OFL da Inter.

## Escolhas técnicas a confirmar na prova de conceito

- Renderizador padrão do Slint em cada sistema, Skia ou por software, depois de medir memória, consumo de CPU ao rolar listas longas e nitidez em escalas de tela acima de 100%.
- Versões de Windows, distribuições Linux, arquiteturas e formatos de pacote para o lançamento.
- Superfícies locais do Codex incluídas nos testes de lançamento.
- Empacotamento, atualização e mecanismo de inicialização do serviço opcional nos dois sistemas.
- Motor e extrator de PDF, após medir tamanho, memória e qualidade da extração.
