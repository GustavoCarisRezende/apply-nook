# Arquitetura do código

Implementação da especificação em [`docs/planning`](../docs/planning/README.md). Este documento é o contrato entre os módulos: tipos, fronteiras e convenções. A especificação é o registro do design da primeira versão; quando ela ou este arquivo discordarem do código, vale o código, e o texto deve ser corrigido.

## Workspace

```
app/
├── Cargo.toml            workspace e versões únicas de dependências
├── crates/
│   ├── core/             apply-nook-core: domínio, SQLite, regras, serviços
│   ├── pdf-model/        apply-nook-pdf-model: documento do currículo, protocolo do auxiliar de PDF, legibilidade
│   └── ats/              apply-nook-ats: idioma, requisitos da vaga, comparador, sugestões do piloto
└── apps/
    ├── desktop/          apply-nook-desktop (binário `apply-nook`): interface Slint
    ├── mcp/              apply-nook-mcp (binário `apply-nook-mcp`): adaptador stdio e serviço da fila
    └── pdf/              apply-nook-pdf (binário `apply-nook-pdf`): Typst + extração de texto
```

Dependências entre crates (sem ciclos):

```
core     → pdf-model, ats
desktop  → core
mcp      → core
apps/pdf → pdf-model
ats, pdf-model → (nenhuma dependência interna)
```

- `core` **não** depende de Typst. O PDF é gerado pelo executável auxiliar `apply-nook-pdf`, chamado como processo filho pelo desktop e pelo serviço (`core::pdf_engine::HelperEngine`). Isso mantém o desktop e o MCP leves e permite atualizar o motor separadamente.
- `ats` e `pdf-model` são puros (sem banco, sem E/S), testáveis isoladamente.

## Convenções

- Rust 2021, `cargo fmt`, sem `unsafe` (única exceção: a chamada `FreeConsole` do serviço no Windows, em `apps/mcp/src/main.rs`). Erros de biblioteca com `thiserror`; `anyhow` só nos binários.
- Comentários e identificadores em inglês. Textos de interface em `pt-BR` como texto-fonte do `@tr()` e catálogo `en-US` em `.po`.
- Identificadores de registros: `String` com UUID v4 (`uuid`). São opacos para o MCP.
- Datas e horas: `chrono`. No banco, instantes em RFC 3339 UTC (`TEXT`) e datas em `YYYY-MM-DD`. A noção de "hoje" passa por um `Clock` injetável para os testes.
- Banco: SQLite embutido (`rusqlite` com `bundled`), WAL, `busy_timeout` de 5 s, `foreign_keys = ON`, migrações versionadas em `core/src/db/migrations/NNNN_nome.sql` aplicadas pelo desktop na abertura (`PRAGMA user_version`). O MCP abre sem migrar e recusa um esquema diferente do que conhece (`CoreError::SchemaMismatch`).
- Pasta de dados: `dirs::data_dir()/apply-nook/` (`apply-nook.db`). A variável `APPLY_NOOK_DATA_DIR` substitui a pasta (testes, uso portátil).
- Escritas em transações curtas. Toda entidade editável concorrentemente tem `version INTEGER` para controle otimista (conflito ⇒ `CoreError::Conflict`).
- Textos vindos da vaga são dados: o app desenha só o markdown reduzido de `core::markdown` (negrito, itálico, listas), não abre links e não interpreta HTML nem instruções.

## `apply-nook-pdf-model`

Tipos serializáveis (serde) compartilhados entre `core` e `apps/pdf`.

