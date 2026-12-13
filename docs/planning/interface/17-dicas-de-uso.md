# Dicas de uso

Tela com pedidos prontos para o agente de IA, abaixo de **Arquivadas** no menu. Serve para quem ainda não sabe o que pedir e para lembrar o que o app permite fazer por conversa.

## Estrutura

A tela mostra uma dica por vez: a lista serve para achar o que se quer fazer, e o detalhe, para ler e copiar.

| Área | Conteúdo |
| --- | --- |
| Cabeçalho | "Dicas de uso" e uma frase: escolher, copiar e colar na conversa com o agente |
| Lista (300 px, à esquerda) | Só ícone e título de cada tarefa, em três grupos. No fim, "Ainda não conectou um agente?" com **Abrir Agente e MCP** |
| Detalhe (à direita) | Título, uma frase sobre o que o agente faz, o prompt com os `[trechos a trocar]` destacados, **Copiar prompt** (passa a **Copiado**) e **O que acontece depois** |

Abaixo de 760 px de conteúdo, a lista ocupa a largura toda e o detalhe abre logo abaixo do item escolhido.

| Grupo | Dicas |
| --- | --- |
| Da vaga ao PDF | Cadastrar uma vaga, montar o currículo, gerar o PDF aprovado |
| Depois de enviar | Registrar o que aconteceu, preparar para a entrevista, resumo da semana |
| Cuidar dos dados | Revisar o perfil profissional, formatar vagas antigas |

Os textos ficam em `app/apps/desktop/ui/screens/tips.slint`, com tradução para o inglês.

## Regras

- Os prompts citam o Apply Nook pelo nome, para o agente escolher a integração certa.
- Nenhum prompt pede que o agente invente ou complete fatos.
- A tela não grava nem envia nada: só copia o texto.
- "O que acontece depois" diz onde o resultado aparece (Notificações, Candidaturas ou só na conversa) e precisa acompanhar o comportamento do MCP.
