# Arquitetura e validação técnica

A primeira versão será distribuída para Windows e Linux. O CI mantém a validação da interface desktop nas três WebViews, incluindo macOS. Esta arquitetura orienta a implementação. As opções de PDF e os alvos de distribuição marcados como candidatos serão verificados na prova de conceito.

## Stack de referência

| Área | Escolha | Motivo |
| --- | --- | --- |
| Aplicativo desktop | Tauri 2, React, TypeScript e Vite | A interface usa a WebView do sistema. O Vite gera os arquivos estáticos empacotados com o app. Node é ferramenta de desenvolvimento e build. |
| Regras e contratos | Rust compartilhado entre desktop e MCP, com Serde para tipos de entrada e saída | Usar as mesmas validações de domínio para edição, permissões, revisão e versionamento. |
| Dados | SQLite local via `rusqlite`, com SQLite embutido, SQL explícito e migrações versionadas | Perfil, candidaturas, revisões e relatórios cabem em um banco local. Os dois binários usam a mesma versão do SQLite. |
| MCP e serviço local | SDK oficial Rust `rmcp`, transporte `stdio` e serviço opcional instalado pela interface | Claude Desktop, Claude Code e Codex são os clientes prioritários do adaptador MCP. O serviço separado processa tarefas em segundo plano mesmo com o desktop fechado. |
| Geração de PDF | Validar Typst em um único executável auxiliar Rust, com template e fontes locais | O desktop e o serviço chamam o mesmo motor local. O diálogo nativo escolhe onde salvar. |
| Análise do PDF | Validar `pdf-extract` para extrair o texto e implementar as regras locais em Rust | A análise usa o arquivo gerado. A escolha do extrator depende dos testes de ordem, caracteres e termos técnicos. |
| Idiomas | Catálogos de tradução com i18next para `pt-BR` e `en-US` | O idioma da interface pode ser alterado independentemente dos idiomas do anúncio e do currículo. |
| Build e testes | Workspace Cargo, Vite, empacotador do Tauri, `cargo test` e Vitest | Um repositório para interface, núcleo e MCP. Produzir e testar os pacotes de lançamento por sistema operacional. |

