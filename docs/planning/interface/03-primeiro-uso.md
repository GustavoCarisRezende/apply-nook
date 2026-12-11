# Primeiro uso

Tela da primeira abertura do app, descrita em [Jornadas e telas](../06-jornadas-e-telas.md#primeiro-uso) e na [Integração MCP](../04-integracao-mcp.md#primeira-configuração). Ocupa a janela inteira, sem o menu lateral, com um cartão central e o indicador "Passo X de 3".

## Passos

| Passo | Conteúdo | Ações |
| --- | --- | --- |
| 1. Boas-vindas | O que o app faz, em três pontos: candidaturas num lugar só, currículos fiéis ao perfil e PDF conferido. Lembra que tudo fica no computador. | **Começar** e **Importar meus dados** |
| 2. Agente de IA | O que o serviço MCP permite e como os dados circulam (o que passa e o que nunca passa pelo MCP) | **Instalar serviço MCP** e **Agora não**. A nota diz que a instalação não usa terminal e pode ser feita depois em Agente e MCP. |
| 2a. Instalação | As cinco etapas da instalação, uma por vez | Em caso de falha: **Tentar de novo** e **Continuar sem o agente** |
| 2b. Conectar um agente | Escolha entre Claude Desktop, Claude Code e Codex, com os ícones. Depois, o aviso de que o que o agente ler pode ser processado fora do computador e de que ele receberá as cinco permissões (a pessoa pode desmarcá-las depois em Agente e MCP), e os passos do cliente escolhido (instalador da extensão ou comando com **Copiar**). | **Continuar** (liberado quando a conexão chega) e **Conectar depois** |
| 3. Pronto | Resultado: serviço pronto (e o agente conectado com as cinco permissões) ou "sem agente por enquanto". Indica o perfil como próximo passo. | **Preencher o perfil** e **Ir para o Início** |

- **Agora não** e **Continuar sem o agente** levam direto ao passo 3, na versão sem agente.
- A conexão criada no primeiro uso vem com as cinco permissões, como na tela Agente e MCP (decisão de 11 de dezembro de 2026).
- O protótipo tem a caixa **Simular falha na instalação** ("só no protótipo"): a primeira tentativa falha na etapa de teste e a segunda funciona.

## Importar meus dados

- Na tela de boas-vindas, **Importar meus dados** abre o seletor de arquivo e usa a mesma cópia de [Backup e restauração](16-backup-e-restauracao.md). A tela mostra o arquivo, a data e o conteúdo antes de **Importar**, ou explica por que a cópia não serve.
- Depois de importar, o app segue para a etapa opcional do agente, porque as conexões não fazem parte da cópia. O passo 3 não pede para preencher o perfil.

## Como a conexão é reconhecida

Cada conexão tem uma credencial própria, que vai no comando ou no trecho de configuração. Quando o cliente abre, ele inicia o `apply-nook-mcp` com essa credencial, e o app registra o contato ao fim da abertura da sessão MCP. A tela espera sozinha, sem botão de teste. Depois de 45 segundos sem contato, ela mostra o que conferir e continua esperando.

## Perfil passo a passo

**Preencher o perfil** abre um formulário em etapas, na janela inteira e sem o menu lateral (decisão de 6 de dezembro de 2026). A tela [Perfil profissional](09-perfil-profissional.md) fica para mudanças futuras.

- São sete etapas: identificação e contato, experiências, projetos, formação, competências, idiomas e links. Certificações e trabalho voluntário ficam só na tela do perfil.
- Só o nome é obrigatório. As outras etapas podem ser puladas com **Pular esta etapa**.
- **Salvar e adicionar mais** grava o item e abre um formulário vazio. Os itens já salvos aparecem no topo, com **Editar**.
- **Continuar** e **Voltar** gravam o que foi digitado. Cada item entra no perfil na hora, então sair no meio não perde o que já foi salvo.
- **Preencher depois** leva ao Início. Enquanto o perfil não tiver experiência nem projeto, a tela do perfil oferece o passo a passo de novo.

## Pontos em aberto

- Se o primeiro uso volta a aparecer quando a pessoa restaura um backup em outro computador.
