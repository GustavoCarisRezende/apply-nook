# Agentes de IA e MCP

[English](../en-US/MCP.md) · [Índice](README.md)

O Apply Nook conversa com clientes de IA pelo [Model Context Protocol](https://modelcontextprotocol.io). Claude Desktop, Claude Code e Codex, rodando no mesmo computador, são os clientes suportados.

## Configurar

1. Abra **Agente e MCP** e instale o serviço local (um clique, sem administrador).
2. Escolha **Conectar** em um cliente. O app mostra o que fazer:
   - **Claude Code:** `claude mcp add apply-nook -- "<caminho>/apply-nook-mcp" stdio --token <TOKEN>`
   - **Codex:** `codex mcp add apply-nook -- "<caminho>/apply-nook-mcp" stdio --token <TOKEN>`
   - **Claude Desktop:** acrescente ao arquivo de configuração o item `apply-nook` mostrado pelo app.
3. Reinicie o cliente. O app espera naquela tela e avisa quando a conexão chegar.

O token identifica aquela conexão. Trate como senha; revogar a conexão o inutiliza.

## Permissões

Uma conexão nova tem as cinco; desmarque qualquer uma quando quiser.

| Permissão | O agente pode |
|---|---|
| Ler candidaturas | Ver candidaturas, descrições, etapas, histórico e versões |
| Editar candidaturas | Cadastrar e atualizar vagas, etapas, retornos, próximas ações e envios informados |
| Ler perfil | Consultar fatos profissionais confirmados |
| Preparar currículos | Salvar rascunhos de currículo com esses fatos |
| Gerar PDF | Pedir o PDF de uma versão **aprovada** (também exige *Editar candidaturas*) |

## O que o agente nunca recebe

Dados de contato, notas privadas, o PDF e onde ele foi salvo. Um agente não aprova versões, não confirma a própria sugestão, não se dá permissões, não arquiva nem exclui.

O que o agente tiver permissão de ler pode ser processado pelo fornecedor dele, fora do seu computador.

## Ferramentas

| Etapa | Ferramentas |
|---|---|
| Registrar a vaga | `list_applications`, `get_application`, `create_application`, `update_application`, `get_intake_request`, `propose_intake_resolution` |
| Preparar o currículo | `query_profile`, `get_profile_review`, `suggest_profile_skill`, `suggest_profile_evidence`, `suggest_profile_aliases`, `suggest_profile_bullets`, `suggest_profile_project`, `save_resume_draft` |
| Esperar a pessoa | `wait_for_batch`, `get_current_revision` |
| PDF e análise | `request_pdf_generation`, `get_generation`, `get_analysis` |

As respostas trazem um bloco `workflow` com a etapa (register, prepare, approval, pdf, adjust, done), quem está esperando (agente, pessoa ou serviço), o próximo passo e o que falta. Uma ferramenta usada fora da etapa continua funcionando, com orientação; as escritas mantêm as verificações de permissão, versão e aprovação.

Sugestões sobre o perfil chegam em **Notificações** e só entram no perfil se você confirmar.

## O serviço

O serviço processa a fila de PDFs com o app fechado. Os programas dele são copiados para `<pasta de dados>/bin` e iniciados com a sua sessão: uma unidade `systemd --user` (`apply-nook-mcp.service`) ou autostart no Linux, uma tarefa de logon (`ApplyNookMcp`) no Windows. O app mantém essas cópias atualizadas quando abre. Desativar o serviço cancela as gerações pendentes.

Dá para conferir o servidor sem um cliente: `python3 app/scripts/smoke-mcp.py <caminho do apply-nook-mcp>`.