Referências da stack. [WebViews do Tauri](https://v2.tauri.app/reference/webview-versions/) · [SQLite com rusqlite](https://github.com/rusqlite/rusqlite) · [SDK oficial Rust do MCP](https://github.com/modelcontextprotocol/rust-sdk) · [Exportação do Typst em Rust](https://github.com/typst/typst/blob/main/crates/typst-pdf/src/lib.rs) · [pdf-extract](https://github.com/jrmuizel/pdf-extract) · [Diálogo nativo do Tauri](https://v2.tauri.app/plugin/dialog/)

## Arquitetura local

| Componente | Responsabilidades |
| --- | --- |
| `apps/desktop` | Telas React e backend Tauri em Rust. Instala o serviço opcional, aprova revisões e oferece geração e download na jornada manual. |
| `apps/mcp` | Componente opcional Rust com um modo adaptador `stdio` iniciado pelo cliente e um modo serviço que processa a fila local em segundo plano. |
| `apps/pdf` | Executável auxiliar distribuído com o desktop. Gera e analisa PDFs a partir de dados passados localmente e devolve o resultado em memória. |
| `crates/core` | Regras de candidaturas, perfil e currículos, contratos de dados, persistência SQLite e regras de comparação reaproveitáveis. |

O desktop, o adaptador MCP e o serviço acessam a mesma base na pasta de dados da pessoa. A interface chama comandos Rust específicos, com permissões explícitas para a janela local. O texto da vaga entra como texto simples. O MCP consulta as permissões a cada operação para que a revogação funcione em sessões abertas. Um único executável auxiliar contém o motor de PDF e é chamado pelo desktop e pelo serviço. O instalador deve validar a compatibilidade entre suas versões. [Capacidades do Tauri](https://v2.tauri.app/security/capabilities/) · [Empacotamento de binários externos](https://v2.tauri.app/develop/sidecar/)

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
- Validar integridade, versão e vínculos do backup antes de restaurar. Preparar e migrar a base em uma área temporária. Antes da troca, pausar desktop, serviço e adaptadores no acesso de escrita e fechar as conexões anteriores. Aplicar a troca no mesmo volume. Em caso de falha, retomar com a base anterior.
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
2. Gerar o PDF em memória com um motor compartilhado pelos sistemas operacionais, independente da WebView. Calcular o hash SHA-256 dos bytes.
3. Extrair o texto dos mesmos bytes e registrar o resultado, com as versões do motor, do template, das fontes, do extrator e das regras usadas. Na resposta MCP, aplicar a política de visibilidade da conexão.
4. Ao publicar o resultado, classificar a revisão como atual ou histórica e aplicar o envio presumido da primeira geração apta da revisão atual em uma candidatura ativa. Preservar os envios existentes quando a legibilidade for reprovada ou a candidatura estiver arquivada. Ao terminar um pedido em segundo plano, liberar os bytes e guardar os metadados e a análise.
5. Para baixar depois, recriar o PDF da cópia aprovada e aplicar a [regra de download para os bytes disponíveis](03-curriculos-e-ats.md#estado-da-verificação-e-download). Preparar o arquivo no destino indicado. Coordenar por transação ou bloqueio local entre processos a última checagem da revisão e de sua origem e a publicação do arquivo final. Uma reprovação registrada antes da publicação pode bloquear a gravação mesmo com o diálogo de salvar aberto. A intenção de download permite vincular o arquivo salvo ao histórico se o registro final no banco falhar. O download pelo histórico preserva a etapa e os envios.

O editor manual e as regras locais do comparador funcionam sem agente. A comparação de conteúdo usa pares no mesmo idioma, em português do Brasil ou em inglês dos EUA. As sugestões de montagem ficam no piloto definido nos [critérios de aceite](05-decisoes-e-criterios.md).

## Distribuição e prova de conceito

O Tauri usa WebView2 no Windows, WKWebView no macOS e WebKitGTK no Linux. Isso reduz o que precisa ser distribuído com o app, mas as diferenças entre WebViews exigem testar as telas em cada sistema. Se o Windows estiver sem WebView2, preparar a instalação desse runtime. Um instalador que também funcione sem internet nesse cenário pode ser maior. A escolha do motor de PDF e das fontes também afeta o tamanho final. [WebViews do Tauri](https://v2.tauri.app/reference/webview-versions/) · [Opções de instalação do WebView2](https://v2.tauri.app/distribute/windows-installer/#webview2-installation-options)

1. Empacotar o desktop e o componente MCP opcional para Windows e Linux. Instalar o desktop em ambiente limpo e verificar instalação e início do serviço em um clique. Confirmar a conexão com Claude Desktop, Claude Code e Codex.
2. Criar uma vaga e um rascunho pelo MCP, abrir a mesma candidatura no desktop, editar e aprovar. Confirmar que as operações locais funcionam com o MCP desligado.
3. Gerar, extrair e salvar um PDF de duas páginas com acentos, seções em português e inglês em amostras distintas, datas, links e termos como `C++` e `C#`. Conferir a ordem e a presença das informações extraídas e verificar que somente o destino escolhido recebe o PDF.
4. Encerrar o desktop após aprovar uma revisão. Solicitar ao MCP a geração, consultar o relatório pronto com o desktop ainda fechado e depois abrir o app para baixar. Exercitar atualizações concorrentes, revogação, cancelamento de download e retomada após interrupção do serviço.
5. Medir no pacote de lançamento o tamanho do download, o espaço instalado e o consumo de memória com o app ocioso e durante a geração. Incluir os processos da WebView e medir o serviço em repouso e em processamento.
6. Em um runner limpo de macOS, compilar e executar a suíte comum na WKWebView com o driver embutido da build de teste. Verificar o fluxo de salvar com destino de teste e registrar como exercitar o diálogo nativo separadamente quando o WebDriver não o cobrir.

Depois dessa validação, a ordem sugerida é perfil e candidaturas, editor manual com revisão e PDF, integração MCP sobre esses fluxos, comparador local e piloto de sugestões.

### Matriz inicial da prova de conceito

Os alvos abaixo são candidatos para a primeira rodada. Testar cada cliente no sistema correspondente e anotar a versão efetivamente usada e seus pré-requisitos.

| Plataforma candidata | Pacote candidato | Clientes a validar |
| --- | --- | --- |
| Windows 11 x64 | Instalador `.exe` por usuário | Claude Desktop, Claude Code e Codex CLI local |
| Ubuntu 24.04 LTS x64 | Pacote `.deb` para o desktop | Claude Desktop, Claude Code e Codex CLI local |

Em cada combinação, validar a instalação opcional em um clique e a conexão com o cliente. Conferir a geração com o desktop fechado, a atualização do executável auxiliar e a versão da WebView. No Windows, registrar o comportamento quando o WebView2 estiver ausente. No Linux, registrar se o serviço por usuário está disponível. A distribuição cobre as combinações verificadas. Demais distribuições, arquiteturas e interfaces locais do Codex ficam para validação específica.

### Metas propostas de leveza

| Medida em build de lançamento | Meta inicial para a prova de conceito |
| --- | --- |
| Tamanho do download | Desktop até 40 MiB e serviço opcional até 15 MiB. Medir separadamente dependências de sistema baixadas pelo instalador. |
| Memória em repouso | Até 200 MiB para desktop e processos de WebView atribuídos a ele e até 40 MiB para o serviço opcional. |
| Tempo de geração e extração | Até 3 segundos no percentil 95 para o currículo padrão de duas páginas, em 30 execuções locais por plataforma. |

Medir em máquinas de referência com 4 núcleos, 8 GiB de RAM e SSD. Registrar versão do sistema, arquitetura, método de medição de memória e tamanho instalado. Se uma meta ficar acima do esperado, medir a contribuição do motor, das fontes e da WebView e revisar a escolha técnica ou a meta com base no resultado.

## Testes multiplataforma no CI

O CI deve executar a mesma suíte de testes de ponta a ponta do aplicativo Tauri em uma matriz de sistemas operacionais. O desenvolvimento diário pode acontecer no Linux. Cada execução da matriz usa a WebView nativa da plataforma. [Automação com Tauri e WebdriverIO](https://v2.tauri.app/develop/tests/webdriver/) · [Runners por sistema operacional no GitHub Actions](https://docs.github.com/en/actions/how-tos/write-workflows/choose-where-workflows-run/choose-the-runner-for-a-job)

| Runner | WebView nativa |
| --- | --- |
| Linux | WebKitGTK |
| Windows | WebView2 |
| macOS | WKWebView |

- Executar os testes do núcleo Rust e da interface React. Na matriz, iniciar o binário Tauri com WebdriverIO e `@wdio/tauri-service`, usando o driver embutido no macOS. Habilitar a instrumentação do WebDriver na build de teste. [WebViews do Tauri](https://v2.tauri.app/reference/webview-versions/) · [Configuração do WebdriverIO](https://webdriver.io/docs/desktop-testing/tauri/plugin-setup)
- A suíte comum cobre cadastro de vaga, montagem manual e revisão do currículo, geração e análise de PDF, download com aviso após falha de análise e troca entre `pt-BR` e `en-US`. Nos alvos de lançamento, Windows e Linux, a suíte também verifica instalação do serviço, geração com o desktop fechado e exibição na interface de rascunho e relatório criados via MCP.
- A matriz deve passar antes de integrar alterações que afetem os fluxos do aplicativo. Publicar os resultados por sistema operacional para identificar falhas específicas de uma WebView.
- Antes de liberar os pacotes de Windows e Linux, instalar e abrir os artefatos. Verificar a conexão com Claude Desktop, Claude Code e Codex nos ambientes de lançamento compatíveis e testar o diálogo nativo de salvar PDF.

## Escolhas técnicas a confirmar na prova de conceito

- Versões de Windows, distribuições Linux, arquiteturas e formatos de pacote para o lançamento.
- Superfícies locais do Codex incluídas nos testes de lançamento.
- Empacotamento, atualização e mecanismo de inicialização do serviço opcional nos dois sistemas.
- Motor e extrator de PDF, após medir tamanho, memória e qualidade da extração.
