# Apply Nook

Especificação da primeira versão

O Apply Nook é um aplicativo open-source que a pessoa baixa e usa localmente para organizar candidaturas, manter seu histórico profissional e preparar currículos para vagas específicas. O símbolo do aplicativo é `a.`.

## Documentos

| Documento | Conteúdo |
| --- | --- |
| [Visão e escopo](01-visao-e-escopo.md) | Público, resultados esperados e escopo da primeira versão |
| [Candidaturas e perfil](02-candidaturas-e-perfil.md) | Fluxos, informações, estados e regras de histórico |
| [Currículos e análise ATS](03-curriculos-e-ats.md) | Montagem, revisão, PDF, comparador e dependências entre competências |
| [Integração MCP](04-integracao-mcp.md) | Capacidades, permissões, fluxo e erros que o agente deve receber |
| [Decisões e critérios de aceite](05-decisoes-e-criterios.md) | Decisões confirmadas, pontos em aberto e cenários de aceite |
| [Jornadas e telas](06-jornadas-e-telas.md) | Primeiro uso, montagem manual ou pelo agente, revisão, download e preparação para entrevistas |
| [Arquitetura e validação técnica](07-proposta-tecnica.md) | Stack de referência, arquitetura local, instalação do MCP, geração de PDF e prova de conceito |
| [Lançamento e atualizações](08-lancamento.md) | Pacotes, CI, publicação de uma versão e aviso de atualização |
| [Interface](interface/README.md) | As telas da primeira versão, padrões de design e decisões de interface, com o link para o canvas de design |

## Escopo confirmado

- **Candidaturas e perfil.** Consultar, criar e atualizar candidaturas pela interface ou pelo MCP conforme as permissões. Arquivar, recuperar, excluir e editar o perfil pela interface. O cadastro rápido começa com cargo e empresa. Para candidaturas ativas, a primeira geração apta da revisão atual registra um envio presumido e avança de **Salva** ou **Em preparação** para **Enviada**.
- **Currículos e ATS.** Criar e revisar um currículo por vaga com ou sem agente. O comparador apresenta apontamentos por requisito e usa vaga e currículo no mesmo idioma. Uma análise inconclusiva permite baixar com aviso. Perda de texto relevante comprovada exige correção e verificação.
- **Plataformas e idiomas.** O lançamento é para Windows e Linux, com interface nativa em Rust e Slint. A interface e os relatórios estão previstos em português do Brasil (`pt-BR`) e inglês dos EUA (`en-US`).
- **MCP.** Serviço local opcional para Claude Desktop, Claude Code e Codex, com instalação em um clique. A geração em segundo plano usa a revisão aprovada na solicitação e exige permissão para gerar PDF e editar candidaturas.

## Pontos em aberto

O registro de decisões reúne as escolhas sobre perfil e transferência entre instalações e os detalhes de lançamento a confirmar, além das pendências de produto: atualização ao vivo da Revisão, revisão visual das telas, nova logo, atualizações automáticas e CI/CD. As pendências do MCP estão em [Integração MCP](04-integracao-mcp.md#pendente). O piloto de sugestões locais para vagas de tecnologia segue após o editor manual. [Decisões em aberto e planejamento do piloto](05-decisoes-e-criterios.md)

## Validação técnica

O motor e o extrator do PDF, a matriz de pacotes e clientes e as metas de tamanho, memória e tempo são candidatos à prova de conceito. Os critérios de aceite descrevem os resultados esperados para a implementação. [Arquitetura e validação técnica](07-proposta-tecnica.md) · [Critérios de aceite](05-decisoes-e-criterios.md#cenários-de-aceite)
