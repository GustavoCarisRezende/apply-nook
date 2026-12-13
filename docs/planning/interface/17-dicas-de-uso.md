# Dicas de uso

Tela com pedidos prontos para o agente de IA, abaixo de **Arquivadas** no menu. Serve para quem ainda não sabe o que pedir e para lembrar o que o app permite fazer por conversa.

## Estrutura

| Área | Conteúdo |
| --- | --- |
| Cabeçalho | "Dicas de uso", a explicação de que se troca o que está entre colchetes e o link **Abrir Agente e MCP** |
| Cartões (2 colunas, uma em telas estreitas) | Título, explicação, o prompt numa caixa tracejada e **Copiar prompt**, que passa a mostrar **Copiado** |

Os oito pedidos: cadastrar uma vaga, montar o currículo, revisar o perfil, registrar o que aconteceu, preparar para a entrevista, formatar vagas antigas, resumo da semana e gerar o PDF aprovado. Os textos ficam em `app/apps/desktop/ui/screens/tips.slint`, com tradução para o inglês.

## Regras

- Os prompts citam o Apply Nook pelo nome, para o agente escolher a integração certa.
- Nenhum prompt pede que o agente invente ou complete fatos.
- A tela não grava nem envia nada: só copia o texto.
