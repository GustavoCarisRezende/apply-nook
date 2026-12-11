# Agente e MCP

Tela de configuração do MCP, descrita em [Integração MCP](../04-integracao-mcp.md) e em [Jornadas e telas](../06-jornadas-e-telas.md#telas-do-mvp). Abre pelo item **Agente e MCP** do menu lateral.

## Estrutura

| Área | Conteúdo |
| --- | --- |
| Cabeçalho | Título, botão de informação **i** ao lado do título e uma frase sobre o que o agente faz e o que continua na interface |
| Serviço MCP local | Estado do serviço, detalhes e ações |
| Conexões | Um cartão por cliente: Claude Desktop, Claude Code e Codex |
| Fila de gerações | Pedidos de PDF com origem, estado e ação |

Os painéis laterais "Como os dados circulam" e "O que cada permissão libera" saíram da tela, que agora ocupa uma coluna só. Esse conteúdo foi para o painel de informação.

## Painel de informação

- O botão **i**, ao lado do título, abre um painel lateral "Como funcionam os agentes".
- O painel tem três partes: **Como os dados circulam** (os dados lidos pelo agente podem ser processados fora do computador, e o que nunca passa pelo MCP), **O que cada permissão libera** (as cinco permissões) e **Sempre feito por você** (ações que só acontecem na interface e o lembrete de que os pedidos ficam em Notificações).
- Fecha pelo X, pelo clique fora do painel ou por Esc.

## Estados do serviço

O protótipo tem um seletor **Simular estado do serviço**, marcado como "só no protótipo". O quadro do rodapé do menu acompanha o estado escolhido.

| Estado | O que a tela mostra | Ações |
| --- | --- | --- |
| Não instalado | O que é o serviço e que a instalação não usa terminal. Conexões e fila ficam ocultas. | **Instalar serviço MCP** |
| Instalando | Cinco etapas com a atual destacada: baixar, verificar a autenticidade, instalar no usuário, registrar a inicialização e testar | Nenhuma |
| Ativo | Versão, inicialização e última verificação, numa linha discreta (12,5 px, `--muted`) com os pares "rótulo: valor" lado a lado | **Testar o serviço** e **Desativar o serviço** |
| Indisponível | Hora em que parou e que os pedidos esperam | **Tentar novamente** e **Reinstalar** |
| Desativado | Hora e quantos pedidos foram cancelados | **Ativar o serviço** |

- Fora do estado Ativo, a tela lembra que dá para continuar pela interface e oferece **Ir para Candidaturas**.
- **Desativar o serviço** pede confirmação e informa quantas gerações da fila serão canceladas.
- Cores do indicador: verde ativo, azul instalando, âmbar indisponível e cinza para não instalado e desativado. O nome do estado sempre acompanha a cor.

- **Atualização:** ao abrir, o app compara o serviço instalado com o que veio com ele. Se forem diferentes, reinstala em segundo plano, mantendo dados e conexões. Sessões de agentes já abertas usam a versão nova quando forem reabertas.

## Conexões e permissões

- Cliente conectado: data do último acesso, as cinco permissões como caixas de seleção e **Revogar acesso**.
- Retirar **Gerar PDF** ou **Editar candidaturas** cancela na hora os pedidos pendentes e em execução daquela conexão. Um aviso diz quantos foram cancelados e que marcar de novo não os retoma. Retirar **Editar candidaturas** também cancela os cadastros que aguardam confirmação.
- **Revogar acesso** pede confirmação, retira todas as permissões e cancela os pedidos e cadastros pendentes da conexão.
- **Conectar** abre um painel lateral. No topo, o aviso de que o que o agente ler pode ser processado fora do computador e que ele receberá as cinco permissões, que a pessoa pode desmarcar depois. Em seguida, os passos do cliente: o instalador da extensão no Claude Desktop, ou um comando com **Copiar** no Claude Code e no Codex. A tela espera a conexão sozinha ([como é reconhecida](03-primeiro-uso.md#como-a-conexão-é-reconhecida)).
- **Uma conexão nova vem com as cinco permissões marcadas** (decisão de 11 de dezembro de 2026). O botão **Escolher as permissões** virou **Concluir** (liberado quando a conexão chega) e o aviso "sem permissões" só aparece se a pessoa desmarcar todas. Desmarcar vale na hora, com os avisos de cancelamento descritos acima. Conexões que já existiam mantêm o que tinham, e reconectar depois de **Revogar acesso** traz as cinco marcadas de novo.
- O passo a passo que o agente segue, em etapas e com a decisão da pessoa em cada uma, está em [Fluxo por etapas](../04-integracao-mcp.md#fluxo-por-etapas). Esta tela não mostra a etapa de cada candidatura: o que espera a pessoa aparece em [Notificações](05-notificacoes.md#pacote-da-candidatura).
- **A confirmar:** os comandos mostrados (`claude mcp add apply-nook -- apply-nook-mcp` e o equivalente do Codex) são ilustrativos. O nome do executável será definido na implementação.

## Fila de gerações

- Colunas: currículo (candidatura e versão), pedido por (ícone e nome do cliente, ou Interface), estado com detalhe e ação.
- Estados: **Em execução**, **Pendente**, **Concluído**, **Falha de geração** e **Cancelado**. Cada um tem marcador próprio além do nome.
- Pedidos pendentes ou em execução têm **Cancelar geração**. Pedidos concluídos têm **Ver análise**.
- Quando um pedido feito por um agente termina, falha ou é cancelado, o resultado também vira um aviso em [Notificações](05-notificacoes.md).
- Com o serviço indisponível, os pedidos abertos mostram "Aguardando o serviço voltar".

## Ícones dos clientes

- Cada cartão de conexão mostra o ícone do cliente no lugar das iniciais: o ícone do app Claude (símbolo laranja num quadrado arredondado) para Claude Desktop e Claude Code, e o símbolo da OpenAI, em preto sobre um quadrado branco, para o Codex.
- Os arquivos vieram das fontes oficiais em 4 de dezembro de 2026: o kit de imprensa da Anthropic ("ClaudeIcon-Rounded.svg") e a página de marca da OpenAI ("Blossom_Light.svg", só o símbolo, sem a grade de construção). As cores e as proporções são as originais.
- **Antes de lançar:** as duas empresas exigem aprovação para usar as marcas em produtos de terceiros. Anthropic: marketing@anthropic.com ([diretrizes](https://www.anthropic.com/legal/trademark-guidelines)). OpenAI: partnercomms@openai.com ([diretrizes](https://openai.com/brand/)). As regras proíbem mudar cor e proporção, sugerir parceria ou patrocínio e dar à marca mais destaque que ao nome do Apply Nook.

## Pontos em aberto

- Onde ficam os logs técnicos e se a pessoa pode consultá-los.
- Se a tela mostra as solicitações de cadastro aguardando confirmação ou se elas ficam só no Início e na futura central de notificações.
- O primeiro uso, com **Instalar serviço MCP** e **Agora não**, está em [Primeiro uso](03-primeiro-uso.md).
