# Arquivadas

Lista das candidaturas arquivadas, prevista em [Jornadas e telas](../06-jornadas-e-telas.md#telas-do-mvp) como "acesso aos arquivados". Abre pelo item **Arquivadas** do menu lateral.

## Estrutura

- Cabeçalho com a quantidade de candidaturas arquivadas e busca por cargo ou empresa, que ignora maiúsculas e acentos.
- Aviso: candidaturas arquivadas saem da lista e do Início e não aparecem nos lembretes, o histórico fica guardado e **Recuperar** devolve a candidatura na mesma situação.
- Tabela no mesmo padrão da [lista de candidaturas](06-lista-de-candidaturas.md): mesma grade, mesmo cabeçalho de colunas e mesmo destaque da linha ao passar o mouse.
  - **Vaga**: cargo em destaque, com link para o [detalhe da candidatura arquivada](08-detalhe-da-candidatura.md#candidatura-arquivada) e, abaixo, empresa · modalidade e local.
  - **Situação**: a situação no momento do arquivamento com o contador de etapas X/Y, como na lista. Oferta com todas as etapas concluídas mostra o ícone de dinheiro, e Encerrada mostra o ícone de concluído, sem contador.
  - **Currículo**: a versão e seu estado ("Versão 1 · enviada", "Versão 2 · aprovada" ou "Sem currículo") e, abaixo, como foi enviado ou o que está acontecendo.
  - **Arquivada**: data do arquivamento, alinhada à direita, no lugar de "Atualizada".
  - **Ações**: Recuperar e Excluir. Não há a coluna Próxima ação, porque candidaturas arquivadas não têm lembretes.
- A lista é ordenada pela data de arquivamento, da mais recente para a mais antiga.
- Uma geração pedida antes de arquivar continua e o resultado vai para o histórico. A linha avisa isso, como pede a especificação.

## Ações

- **Recuperar**: a candidatura sai desta lista e volta para Candidaturas. Uma mensagem confirma a situação em que ela voltou e oferece **Ver em Candidaturas**.
- **Excluir** (ícone de lixeira): pede confirmação, lista o que será removido (candidatura, descrição, histórico, notas, envios, versões e relatórios), avisa que gerações em andamento serão canceladas e que os PDFs baixados continuam nas pastas. O botão de confirmação é **Excluir definitivamente**, no estilo de exclusão.
- Lista vazia: "Nenhuma candidatura arquivada." Busca sem resultado: "Nenhuma candidatura arquivada corresponde a…".

## Pontos em aberto

- Se a exclusão também fica disponível para candidaturas ativas só pelo detalhe, como hoje.
