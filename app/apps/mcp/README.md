# apply-nook-mcp

| Comando | Uso |
| --- | --- |
| `stdio --token <T>` | Servidor MCP iniciado pelo cliente de IA |
| `service` | Processa a fila de PDFs em segundo plano (uma instância por pasta de dados) |
| `install [--dry-run]` / `uninstall` | Instala ou remove o serviço para o usuário atual |
| `status` | Estado em JSON |

A instalação copia os executáveis para `<pasta de dados>/bin` e registra uma unidade `systemd --user` (ou o autostart da sessão, sem systemd) no Linux e uma tarefa de logon no Windows. O app faz isso pela tela **Agente e MCP**, que também mostra o comando de conexão de cada cliente com a credencial.

As regras de permissão e a filtragem de dados ficam em `crates/core/src/agent`. Contato, notas privadas, o PDF e a pasta de download nunca são devolvidos ao agente.
