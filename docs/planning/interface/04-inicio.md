# Tela Início

A tela **Início** passa a ser a tela de entrada do aplicativo. Ela reúne o que pede atenção agora e a visão geral da busca. A lista completa de candidaturas fica em uma tela própria ([Lista de candidaturas](06-lista-de-candidaturas.md)).

A especificação original não previa esta tela: a lista de candidaturas era a primeira tela e concentrava o cadastro rápido e os avisos.

## Conteúdo, de cima para baixo

| Bloco | Conteúdo | Ação |
| --- | --- | --- |
| Cabeçalho | Data atual por extenso ("Quarta, 3 de dezembro") e o título "O que precisa da sua atenção" | — |
| Cards de próximas ações | Quatro cards só com a quantidade de registros | O card inteiro abre a lista já filtrada |
| Gráficos | Pizza de candidaturas ativas por situação e gráfico de linhas de atividade semanal | Link **Ver todas** abre a lista |
| Cadastro rápido | Cargo, empresa e **Já enviei o currículo** | **Adicionar candidatura** |

O aviso de cadastro do agente aguardando confirmação saiu do Início. Ele e os outros pedidos dos agentes ficam em [Notificações](05-notificacoes.md).

## Cards de próximas ações

Cada card mostra um ícone, o nome e a quantidade. Os itens não aparecem no card: a pessoa clica no card para ver a lista filtrada.

| Card | Conta | Destaque | Destino |
| --- | --- | --- | --- |
| Ações vencidas | Candidaturas ativas cuja próxima ação tem data anterior a hoje e não foi concluída | Número e ícone em vermelho | Lista com o filtro **Vencidas** |
| Para hoje | Candidaturas ativas com próxima ação na data de hoje | Número e ícone em azul | Lista com o filtro **Hoje** |
| Próximos 7 dias | Candidaturas ativas com próxima ação de amanhã até 7 dias depois de hoje | Neutro | Lista com o filtro **Próximos 7 dias** |
| Envios a documentar | Candidaturas com envio presumido ou envio com detalhes pendentes | Neutro | Lista com o filtro **Envios a documentar** |

Regras:

- Um card com quantidade zero continua visível, com o número 0, para manter a grade estável.
- Os quatro cards ficam sempre na mesma linha. Quando a área de conteúdo tem menos de cerca de 820 px, eles passam para duas linhas de dois, sem espaços vazios.
- A contagem considera apenas candidaturas ativas, ou seja, fora de **Encerrada** e não arquivadas.

**A confirmar:** se "Próximos 7 dias" inclui ou não as ações de hoje. No protótipo elas aparecem apenas em "Para hoje".

## Gráfico de candidaturas por situação

Gráfico de pizza com a quantidade de candidaturas ativas em cada situação: **Salva**, **Em preparação**, **Enviada**, **Em processo** e **Oferta**. **Encerrada** fica de fora.

- As fatias não têm número. As quantidades ficam na legenda e no balão. Ao passar o mouse sobre uma fatia, ela e o item correspondente da legenda ficam em destaque e o restante fica esmaecido. Um balão mostra a situação, a quantidade e o percentual.
- O destaque também funciona no sentido inverso: passar o mouse sobre um item da legenda destaca a fatia correspondente.
- A legenda fica sempre abaixo do gráfico, com cor, situação, quantidade e percentual, e termina com a linha **Total**. Ela ocupa uma coluna quando o card é estreito e duas quando o card tem mais de 640 px.
- O gráfico ocupa 3/8 da linha e o gráfico de atividade, 5/8. Em telas estreitas, os dois ficam um embaixo do outro.

## Gráfico de atividade

Gráfico de linhas semanal para a pessoa acompanhar sua constância de uso.

| Item | Definição |
| --- | --- |
| Período | Últimas 8 semanas, incluindo a semana atual. O eixo horizontal mostra a data de início de cada semana. |
| Séries | **Candidaturas cadastradas**, **Currículos gerados** (gerações de PDF) e **Etapas e retornos registrados** |
| Eixo vertical | Quantidade de registros na semana, com todos os valores inteiros marcados |
| Resumo | Frase "Você teve atividade em N delas": semanas com pelo menos um registro em qualquer série |
| Interação | Ao passar o mouse sobre uma semana, aparecem uma linha vertical, um ponto em cada série e um balão com os três valores |

Impacto nos dados: para montar o gráfico, a aplicação precisa da data e do tipo de cada evento: criação da candidatura, geração de PDF e registro de etapa ou retorno. O histórico de movimentações previsto em [Candidaturas e perfil](../02-candidaturas-e-perfil.md) já guarda data e origem. É preciso garantir que as gerações de PDF também entrem nessa contagem.

**A confirmar:**

- Se a semana começa no domingo ou na segunda-feira, e se isso segue o idioma da interface.
- Se as ações feitas pelo agente via MCP contam como atividade da pessoa.
- Se candidaturas arquivadas ou excluídas continuam contando no histórico de atividade.

## Cadastro rápido

O formulário saiu da lista de candidaturas e passou para o Início. As regras não mudam: cargo e empresa são obrigatórios, e **Já enviei o currículo** registra um envio informado pela pessoa ([Candidaturas e perfil](../02-candidaturas-e-perfil.md#documentar-o-envio)).

**Ponto em aberto:** a lista de candidaturas ficou sem uma forma de criar registros. A especificação previa o cadastro rápido nessa tela. Uma opção é colocar um botão **Nova candidatura** no cabeçalho da lista.
