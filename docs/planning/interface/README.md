# Interface

Telas da primeira versão e as decisões de interface tomadas no desenho, em dezembro de 2026. Os documentos descrevem o que cada tela mostra, como se comporta e o que ainda está em aberto.

As telas estão no canvas de design **Apply Nook — Telas**, com uma página por tela, nos modos escuro e claro: <https://claude.ai/artifact/KiJb8r7iCzpPhJa5ACjv8g>. Algumas telas têm um seletor marcado "Simular … (só no protótipo)" para mostrar estados que dependem de algo externo, como o resultado da análise ou o estado do serviço MCP. Esses seletores não fazem parte do aplicativo.

## Documentos

| Documento | Conteúdo |
| --- | --- |
| [Navegação, tema e idioma](01-navegacao-e-tema.md) | Menu lateral, tema escuro e claro, estado do serviço MCP e idioma |
| [Padrões de design](02-padroes-de-design.md) | Cores, tipografia, espaçamento, componentes e regras de acessibilidade usados nas telas |
| [Primeiro uso](03-primeiro-uso.md) | Boas-vindas, instalação opcional do serviço MCP e conexão do primeiro agente |
| [Início](04-inicio.md) | Tela de entrada, cards de próximas ações, gráficos e cadastro rápido |
| [Notificações](05-notificacoes.md) | Pedidos e propostas dos agentes reunidos num só lugar, com contador no menu |
| [Lista de candidaturas](06-lista-de-candidaturas.md) | Situações, filtro por próxima ação e destinos dos cards do Início |
| [Etapas dinâmicas da candidatura](07-etapas-dinamicas.md) | Quantidade de etapas por candidatura, indicador X/Y e ícones de conclusão |
| [Detalhe da candidatura](08-detalhe-da-candidatura.md) | Etapas, histórico, versões do currículo, envios, notas e candidatura arquivada |
| [Perfil profissional](09-perfil-profissional.md) | Seções do perfil e competências com evidências |
| [Montagem de currículo](10-montagem-de-curriculo.md) | Seleção, ordem e ajuste de texto, sugestões do piloto, requisitos da vaga e prévia |
| [Revisão de currículo](11-revisao-de-curriculo.md) | Mudanças em relação à versão anterior, fontes, lacunas, ajustes e aprovação |
| [Análise e download](12-analise-e-download.md) | Legibilidade, apontamentos por requisito, estados do resultado, download e envio presumido |
| [Arquivadas](13-arquivadas.md) | Lista das candidaturas arquivadas, recuperar e excluir |
| [Agente e MCP](14-agente-e-mcp.md) | Estados do serviço, conexões e permissões, fila de gerações |
| [Configurações](15-configuracoes.md) | Abas Geral (idioma e tema) e Backup e restauração |
| [Backup e restauração](16-backup-e-restauracao.md) | Cópia, restauração, impactos e falha |
| [Dicas de uso](17-dicas-de-uso.md) | Pedidos prontos para o agente de IA |

## Principais decisões

- O tema escuro é o padrão, com azul-marinho como cor predominante nos dois temas. O tema se escolhe só em Configurações.
- O **Início** é a tela de entrada e concentra o cadastro rápido.
- Todo pedido de agente que depende de uma decisão da pessoa, e o resultado das gerações de PDF pedidas por agentes, aparece em **Notificações**, e não no meio das outras telas.
- O rascunho e as sugestões ao perfil de uma mesma candidatura chegam em **um só cartão** em Notificações, o pacote da candidatura (11 de dezembro de 2026).
- Uma conexão de agente nova vem com as cinco permissões marcadas, e a pessoa desmarca as que não quiser (11 de dezembro de 2026). O aviso de circulação de dados aparece antes de conectar.
- Cada candidatura tem a sua própria quantidade de etapas, mostradas como X/Y.
- A competência não tem categoria.
- Backup e restauração é uma aba de **Configurações**, e não um item do menu.

## Ainda não desenhado

- A versão em inglês (`en-US`) das telas.
