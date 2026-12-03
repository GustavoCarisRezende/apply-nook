# Visão e escopo

## Produto

**Nome** · Apply Nook  
**Ícone** · `a.`  
**Distribuição** · Aplicativo open-source que a pessoa baixa e usa localmente, sem depender de uma conta em um serviço do Apply Nook.  
**Idiomas da plataforma** · Português do Brasil (`pt-BR`) e inglês dos EUA (`en-US`).  
**Primeira versão** · Windows e Linux, com Claude Desktop, Claude Code e Codex como clientes MCP prioritários.

O público inicial são pessoas em busca de emprego que mantêm várias candidaturas abertas e adaptam o currículo a cada vaga. O problema começa antes do envio, quando a descrição e as exigências precisam ser relacionadas à trajetória profissional, e continua depois, quando a pessoa precisa recuperar o anúncio e o arquivo enviado para se preparar para uma entrevista.

## Resultados esperados

- Recuperar em uma única candidatura o anúncio salvo, o registro da versão enviada, os retornos e a próxima ação.
- Atualizar o histórico profissional uma vez e reaproveitar fatos e competências em currículos específicos.
- Revisar a legibilidade e a cobertura do currículo com apontamentos vinculados ao anúncio e ao arquivo gerado.
- Usar um agente escolhido pela pessoa para executar ações autorizadas sobre seus dados locais.

## Escopo da primeira versão

| Área | Entrega |
| --- | --- |
| Candidaturas | Criar, consultar, editar, arquivar e excluir registros. Guardar o texto colado do anúncio, o link, o histórico, próximas etapas, anotações e referências aos documentos enviados. Listar e filtrar por empresa, cargo e situação. |
| Perfil | Gerenciar dados de contato, links, experiências, formação, projetos e competências. Relacionar competências às experiências e aos projetos que as demonstram. |
| Currículos | Montar um currículo por vaga a partir do perfil pela interface ou pedir um rascunho ao agente. Revisar, gerar PDF e baixar no local escolhido. A primeira geração apta da revisão atual abre um envio presumido para uma candidatura ativa. Começar com um modelo de coluna única. |
| Análise ATS | Extrair texto e verificar a legibilidade do PDF. Comparar vaga e currículo no mesmo idioma e disponibilizar apontamentos na interface e via MCP. Uma análise inconclusiva permite baixar com aviso. Perda relevante de texto comprovada exige correção antes do download. |
| MCP | Fluxo principal para leitura limitada do perfil, criação e atualização de candidaturas, montagem e ajuste do rascunho e consulta do relatório ATS. Um serviço local opcional, instalado com um clique, processa pedidos de geração mesmo com o desktop fechado. |
| Dados locais | Manter perfil, candidaturas, versões de currículo e relatórios na instalação local. Prever cópia de segurança e restauração desses registros. Os PDFs ficam nos locais escolhidos pela pessoa no download. |

A jornada principal começa quando a pessoa cola a descrição e o link da vaga no agente ou cadastra esses dados na interface. O agente identifica requisitos, consulta o perfil e propõe um rascunho. A pessoa revisa na interface e pode pedir ajustes. Após a aprovação, o serviço local pode gerar e analisar o PDF em segundo plano. A primeira geração apta da revisão atual cria um envio presumido para uma candidatura ativa e avança de **Salva** ou **Em preparação** para **Enviada**. Um PDF bloqueado pela legibilidade preserva a situação. A pessoa abre o aplicativo para escolher onde salvar e documentar se e como o envio ocorreu.

A pessoa também pode cadastrar a vaga, criar um currículo do zero selecionando itens do perfil, revisar e baixar o PDF pela interface, com o MCP desconectado. O cadastro permite informar um envio anterior pela interface ou pelo agente.

A preferência de idioma controla os textos da interface, as mensagens e a apresentação dos relatórios. A descrição da vaga e os trechos de evidência ficam no idioma em que foram salvos. O comparador exige que vaga e currículo estejam no mesmo idioma, que pode ser diferente do idioma da interface.

Após o editor manual, um piloto avalia sugestões locais de conteúdo para vagas de tecnologia com competências explícitas. O editor manual é a entrega da primeira versão e o resultado do piloto orienta a ampliação das sugestões.

## Fora do escopo da primeira versão

- Enviar candidaturas, responder recrutadores ou anexar arquivos a portais em nome da pessoa.
- Buscar vagas, importar automaticamente de portais ou sincronizar caixa de entrada e calendário.
- Hospedagem pelo projeto, sincronização entre dispositivos e colaboração entre contas.
- Modelos gráficos de currículo, formatos de exportação adicionais e previsão de aprovação em recrutamento.
- Recomendações abrangentes para várias profissões e inferência de competências implícitas.

## Perguntas para avaliar o produto

- A pessoa consegue identificar a próxima ação olhando sua lista de candidaturas?
- Antes da entrevista, ela consegue recuperar o texto da vaga e identificar a versão que registrou como enviada?
- Ao receber um apontamento, ela entende o requisito da vaga, a evidência encontrada e como agir?
- Ao habilitar o MCP, ela entende quais dados serão acessíveis ao agente e consegue revogar o acesso?
- Com o MCP desconectado, ela consegue criar um rascunho do zero e baixar o PDF pela interface?
