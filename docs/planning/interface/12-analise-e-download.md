# Análise e download

Tela do resultado da análise do PDF e do download, descrita em [Currículos e análise ATS](../03-curriculos-e-ats.md#estado-da-verificação-e-download). Abre por **Gerar PDF e analisar** na revisão aprovada e por **Ver análise** na fila do MCP.

## Estrutura

| Área | Conteúdo |
| --- | --- |
| Trilha e cabeçalho | Candidaturas / cargo / Versão 3 / Análise e download. Resumo em uma frase, por exemplo "Dos 7 pontos da vaga, 3 estão cobertos, 2 em parte…". Ação **Voltar para a candidatura**. |
| Aviso de situação | Aparece nos estados de falha ou de comparação indisponível |
| Legibilidade do PDF | Resultado (Legível, Inconclusiva, Reprovada) e a lista de verificações, com avisos menores e sua orientação |
| Cobertura da vaga | Apontamentos por requisito, sem nota geral, com filtro por classificação |
| Coluna lateral (fixa ao rolar) | **Baixar o PDF**, envio presumido, **Melhorar o currículo** e dados da geração |

## Apontamentos

- Cada apontamento mostra o tipo (Requisito, Diferencial ou Dependência sugerida), o trecho da vaga, a classificação, a evidência encontrada no PDF e, conforme o caso, **O que falta**, **Motivo** e **Ação sugerida**.
- As classificações seguem a especificação: **Coberto**, **Parcial**, **Ausente no PDF** e **Depende de revisão**. Cada uma tem ícone próprio (círculo com visto, meio preenchido, tracejado com traço, com interrogação) além do nome. Só **Coberto** usa a cor de destaque. As outras são neutras.
- O filtro mostra a quantidade de cada classificação e esconde as que não têm apontamentos.

## Estados

O protótipo tem um seletor **Simular resultado**, marcado como "só no protótipo", para mostrar os estados da especificação:

| Estado | Legibilidade | Cobertura | Download |
| --- | --- | --- | --- |
| Legível | Verificações aprovadas e um aviso menor | Apontamentos completos | **Baixar PDF** |
| Análise inconclusiva | Extração expirou, sem outra evidência de perda | Fica de fora, com explicação | **Baixar PDF mesmo assim** (botão secundário) e **Tentar a análise de novo** |
| Legibilidade reprovada | Perda comprovada, com a causa provável | Os pontos afetados passam a **Depende de revisão**, com o motivo "Extração incompleta" | Bloqueado, com **Corrigir numa nova revisão** |
| Idiomas diferentes | Verificada | Indisponível, com os idiomas e o link para mudar o idioma na montagem | **Baixar PDF**, com aviso |
| Falha ao gerar | Sem PDF, com o motivo | Indisponível | **Tentar gerar de novo** |

O aviso de reprovação e o de falha usam o fundo `--danger-bg`. Os outros usam o fundo de aviso informativo.

## Resultado que mudou ao recriar o PDF

- Opção **Resultado mudou** do seletor. O aviso diz que a geração 1 (em segundo plano, pelo agente) e a geração 2 (recriada para baixar) têm resultados diferentes, com a contagem de pontos cobertos de cada uma.
- O apontamento que mudou ganha a linha **Na geração 1**, com a classificação anterior e o motivo.
- A nota de dados da geração explica que os bytes mudaram e que as duas gerações ficam no histórico. O download continua liberado.

## Download

- O nome do arquivo é editável. **Baixar PDF** abre a janela do sistema para escolher a pasta. No protótipo essa janela é simulada e marcada como tal.
- Salvo: a tela mostra a pasta e o nome, e confirma que o hash foi conferido com a geração exibida.
- Cancelado: a tela avisa que a versão e o relatório continuam disponíveis e que o envio presumido continua aberto.
- Um segundo seletor, **Ao salvar**, simula o que pode acontecer depois de escolher a pasta:
  - **Falha ao gravar:** "Não foi possível gravar o PDF", com o motivo provável e a garantia de que nenhum arquivo que já estava na pasta foi alterado. Ação **Tentar de novo**.
  - **Falha no registro:** "PDF salvo, mas a referência ficou pendente". **Selecionar o arquivo salvo** confere o hash e completa a referência sem gerar outro PDF.
  - **Reprovação com a janela aberta:** o download é interrompido, a tela passa para o estado de legibilidade reprovada e o aviso explica que a reprovação chegou enquanto a janela de salvar estava aberta e que nenhum arquivo foi gravado.

## Envio presumido

Nos estados com geração apta (legível, inconclusiva com download liberado e idiomas diferentes), um quadro avisa que a primeira geração apta da versão registrou um envio presumido com detalhes pendentes, e que a situação atual foi mantida. As ações são **Documentar o envio**, que leva ao detalhe da candidatura, e **Não enviei esta versão**, que descarta a indicação e a deixa no histórico.

## Dados da geração

Número da geração, revisão, versão do anúncio, idioma do currículo, hash SHA-256 abreviado, motor e modelo e versão das regras de análise. Uma nota explica que o pedido em segundo plano do agente gerou a geração 1 e que, para baixar, o app recria o PDF e analisa os novos bytes.

## Pontos em aberto

- Se o seletor de estados vira um conjunto de quadros separados no canvas quando o design for fechado.
