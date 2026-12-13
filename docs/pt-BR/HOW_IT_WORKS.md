# Como funciona: regras e decisões

[English](../en-US/HOW_IT_WORKS.md) · [Índice](README.md)

## Princípios

- **O perfil é a fonte da verdade.** Um currículo só afirma o que o perfil diz. Nem o app nem um agente inventam datas, senioridade, certificações, resultados ou tecnologias; um requisito sem base continua como lacuna visível.
- **A pessoa decide.** Aprovar um currículo, salvar um PDF, confirmar uma sugestão e conceder permissões só acontecem no app.
- **O agente recebe texto filtrado.** Dados de contato nunca chegam a ele, e o que foi escondido não pode ser gravado de volta ([detalhes](MCP.md)).
- **Local em primeiro lugar.** Sem conta e sem servidor. Os dados são um arquivo SQLite.
- **Sem nota.** A compatibilidade aparece requisito a requisito, com o trecho que a sustenta.

## Candidaturas

- Cargo e empresa são os únicos campos obrigatórios.
- Uma possível duplicata (mesmo link, ou mesmo cargo e empresa) pede uma decisão antes de criar outra.
- Editar a descrição guarda a versão anterior. Mudar **só a formatação** (mesmas palavras, mesmos requisitos lidos) mantém a versão e as aprovações.
- Mudanças de situação, etapas concluídas, retornos e envios vão para o histórico, com quem os fez.

## Versões do currículo e aprovação

- Cada candidatura tem as próprias versões. A aprovação fixa o conteúdo selecionado do perfil, o idioma, o layout e a versão da descrição.
- Editar o rascunho, a descrição ou um item do perfil **que a versão usa** retira a aprovação para pedidos novos. Outras mudanças no perfil a preservam.
- Uma geração já pedida termina com a cópia aprovada, mesmo que as fontes mudem.
- Uma versão nova não apaga as antigas: elas ficam no histórico.

## O PDF

- Uma coluna, texto selecionável, contato no corpo, sem tabelas, caixas de texto ou ícones no lugar de palavras.
- Uma linha de atividade só ganha marcador quando foi escrita com `- `.
- Depois de gerar, o texto é extraído dos mesmos bytes e comparado com o que deveria estar lá. É a verificação de **legibilidade**: perda de conteúdo comprovada bloqueia o download até a correção; uma verificação inconclusiva permite baixar com aviso.
- O compromisso é um PDF que passa nessas verificações documentadas. Nenhuma ferramenta garante que todo sistema de triagem leia todo PDF.

## Cobertura da vaga

Os requisitos são lidos da descrição (obrigatório, desejável, tempo mínimo) e procurados no texto extraído do PDF, quando vaga e currículo estão no mesmo idioma (`pt-BR` ou `en-US`).

| Resultado | Significado |
|---|---|
| Coberto | O texto atende à condição. Em “Java ou Kotlin”, um basta. |
| Parcial | Atende em parte. Competência que só aparece na lista, sem experiência ou projeto que a descreva, é parcial. |
| Ausente no PDF | Sem evidência positiva. “Sem experiência com AWS” não é evidência. |
| Depende de revisão | Ambíguo, fora das regras do comparador ou insuficiente para concluir (por exemplo, uma duração que não dá para calcular). |

Tecnologias relacionadas só são sugeridas quando o perfil as confirma (Java numa vaga de Spring Boot); caso contrário viram perguntas para a pessoa.

## Envios

O primeiro PDF apto para download da versão atual de uma candidatura ativa registra um envio **presumido** e move *Salva* ou *Em preparação* para *Enviada*. A pessoa pode documentá-lo (data, canal, arquivo) ou descartá-lo; descartar restaura a situação anterior quando a presunção era a única causa.

## Decisões que vale conhecer

| Decisão | Motivo |
|---|---|
| Interface nativa em Rust com Slint, sem WebView | Visual igual no Windows e no Linux, menos memória |
| PDF gerado por um auxiliar separado com Typst embutido | App e serviço ficam leves; a mesma entrada gera os mesmos bytes |
| Serviço em segundo plano separado e opcional | O agente pode pedir um PDF com o app fechado |
| Conexão nova de agente começa com as cinco permissões | Escolha para um primeiro uso mais fluido; cada uma pode ser desmarcada quando quiser |
| Atualização só avisa | Sem troca automática de programas; a única conexão de saída pode ser desligada |

A especificação original, com os cenários de aceite, está em [`docs/planning`](../planning/README.md).