```rust
pub enum DocLang { PtBr, EnUs }                       // serde: "pt-BR" | "en-US"

pub struct ResumeDoc {
    pub lang: DocLang,
    pub name: String,
    pub headline: Option<String>,
    pub contact: Vec<String>,                          // e-mail, telefone, local e links, na ordem
    pub sections: Vec<DocSection>,
}
pub struct DocSection { pub kind: SectionKind, pub title: String, pub entries: Vec<DocEntry> }
pub enum SectionKind { Experience, Projects, Skills, Education, Languages, Certifications, Volunteer, Links }
pub struct DocEntry {
    pub title: String,
    pub subtitle: Option<String>,                      // empresa · local / instituição
    pub period: Option<String>,                        // já formatado no idioma do currículo
    pub text: Option<String>,                          // parágrafo (projetos)
    pub bullets: Vec<String>,                          // atividades e realizações
    pub unmarked: Vec<usize>,                          // linhas sem "- ": saem como texto, sem marcador
    pub tags: Vec<String>,                             // competências (seção Skills usa uma entrada só de tags)
}

// Protocolo do auxiliar: `apply-nook-pdf generate` lê GenerateRequest (JSON) do stdin
// e escreve GenerateResponse (JSON) no stdout. `apply-nook-pdf --version` imprime EngineVersions.
pub struct GenerateRequest { pub doc: ResumeDoc, pub extraction_timeout_ms: u64 }
pub struct GenerateResponse { pub outcome: GenerateOutcome }
pub enum GenerateOutcome {
    Generated {
        pdf_base64: String,
        sha256: String,                                // hex minúsculo dos bytes
        pages: u32,
        versions: EngineVersions,
        extraction: Extraction,
        legibility: LegibilityReport,
    },
    Failed { stage: FailureStage, message: String },   // FailureStage: Template | Fonts | Render
}
pub struct EngineVersions { pub engine: String, pub template: String, pub fonts: String, pub extractor: String, pub rules: String }
pub enum Extraction { Ok { text: String }, Error { message: String }, TimedOut }

pub struct LegibilityReport { pub verdict: LegibilityVerdict, pub checks: Vec<LegibilityCheck>, pub lost_fragments: Vec<String> }
pub enum LegibilityVerdict { Legible, Inconclusive, Failed }
pub struct LegibilityCheck { pub code: CheckCode, pub status: CheckStatus, pub detail: Option<String> }
pub enum CheckCode { TextExtracted, ContactPresent, SectionsPresent, ReadingOrder, Accents, TechnicalTerms, Bullets, Dates }
pub enum CheckStatus { Pass, Warn, Fail }

/// Regra pura e determinística (03-curriculos-e-ats.md, "Requisitos do PDF"):
/// extração completa e vazia com conteúdo previsto ⇒ Failed; erro/tempo excedido sem outra
/// evidência de perda ⇒ Inconclusive; fragmento relevante ausente ou ordem que muda o sentido ⇒ Failed.
pub fn analyze_legibility(doc: &ResumeDoc, extraction: &Extraction) -> LegibilityReport;
pub fn expected_fragments(doc: &ResumeDoc) -> Vec<String>;
pub fn section_title(kind: SectionKind, lang: DocLang) -> &'static str;
```

## `apply-nook-ats`

Comparador local, sem pontuação geral (03-curriculos-e-ats.md).

