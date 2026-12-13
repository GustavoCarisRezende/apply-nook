# Configurações

Tela aberta pelo item **Configurações** no pé do menu lateral. Reúne as preferências do app e as cópias de segurança.

## Abas

| Aba | Conteúdo |
| --- | --- |
| **Geral** (aberta por padrão) | Idioma da interface, tema, atualizações e, no AppImage, atalho e ícone |
| **Backup e restauração** | Cópia e restauração dos dados. Veja [Backup e restauração](16-backup-e-restauracao.md). |

- As abas seguem o mesmo padrão de teclado do Perfil: setas para a esquerda e para a direita trocam de aba, e Home e End vão para a primeira e a última.
- No canvas, a página Configurações mostra as duas abas em quadros separados, nos modos escuro e claro.

## Aba Geral

- **Idioma da interface:** Português (Brasil) ou English (US). Muda os textos do app e a apresentação dos relatórios. Não muda o idioma dos currículos nem os trechos citados das vagas.
- **Tema:** o mesmo seletor que ficava no pé do menu, com dois botões com ícone, **Escuro** (padrão) e **Claro**. A escolha vale na hora, fica salva neste computador e vale na próxima abertura. É o único lugar para trocar o tema: o seletor saiu do menu lateral.

- **Atualizações:** mostra a versão em uso e, quando há outra, "A versão X está disponível" com **Abrir a página de download**. A caixa **Verificar se há versão nova ao abrir o app** vem marcada. O texto explica que essa é a única conexão que o app faz sozinho, sem enviar dados, e que nada é baixado nem instalado. Com versão nova, o menu lateral mostra o mesmo aviso acima do estado do serviço MCP (em janela estreita, no fim da barra do topo).
- **Atalho e ícone** (só quando o app roda de um AppImage): **Manter o Apply Nook no menu de aplicativos, com o ícone** vem marcada. O app cria o atalho em `~/.local/share` a cada abertura, porque é dele que a barra de tarefas tira o ícone; desmarcar remove os arquivos.

- **Sobre o Apply Nook:** versão, licença Apache 2.0 e o crédito exigido pela licença do Slint, com o selo oficial #MadeWithSlint (abre slint.dev). Cita também as licenças das fontes.

## Pontos em aberto

- Se o tema terá a opção "Seguir o sistema".
- A versão `en-US` dos textos ainda não foi desenhada: no protótipo, escolher English (US) não muda a tela.
- Que outras preferências entram na aba Geral, como a pasta padrão para salvar PDFs.
