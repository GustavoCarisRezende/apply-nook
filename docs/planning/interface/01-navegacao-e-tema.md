# Navegação, tema e idioma

## Menu lateral

| Grupo | Itens |
| --- | --- |
| Principal | **Início**, **Notificações**, **Candidaturas**, **Perfil profissional**, **Arquivadas**, **Dicas de uso** |
| Ferramentas | **Agente e MCP** |
| Rodapé | Estado do serviço MCP e **Configurações** com o idioma atual (ex.: `pt-BR`) |

- O item da tela atual fica destacado e é marcado como página atual para leitores de tela.
- Os itens não mostram contadores. A quantidade de candidaturas foi removida do item **Candidaturas**. A exceção é **Notificações**, que mostra quantos pedidos dos agentes estão pendentes (veja [Notificações](05-notificacoes.md)).
- **Arquivadas** é a entrada para as candidaturas arquivadas, que não aparecem na lista.
- No protótipo, todos os itens do menu levam às suas telas. **Configurações** abre a tela de [Configurações](15-configuracoes.md), que inclui o backup e a restauração (antes um item próprio do menu).
- Revisão de currículo e Análise e download marcam **Candidaturas** como item atual, porque fazem parte de uma candidatura.
- O menu é fixo: ocupa a altura da janela e não rola junto com a página. Só o conteúdo rola. Se a janela for mais baixa que o menu, ele ganha rolagem própria para nenhum item ficar inacessível.
- Em telas estreitas, o menu deixa de ficar ao lado do conteúdo e passa para cima dele. Nesse caso, o menu deixa de ser fixo.

## Estado do serviço MCP

O rodapé do menu tem um quadro com o estado do serviço local, sempre visível:

- Indicador e título, por exemplo "Serviço MCP ativo".
- Cliente conectado e gerações em andamento, por exemplo "Conectado ao Claude Desktop. 1 geração de PDF em processamento."

Na tela [Agente e MCP](14-agente-e-mcp.md), o quadro acompanha o estado do serviço: não instalado, instalando, ativo, indisponível e desativado. Nas outras telas, o protótipo mostra sempre o estado ativo.

## Tema

A aplicação tem **modo escuro** e **modo claro**, com azul-marinho como cor predominante nos dois.

| Item | Decisão |
| --- | --- |
| Padrão | Modo escuro |
| Alternância | Controle "Escuro / Claro" na aba Geral de [Configurações](15-configuracoes.md). Saiu do rodapé do menu em 4 de dezembro de 2026. |
| Persistência | A escolha precisa ser salva nas preferências locais e valer na próxima abertura |
| Modo claro | Fundo claro, com o menu lateral e os botões principais em azul-marinho |
| Modo escuro | Fundo azul-marinho profundo. Todo o texto em branco ou quase branco, sem cinza, para manter contraste alto. |

**A confirmar:** se haverá uma opção "Seguir o sistema" além de Escuro e Claro.

## Idioma

O idioma atual aparece ao lado de **Configurações** no menu. Os textos das telas foram escritos em `pt-BR`. A versão `en-US` prevista na especificação ainda não foi desenhada.

Os textos precisam caber nos dois idiomas. Pontos de atenção: os nomes dos filtros, os rótulos dos cards e as legendas dos gráficos.