```rust
pub enum Lang { PtBr, EnUs }
pub enum LangDetection { Detected(Lang), Undetermined }
pub fn detect_language(text: &str) -> LangDetection;

pub struct SkillVocab { pub name: String, pub aliases: Vec<String> }   // perfil + vocabulário embutido
pub fn builtin_vocab() -> Vec<SkillVocab>;
pub fn merge_vocab(profile: &[SkillVocab]) -> Vec<SkillVocab>;          // perfil tem prioridade
pub fn builtin_dependencies() -> Vec<(&'static str, &'static str)>;     // ("Spring Boot", "Java"), ...

pub enum ReqKind { Required, Preferred, SuggestedDependency }
pub enum Condition { Skill(String), All(Vec<Condition>), Any(Vec<Condition>), Unsupported(String) }
pub struct Requirement { pub id: u32, pub kind: ReqKind, pub excerpt: String, pub condition: Condition, pub min_years: Option<f32> }
pub fn extract_requirements(job_text: &str, lang: Lang, vocab: &[SkillVocab]) -> Vec<Requirement>;

pub struct Mention { pub skill: String, pub start: usize, pub end: usize, pub negated: bool }
pub fn find_mentions(text: &str, lang: Lang, vocab: &[SkillVocab]) -> Vec<Mention>;

pub enum Classification { Covered, Partial, Missing, NeedsReview }
pub enum ReasonCode { ExtractionIncomplete, DurationUndetermined, OutsideRules, Negated, InsufficientDuration, ListedOnly }
pub enum ActionCode { None, AddFromProfile, ConfirmInProfile, ReviewManually, FixExtraction, ConfirmDependency, DescribeInItem }
pub struct Finding {
    pub requirement: Requirement,
    pub classification: Classification,
    pub evidence: Vec<String>,          // trechos do texto extraído do PDF
    pub missing: Vec<String>,           // competências/condições sem evidência
    pub reason: Option<ReasonCode>,
    pub action: ActionCode,
    pub action_args: Vec<String>,       // ex.: item do perfil sugerido
}
pub struct CompareInput<'a> {
    pub requirements: &'a [Requirement],
    pub pdf_text: &'a str,
    pub lang: Lang,
    pub vocab: &'a [SkillVocab],
    pub lost_fragments: &'a [String],   // vindos da legibilidade
    pub profile_skills: &'a [String],   // competências confirmadas no perfil (para sugerir a ação)
    pub described_skills: Option<&'a [String]>, // citadas em alguma experiência ou projeto; fora disso, Parcial
}
pub fn compare(input: &CompareInput) -> Vec<Finding>;

// Montagem de currículo: prévia pela seleção e piloto de sugestões
pub enum SelectionStatus { InSelection, Partial, OutOfSelection, NoEvidence, ReviewYourself }
pub fn selection_status(req: &Requirement, selected_skills: &[String], profile_skills: &[String]) -> SelectionStatus;
pub struct ItemSkills { pub item_id: String, pub skills: Vec<String> }
pub struct Suggestion { pub item_id: String, pub matched: Vec<String> }
pub fn suggest_items(job_skills: &[String], items: &[ItemSkills], min_shared: usize) -> Vec<Suggestion>;
```

Rótulos de classificação, motivos e ações são códigos. A tradução para `pt-BR`/`en-US` acontece na interface; os trechos citados ficam no idioma original.

## `apply-nook-core`

Ponto único de regras. Desktop e MCP chamam só esta API.

- `Store::open(path)` abre e migra; `Store::open_no_migrate(path)` (MCP) verifica a versão do esquema. `Store::open_in_memory()` para testes.
- Serviços organizados em módulos (`applications`, `steps`, `events`, `actions`, `descriptions`, `submissions`, `profile`, `resumes`, `generation`, `downloads`, `notifications`, `mcp`, `settings`, `backup`, `dashboard`), como métodos de `Store` ou funções que recebem `&Store`.
- `pdf_engine::PdfEngine` (trait) com `HelperEngine` (procura `apply-nook-pdf` ao lado do executável atual ou em `APPLY_NOOK_PDF_BIN`) e `FakeEngine` para testes.
- O núcleo devolve dados estruturados e códigos; quem formata datas relativas e textos é a interface.

Regras centrais que o núcleo garante (todas com testes):

