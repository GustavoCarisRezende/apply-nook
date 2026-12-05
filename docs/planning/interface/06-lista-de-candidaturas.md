# Lista de candidaturas

A lista ficou dedicada a encontrar e filtrar candidaturas. O aviso de pedido do agente, os cards de resumo e o cadastro rápido foram para a [tela Início](04-inicio.md).

## Conteúdo

| Bloco | Conteúdo |
| --- | --- |
| Cabeçalho | Título, quantidade de candidaturas ativas e busca por cargo ou empresa |
| Filtro por situação | Abas **Ativas**, **Salva**, **Em preparação**, **Enviada**, **Em processo**, **Oferta** e **Encerradas**, cada uma com sua quantidade |
| Filtro por próxima ação | **Qualquer**, **Vencidas**, **Hoje**, **Próximos 7 dias** e **Envios a documentar**, cada um com sua quantidade |
| Tabela | Colunas Vaga, Situação, Próxima ação, Currículo e Atualizada |

A tabela é ordenada pela próxima ação, com as vencidas primeiro.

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
