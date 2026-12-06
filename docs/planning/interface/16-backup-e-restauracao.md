# Backup e restauração

Aba **Backup e restauração** da tela [Configurações](15-configuracoes.md), descrita em [Jornadas e telas](../06-jornadas-e-telas.md#telas-do-mvp) e em [Arquitetura e validação técnica](../07-proposta-tecnica.md#backup-e-restauração). Era uma tela própria no menu lateral e virou uma aba das Configurações em 4 de dezembro de 2026. O conteúdo da aba não mudou. A caixa "Simular falha na troca da base (só no protótipo)" fica dentro da aba.

## Fazer uma cópia

- Mostra a data da última cópia e duas listas: **Entra na cópia** (perfil, candidaturas com etapas, notas e histórico, versões e relatórios, registros de envio e download) e **Fica de fora** (PDFs baixados, fila de gerações, conexões e permissões do MCP).
- **Salvar em** escolhe a pasta, e a tela mostra o nome do arquivo. Recomenda guardar a cópia fora do computador.
- **Fazer cópia agora** mostra que a cópia está em andamento e que o app continua funcionando. Ao terminar, mostra o caminho, o tamanho e o que foi copiado.
- **A confirmar:** a extensão `.backup` do arquivo é provisória. O formato de exportação ainda está em aberto na especificação.

## Restaurar uma cópia

1. **Escolher arquivo de cópia**. O app confere o arquivo e mostra data, conteúdo e formato, com as verificações: arquivo íntegro, versão compatível e vínculos conferidos. Um formato antigo aparece como "será atualizado".
2. A tela lista **O que acontece ao restaurar**: os dados posteriores à cópia são substituídos (com a comparação de quantidade de candidaturas), o app e o serviço MCP pausam as alterações por alguns segundos, a fila recomeça vazia (com quantos pedidos serão cancelados), os agentes precisam ser conectados de novo, as aprovações antigas viram histórico e os PDFs baixados não mudam.
3. A caixa **Fazer uma cópia dos dados atuais antes de restaurar** vem marcada.
4. **Restaurar esta cópia** pede confirmação. Sem a cópia prévia, a confirmação avisa que o que mudou depois da data da cópia será perdido.
5. O progresso mostra as etapas: copiar os dados atuais (se marcado), validar, preparar a base numa área separada, pausar as alterações e fechar as conexões MCP, trocar a base e retomar com a fila vazia.

## Resultado

- **Sucesso:** a tela confirma a restauração, informa onde ficou a cópia dos dados anteriores e mostra o próximo passo, **Conectar os agentes**, que leva à tela Agente e MCP.
- **Falha:** a tela avisa que nada mudou e que o app voltou a usar os dados de antes, mostra o motivo e a etapa que falhou e oferece **Tentar de novo** e **Escolher outro arquivo**. O protótipo tem a caixa **Simular falha na troca da base**, marcada como "só no protótipo".

## Restaurar padrão de fábrica

Painel abaixo de **Restaurar uma cópia**. **Apagar tudo e recomeçar** remove o perfil, as candidaturas, os currículos, o histórico, as preferências, as conexões dos agentes e o serviço MCP. Pede confirmação e, por padrão, faz uma cópia antes. Se a cópia ou a remoção do serviço falhar, nada é apagado. Depois, o app reinicia no [primeiro uso](03-primeiro-uso.md). PDFs e cópias salvos continuam nas pastas.

## Pontos em aberto

- Se o app oferece cópias automáticas periódicas.
- Se a restauração pode trazer só parte dos dados, por exemplo apenas o perfil.