1. Situações `Saved → Preparing → Sent → InProcess → Offer → Closed(motivo)`, histórico de movimentações com origem (`Ui` ou `Mcp(connection)`), correções registradas.
2. Etapas ordenadas por candidatura, concluídas em ordem (só a atual marca, só a última concluída desmarca); X/Y.
3. Próxima ação: ação pendente com data; filtros Vencidas / Hoje / Próximos 7 dias / Envios a documentar, iguais para Início e lista.
4. Descrição da vaga versionada; editar guarda a anterior e invalida aprovações que a usam.
5. Currículo por candidatura: rascunho editável → revisão aprovada (cópia fixa do conteúdo, fontes do perfil, idioma, layout, versão da descrição). Editar rascunho, descrição ou item do perfil usado retira a aprovação e a condição de atual.
6. Geração: fila (`Pending`, `Running`, `Done`, `Failed`, `Cancelled`) com aquisição exclusiva, expiração e retomada; publicação transacional que confere estado, permissões, atualidade e arquivamento, e aplica o envio presumido da primeira geração apta da revisão atual de candidatura ativa (Salva/Em preparação → Enviada). Descartar o presumido restaura a etapa quando ele foi a única causa.
7. Download: decisão de liberação (`Allowed`, `AllowedWithWarning`, `Blocked`) considerando reprovações da revisão e das que ela substitui; intenção de download registrada antes de gravar; gravação em temporário + renomeação; recuperação da referência pelo hash.
8. MCP: conexões com credencial revogável, escopos (`ReadApplications`, `EditApplications`, `ReadProfile`, `PrepareResumes`, `GeneratePdf`), chaves de idempotência por conexão, solicitações de cadastro pendentes, revogação que cancela pedidos na mesma transação, filtragem de campos protegidos.
9. Notificações para pedidos de agentes e resultados de gerações pedidas por agentes.
10. Backup lógico versionado (JSON) e restauração com validação, base preparada em área temporária, troca atômica e fila vazia.

## Aviso de atualização e atalho

- `apps/desktop/src/updates.rs` lê `stable.json` da branch `updates` e só aponta para releases do projeto. É a única conexão que o app faz sozinho.
- `apps/desktop/src/menu_entry.rs` escreve o atalho e os ícones quando o app roda de um AppImage (`APPIMAGE` só é aceito se o executável está em `APPDIR`).

## `apps/desktop`

- Slint 1.19 (`backend-winit`, renderizador Skia com o por software como alternativa; `SLINT_BACKEND=winit-software`). Features: `default = ["skia"]`, `software`. No desenvolvimento, `cargo run -p apply-nook-desktop --no-default-features --features software` evita baixar o Skia.
- Telas em `ui/`: `theme.slint` (global `Theme` com os tokens de `02-padroes-de-design.md`), `components/*.slint` (biblioteca própria), `shell.slint` (menu lateral e navegação), `screens/<tela>.slint`, `app.slint` (janela, roteamento).
- Cada tela tem um `global` de estado na própria pasta e um módulo Rust `src/screens/<tela>.rs` com `bind(app, ctx)` (registra callbacks) e `refresh(app, ctx)` (preenche modelos a partir do núcleo).
- `src/i18n.rs`: idioma atual, `select_bundled_translation`, formatação de datas e textos montados no Rust para `pt-BR` e `en-US`.
- Layout responsivo pelo padrão da prova de conceito: a janela calcula a largura disponível (`avail`) e repassa às telas; nenhum componente decide o layout pela própria largura.
- `--screenshot <tela> <arquivo.png> [--light] [--lang en-US] [--width N] [--height N]` renderiza uma tela com o renderizador por software para conferência visual e testes de captura.

## `apps/mcp`

- `apply-nook-mcp stdio --token <credencial>`: adaptador MCP (SDK `rmcp`, transporte stdio) iniciado pelo cliente. Confere conexão e escopos a cada chamada.
- `apply-nook-mcp service`: processa a fila de gerações chamando o mesmo `core::generation` e o auxiliar de PDF.
- `apply-nook-mcp install|uninstall|status`: registra o serviço (`systemd --user` no Linux, tarefa de logon no Windows).

## `apps/pdf`

- Typst embutido com um template de coluna única e as fontes Inter (OFL) embutidas. Os dados entram como JSON no template (sem montar código Typst a partir de texto da pessoa).
- Extração com `pdf-extract` numa thread com tempo limite; `analyze_legibility` de `pdf-model` produz o relatório.
