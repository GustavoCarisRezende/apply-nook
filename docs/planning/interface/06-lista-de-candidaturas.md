# Lista de candidaturas

A lista ficou dedicada a encontrar e filtrar candidaturas. O aviso de pedido do agente, os cards de resumo e o cadastro rápido foram para a [tela Início](04-inicio.md).

## Conteúdo

| Bloco | Conteúdo |
| --- | --- |
| Cabeçalho | Título, quantidade de candidaturas ativas, busca por cargo ou empresa e **Nova candidatura** (única ação primária da tela) |
| Filtro por situação | Abas **Ativas**, **Salva**, **Em preparação**, **Enviada**, **Em processo**, **Oferta** e **Encerradas**, cada uma com sua quantidade |
| Filtro por próxima ação | **Qualquer**, **Vencidas**, **Hoje**, **Próximos 7 dias** e **Envios a documentar**, cada um com sua quantidade |
| Tabela | Colunas Vaga, Situação, Próxima ação, Currículo e Atualizada |

A tabela é ordenada pela próxima ação, com as vencidas primeiro.

## Hierarquia

Aplica as regras de [Hierarquia](02-padroes-de-design.md#hierarquia) à lista:

- **Dois níveis de filtro com pesos diferentes.** As abas de situação (pílulas) são a navegação principal. O filtro por próxima ação é secundário: botões com contorno, e o selecionado usa `--info-bg` e `--link`, nunca o preenchimento `--primary`, que fica reservado à ação **Nova candidatura**. O contador de **Vencidas** fica em `--danger` quando maior que zero e o filtro não está selecionado.
- **Cada linha é um link inteiro** (área de clique e foco), com hover em `--hover` e uma seta à direita que escurece no hover. O nome acessível resume cargo, empresa, situação e próxima ação.
- **Vaga e Próxima ação são as colunas de leitura.** O cargo usa 15 px/600; a ação usa 14 px/500 e quebra em até duas linhas em vez de cortar com reticências. **Currículo** e **Atualizada** ficam em 13 px, sem destaque. "Sem currículo" aparece em itálico e só ganha a segunda linha quando há o que dizer.
- **Situação com progresso visível:** nome em 600 e, abaixo, uma barra de 4 px com o X/Y. **Oferta** com todas as etapas concluídas troca a barra pelo ícone de dinheiro; **Encerrada** troca pelo ícone de concluído.
- **Abaixo de 980 px de largura da lista** o cabeçalho da tabela some e cada linha vira um bloco: vaga e situação em cima, próxima ação no meio, currículo e data embaixo.
- Sem resultados, a tabela mostra a mensagem e **Limpar filtros**.

## Nova candidatura

Painel lateral aberto por **Nova candidatura**, com os campos em três grupos: **Vaga** (cargo*, empresa*, link), **Descrição da vaga** (opcional) e **Envio** ("Já enviei o currículo"). Campos obrigatórios vazios mostram "Preencha este campo." Ao salvar, a candidatura entra no topo da lista (situação **Salva**, ou **Enviada** se marcada como já enviada) e uma faixa confirma com o link **Abrir candidatura**. A verificação de duplicadas (mesmo link, ou mesmo cargo e empresa) continua como descrita em [Candidaturas e perfil](../02-candidaturas-e-perfil.md).

## Filtros

- Os três filtros se combinam: situação **e** próxima ação **e** busca.
- **Ativas** é o filtro de situação padrão e exclui **Encerrada**. Arquivadas ficam fora da lista e têm sua própria entrada no menu.
- Os contadores do filtro por próxima ação consideram só as candidaturas ativas.
- Com qualquer filtro diferente do padrão, aparece **Limpar filtros**, que volta para Ativas, Qualquer e busca vazia.
- Sem resultados, a tabela mostra "Nenhuma candidatura corresponde a este filtro."

### Filtro por próxima ação

As definições são as mesmas dos cards do Início, para que o número do card e a lista filtrada sempre coincidam.

| Filtro | Regra |
| --- | --- |
| Vencidas | Próxima ação pendente com data anterior a hoje |
| Hoje | Próxima ação pendente com data de hoje |
| Próximos 7 dias | Próxima ação pendente de amanhã até 7 dias depois de hoje |
| Envios a documentar | Envio presumido ou envio com detalhes pendentes |

### Abertura a partir do Início

Cada card do Início abre a lista com o filtro correspondente já aplicado. Na implementação, o filtro pode ir como parâmetro da rota (ex.: `/candidaturas?acao=vencidas`), para que o botão Voltar e um link copiado mantenham o filtro.

No canvas, a lista filtrada aparece em pranchetas próprias porque as pranchetas não compartilham estado. Não são telas separadas na aplicação.

## Colunas da tabela

| Coluna | Conteúdo |
| --- | --- |
| Vaga | Cargo (link para o detalhe) e, abaixo, empresa, modalidade e local |
| Situação | Nome da situação e o progresso das etapas no formato X/Y. Ver [Etapas dinâmicas](07-etapas-dinamicas.md). |
| Próxima ação | Descrição da ação e, abaixo, o prazo. O prazo fica em vermelho quando vencido, em azul quando é hoje e neutro nos demais casos. |
| Currículo | Versão registrada e seu estado (ex.: "Versão 2 · enviada", "Rascunho pendente de revisão", "Sem currículo") e, abaixo, o canal e a data do envio ou o que falta |
| Atualizada | Data da última alteração ("Hoje", "Ontem" ou dia e mês) |

## Situações sem cores múltiplas

Cada situação não tem mais uma cor própria (antes eram cinza, âmbar, azul, roxo, verde e contorno). As situações aparecem em texto na cor padrão, com duas exceções:

- **Oferta** fica em verde e negrito.
- **Encerrada** fica com o texto mais apagado.

A cor de alerta (vermelho) fica reservada para prazos vencidos.
