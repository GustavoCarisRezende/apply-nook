# Revisão de currículo

Tela de revisão e aprovação de uma versão, descrita em [Jornadas e telas](../06-jornadas-e-telas.md#telas-do-mvp). Abre pelo botão **Ir para a revisão**, depois de salvar o rascunho na montagem. O protótipo mostra a versão 3 do currículo da Rota Fintech.

## Estrutura

| Área | Conteúdo |
| --- | --- |
| Trilha e cabeçalho | Candidaturas / cargo da vaga / Revisão da versão 3. Título, selo de situação (**Pendente de revisão** ou **Aprovada**) e origem do rascunho. Ações **Voltar para a montagem** e **Aprovar versão**. Depois da aprovação, a ação passa a ser **Gerar PDF e analisar**. |
| Aviso de situação | Rascunho pendente, aprovação retirada por edição ou versão aprovada. Se existe uma versão mais nova, o aviso dá lugar à faixa com **Ver a versão N**. |
| Abas | **Currículo** (padrão) e **Vaga** |
| Mudanças em relação à versão anterior | Resumo das mudanças: itens incluídos, removidos e textos ajustados. A caixa **Destacar no rascunho** liga e desliga as marcas no rascunho. |
| Rascunho | Contato, seções e itens na ordem do currículo. Cada item mostra a fonte no perfil, por exemplo "Perfil › Experiências › Vela Pagamentos". |
| Coluna lateral | Painéis **Aprovação**, **Lacunas** e **Pontos fortes** |
| Aba Vaga | A descrição usada na comparação, com a versão do anúncio e **Abrir a candidatura**; ao lado, etapas e detalhes da vaga |

## Mudanças e fontes

- A comparação é com a versão anterior da mesma candidatura, que é a enviada no protótipo. A versão anterior continua no histórico, sem alteração.
- Com o destaque ligado, itens novos e com texto ajustado ganham borda e barra lateral na cor de destaque e um selo: **Novo nesta versão** ou **Texto ajustado**. Competências novas aparecem com "· nova" e as removidas aparecem riscadas, com borda tracejada e "· removida".
- Todo item mostra de onde veio no perfil. O rascunho só usa fatos confirmados.

## Ajustes

- Experiências e projetos têm o botão de lápis para ajustar o texto direto na revisão, como na montagem. Ajustar não altera o perfil.
- Salvar um ajuste numa versão aprovada retira a aprovação. A tela mostra "A edição retirou a aprovação" e a versão volta a pedir aprovação. Salvar sem mudar o texto não retira a aprovação.
- Pedir mudanças ao agente acontece no próprio agente. A tela não tem chat.

## Aprovação

- O painel lista o que a aprovação fixa: conteúdo (quantidade de itens), idioma do currículo, layout e versão do anúncio.
- **Aprovar versão** abre uma confirmação que repete esses pontos e informa quantas lacunas ainda existem. A pessoa pode aprovar mesmo com lacunas.
- Depois de aprovar, o painel mostra "Aprovada por você" com a hora e a **referência da revisão** com o botão **Copiar**. Ela serve para o agente que pode gerar PDF mas não pode ler candidaturas, como pede a [integração MCP](../04-integracao-mcp.md#da-aprovação-à-geração).

## Lacunas e pontos fortes

- **Lacunas**, com título, ícone, borda e contagem em amarelo: os pontos da vaga que o rascunho não sustenta por inteiro, com a situação (Em parte, Fora da seleção, Sem evidência no perfil, Revisar por conta própria), o tipo, o trecho da vaga e uma orientação. Quando a solução é uma sugestão do agente, a lacuna oferece **Ver nas notificações**; quando depende de um dado novo no perfil, **Atualizar o perfil**.
- **Pontos fortes**: os pontos da vaga que o rascunho comprova, com o trecho e onde está a evidência.

## Atualização enquanto o agente escreve

- A tela lê o banco de novo quando outro processo grava nele (a cada 2 segundos, pelo contador de mudanças). Ajustes no mesmo rascunho aparecem sozinhos, sem apagar o que a pessoa está digitando.
- Quando o agente grava uma **versão nova**, a tela continua na versão aberta e mostra a faixa "O agente salvou a versão N" com o botão **Ver a versão N**.

## Pontos em aberto

- Se a revisão deve mostrar também o texto original do perfil ao lado do texto ajustado.
- Se a aprovação com lacunas pede uma confirmação extra.
- Onde a pessoa escolhe o layout do currículo. O protótipo mostra um único modelo, "Clássico", em uma coluna.
