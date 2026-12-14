# apply-nook-core

Domain rules and SQLite persistence shared by the desktop (`apps/desktop`) and the MCP
adapter/service (`apps/mcp`). Every service is a method on [`Store`]; free functions are
noted. All types derive `serde` (enums use snake_case codes; `Lang` uses `"pt-BR"`/`"en-US"`).
The core returns structured data and **codes** (`Code`, enums); the UI formats dates and texts.

```rust
use apply_nook_core::*;                          // Store, Origin, Lang, ApplicationStatus, Code, CoreError…
let store = Store::open(db::default_db_path())?; // desktop: opens + migrates
let store = Store::open_no_migrate(path)?;       // MCP: refuses another schema (SchemaMismatch)
```

## Conventions

- Ids are opaque UUID strings. Instants are `DateTime<Utc>`, calendar dates `NaiveDate`
  ("today" = local date from the injected `Clock`).
- `Origin` = `Ui` | `Mcp { connection_id, client_name }` | `Service`. Pass the caller's
  origin to every write; MCP callers use `connection.origin()`.
- Optimistic concurrency: `expected_version: Option<i64>` (`None` skips the check) →
  `CoreError::Conflict { expected, current }`. Profile items use their `revision`.
- Errors (`CoreError`): `NotFound`, `Conflict`, `Validation { code, field }`,
  `NameTaken { existing_id, existing_name }`, `Forbidden { code, missing_scopes }`,
  `SchemaMismatch`, `Db`, `Io`, `Json`, `Engine`, `Corrupt`. `err.code()` gives the `Code`.
- Concurrency: one `Store` per process, shared with `Arc<Store>` (it is `Send + Sync`, one
  connection behind a mutex). WAL + 5 s busy timeout + `BEGIN IMMEDIATE` for writes across
  processes. Slow work (PDF helper) never runs under the lock. Long-lived MCP processes
  should check `store.is_stale()` and reopen: it turns true when the file is replaced or
  migrated by another version. A restore writes into the same file and needs no reopening.

## Modules

### `db`, `clock`
| Item | Purpose |
| --- | --- |
| `Store::open(path)` / `open_with_clock(path, Arc<dyn Clock>)` | Open + migrate (desktop). An older database is first copied next to itself (`<name>-before-update-v<version>.db`, last 3 kept; `factory_reset` erases them); if the copy fails, nothing is migrated. |
| `Store::open_no_migrate(path)` / `_with_clock` | Open without migrating; `SchemaMismatch` if different. |
| `Store::open_in_memory()` / `open_in_memory_with_clock(clock)` | Tests, screenshots. |
| `store.path()`, `clock()`, `clock_arc()`, `schema_version()`, `instance_id()`, `is_stale()` | Introspection. |
| `db::default_data_dir()` / `default_db_path()` | `$APPLY_NOOK_DATA_DIR` or `dirs::data_dir()/apply-nook/apply-nook.db`. |
| `SystemClock`, `FixedClock::{new(now, offset_h), at_local(date, h, m), set, advance}` | Clocks. |

### `applications`
| Method | Purpose |
| --- | --- |
| `find_duplicates(title, company, url) -> Vec<DuplicateMatch>` | URL or accent/case-insensitive title+company. |
| `create_application(NewApplication, &Origin) -> Application` | Quick add (title+company required); optional description (v1), already-sent (`AlreadySent`), initial status. |
| `create_application_checked(..) -> CreateOutcome` | `Created` or `PossibleDuplicates`. |
| `get_application(id)`, `update_application(id, expected_version, ApplicationPatch, &Origin)` | Read / edit (event `DetailsEdited`). |
| `change_status(id, expected_version, to, close_reason, note, &Origin)` | `Closed` requires a `CloseReason`; every change is in history. |
| `archive_application(id, &Origin)` / `unarchive_application` | Leaves/returns to lists; running jobs continue (result becomes historical). |
| `delete_application(id) -> DeleteOutcome { cancelled_jobs }` | Cascade delete; cancels open jobs first. |
| `save_notes(id, text) -> DateTime` | Autosave, no event, no version bump. |
| `add_feedback(id, NewFeedback, &Origin)`, `list_feedback(id)` | "Retornos" (activity). |
| `Application::is_active()` | Not closed and not archived. |

### `steps`
`list_steps`, `step_progress -> StepProgress{done,total}`, `add_step(app, NewStep, &Origin)`,
`complete_step(step, &Origin)` (only the current one; completes linked actions; activity),
`uncomplete_step` (only the last done), `set_step_comment(step, Option<String>)`,
`save_steps(app, Vec<StepEdit>, &Origin)` (whole "Gerenciar etapas" panel; list order = new order;
missing ids = removed; rules: done steps keep position and can't be removed, done steps are a prefix).
Untitled steps are stored with `""`: show `UNTITLED_STEP_TITLE` / `Step::display_title()` (localize in UI).
Free fns: `progress_of(&[Step])`, `current_step(&[Step])`.

### `actions`
`list_actions`, `add_action(app, ActionInput, &Origin)`, `update_action(id, ActionInput)` ("Reagendar"),
`complete_action(id, &Origin)` (linked current step → completes the step), `reopen_action`, `delete_action`,
`next_action(app) -> Option<NextAction>`, `complete_next_action(app, &Origin) -> CompletedNext`
(`Step{step}` → open the comment dialog).
Next action = earliest pending among actions and the current step with a planned date (undated last).
`Focus::{Any, Overdue, Today, Next7, ToDocument}` + `Focus::matches(next, to_document, today)` — Next7 is
tomorrow..today+7 (today excluded). `due_kind(date, today) -> DueKind{Overdue,Today,Upcoming,NoDate}`.

### `events`
`list_events(app) -> Vec<Event>` newest first. `Event { seq, occurred_at, recorded_at, origin, data: EventData }`.
`EventData` (tag `kind`): `created`, `details_edited`, `status_changed{from,to,reason: StatusReason,close_reason,note,revision_number}`,
`step_completed`, `step_uncompleted`, `steps_edited{added,removed,edited,reordered}`, `feedback`, `action_completed`,
`description_edited`, `submission_registered|presumed|documented|discarded|superseded`, `resume_draft_saved`,
`resume_approved`, `approval_invalidated{reason: InvalidationReason}`, `resume_generated{verdict,historical,background}`,
`generation_failed`, `generation_cancelled`, `pdf_downloaded`, `archived`, `unarchived`.

### `descriptions`
`set_description(app, text, &Origin)` (new version, previous kept, withdraws approvals of the app),
`confirm_description_language(description_id, Lang, &Origin)` (new version if already used by an approval/generation),
`current_description(app)`, `get_description(id)`, `list_descriptions(app)`. `Description { number, lang: Option<Lang>, lang_confirmed }`.
Free fn `detect_lang(text)`.

### `profile`
`get_profile() -> Profile` (helpers: `experience/project/skill(id)`, `skill_named(text)`, `revision_of(&SourceRef)`, `vocab()`),
`update_identity(IdentityInput, expected_revision)`, `add_/update_{experience, education, project, skill, link, language, certification, volunteer}`
(`update_*` take `expected_revision`), `delete_profile_item(&SourceRef)`, `find_skill_by_name(name)`,
`link_skill_evidence(skill_id, &SourceRef)`, `profile_revisions() -> HashMap<SourceRef,i64>`.
Skills: preferred name + aliases unique case-insensitively across all skills (`CoreError::NameTaken`).
Evidence is one relation seen from both sides (`Experience.skill_ids` / `Skill.experience_ids`).
A revision bumps only when content changes; changing/deleting an item used by a valid approval withdraws it.
Free fn `experience_duration(&Experience, today) -> ExperienceDuration{years, months}`.
`SourceRef { kind: ProfileItemKind, id }`; identity id is `IDENTITY_ID`.

### `resumes`
| Method | Purpose |
| --- | --- |
| `prepare_new_version(app) -> NewVersionProposal` | Montagem start: number, previous selection (or empty default order), lang, description. No write. |
| `create_resume_version(app, DraftInput, &Origin) -> Revision` | Save draft of a new version (≥1 experience or project). MCP origin → `DraftCreated` notification. |
| `save_draft(rev, expected_version, DraftInput, &Origin) -> SaveDraftOutcome{approval_withdrawn, changed}` | Edit; identical content changes nothing. |
| `approve_revision(rev, expected_version, &Origin) -> ApproveOutcome{reference}` | Freezes a `ResumeSnapshot`, lang, layout, current description. Only the latest version. |
| `get_revision`, `list_revisions(app)` (newest first), `current_revision(app)`, `get_approval(id)` | Reads. `Revision::{state(), is_current()}`, `is_latest`, `approval`, `last_approval`. |
| `revision_reference(rev)`; free `format_revision_reference`, `parse_revision_reference` | Copyable `"<revision id>:<version>"`. |
| `revision_diff(rev) -> RevisionDiff` | Added/removed/adjusted items, skills added/removed vs previous version. |
| `stale_sources(rev)` | Draft items whose profile source changed. |
| `discard_draft(rev)` | Only a never-approved, never-generated latest draft. |
| `revision_doc(rev) -> ResumeDoc` | PDF document from the approved copy. |
| `preview_doc(&DraftContent, Lang) -> ResumeDoc` | "Prévia" from the live profile. |
| `requirements_view(app, &content, lang) -> RequirementsView` | Requirements tab (`ats::selection_status`, evidence locations, "Incluir na seleção" targets, job skill chips). |
| `pilot_suggestions(app, &content, lang, ignored) -> SuggestionsView` | Items linked to ≥2 job skills (`PILOT_MIN_SHARED`). |
| `revision_gaps(rev) -> Vec<Gap>` | Review "Lacunas". |

`DraftContent { contact: ContactSelection{email,phone,location,link_ids}, sections: Vec<DraftSection{kind: ResumeSection, items: Vec<DraftItem{source, source_revision, adjusted_text}>}> }`.
`DraftItem::new(kind, id)`; `adjusted_text` = bullets (one per line) for experiences, description for projects.
Free fns: `build_doc(&ResumeSnapshot, Lang)`, `format_month`, `format_experience_period`.

### `pdf_engine`
`trait PdfEngine { fn generate(&self, &ResumeDoc) -> Result<GenerateOutcome> }`.
`HelperEngine::locate()` (`$APPLY_NOOK_PDF_BIN`, next to the current exe, sibling Cargo profile dirs, `$CARGO_TARGET_DIR`),
`HelperEngine::new(path)`, `.with_extraction_timeout_ms`, `.with_process_timeout`, `.versions()`.
`FakeEngine::new(FakeBehavior::{Legible, Inconclusive, FailedLegibility, RenderFailure, Unavailable})`, `set_behavior`, `set_variant` (changes bytes), `calls()`.

### `generation`
| Method | Purpose |
| --- | --- |
| `generate_for_download(rev, &dyn PdfEngine) -> ManualGeneration` | Desktop path (call from a worker thread): rebuild from the approved copy, record a generation, return `Ready{generation, bytes, decision, presumed}` or `RenderFailed{stage, message}`. Works from history (last generated approval). |
| `request_generation(rev, expected_version) -> GenerationJob` | Enqueue (UI). Needs a current approved revision. |
| `mcp_request_generation(&Connection, rev_or_reference, expected_version, key) -> JobReply` | Key checked first (replay → same job; other content → `IdempotencyKeyReused`); new key needs `GeneratePdf`+`EditApplications`. |
| `mcp_get_job(&Connection, job)` | Own jobs need `GeneratePdf`; others also `ReadApplications`. |
| `get_job`, `list_jobs(limit)` (open first), `open_jobs_for(app)` | Queue views. |
| `cancel_job(job) -> CancelOutcome` | `Cancelled` or `AlreadyFinished` (result kept). |
| `acquire_job(lease) -> Option<LeasedJob{job, attempt_token, doc}>` | Exclusive; resumes expired leases; checks scopes at start. |
| `extend_lease(job, token, JobStage, lease) -> bool` | Heartbeat; false if the attempt lost. |
| `publish_job(job, token, Result<GenerateOutcome>) -> PublishOutcome` | One transaction: state/token/scopes/deletion re-check, record, presumption, notification. `Published{generation, presumed}`, `RenderFailed{job}`, `Discarded{job}`. |
| `process_next_job(&dyn PdfEngine) -> Option<ProcessOutcome>` | acquire + render + publish (service loop). |
| `get_generation`, `list_generations(app)` | `Generation { number, revision_number, sha256, versions, legibility, verdict, coverage: Coverage, historical, background, … }`. |

Presumption rule (applied when recording any generation): first eligible (download not blocked) generation of
the current revision (latest + same valid approval) of an open, non-archived application → presumed submission,
supersedes the previous one, `Saved`/`Preparing` → `Sent`; at most one presumption per revision ever.
`Coverage::Available{lang, findings}` or `Unavailable(CoverageUnavailable::{NoDescription, LanguageUndetermined, LanguageMismatch, ExtractionUnavailable})`.
`JobState::{Pending, Running, Done, Failed, Cancelled}`, `CancelReason::{ByPerson, PermissionRevoked, ServiceDisabled, ApplicationDeleted}`.

### `downloads`
`download_decision(generation) -> DownloadDecision::{Allowed, AllowedWithWarning, Blocked(BlockReason)}` (failures of the
revision and of every earlier revision require a conclusive legible verification),
`begin_download(generation, dest_path) -> DownloadRecord` (intent before writing),
`finalize_download(intent_id, &bytes) -> DownloadOutcome::{Saved{record}, Blocked{decision}, SavedReferencePending{intent_id, path}}`
(temp file next to dest → re-check under the write lock → atomic rename → final record),
`recover_download_reference(intent_id, file_path)` (hash check), `cancel_download(intent_id)`,
`list_downloads(app)`, `pending_download_references()`. Downloads never affect submissions.

### `submissions`
`list_submissions(app)`, `get_submission`, `register_submission(app, SubmissionDetails, &Origin)` (documented; no document →
`document_pending`; `Saved`/`Preparing` → `Sent`), `document_submission(id, SubmissionDetails, &Origin)` (presumed → documented,
keeps its generation), `complete_submission_reference(id, DocumentRef, &Origin)`,
`discard_presumed_submission(id, &Origin)` ("Não enviei": restores the previous status when the presumption chain was the only
cause, status is still `Sent`, no later transition and no documented submission).
`SubmissionState::{Presumed, Documented, Superseded, Discarded}`, `DocumentRef::{Generation, Revision, ExternalFile}`,
`Submission::needs_documenting()` (= "Envios a documentar").

### `notifications`
`list_notifications(NotificationState, Option<NotificationGroup>)`, `get_notification`, `notification_counts()`,
`pending_notification_count()` (menu badge), `suggest_skill(&Origin, name, aliases, evidence)`, `suggest_evidence(&Origin, skill, source)`,
`resolve_intake_notification(id, IntakeDecision, presented_ids) -> IntakeResolveOutcome::{Done, DataChanged{duplicates}}`,
`confirm_suggestion(id)`, `refuse_suggestion(id)`, `mark_notification_seen(id)`, `discard_draft_from_notification(id)`,
`retry_generation_from_notification(id)`. Kinds: `IntakeRequest`, `ProfileSkillSuggestion`, `ProfileEvidenceSuggestion`,
`DraftCreated`, `PdfReady`, `PdfFailed`, `PdfCancelled` (born resolved). Groups: `Intake`, `Profile`, `Resume`, `Pdf`.
Resolved ones carry `result: ResolutionResult` and `link: LinkTarget`.

### `mcp`
`create_connection(ClientKind, name) -> NewConnection{connection, token}` (all five scopes, see `Scope::ALL`; token shown once),
`list_connections`, `get_connection`, `authenticate(token) -> Connection` (every request; updates `last_seen_at`),
`set_scopes(conn, &[Scope]) -> ScopeChangeOutcome{cancelled_jobs, cancelled_intakes}`, `revoke_connection`, `revoke_all_connections`.
`Connection::{has, require(&[Scope]), origin()}`. Scopes: `ReadApplications`, `EditApplications`, `ReadProfile`, `PrepareResumes`, `GeneratePdf`.
Intake: `mcp_create_application(&Connection, key, NewApplication) -> IntakeReply` (direct creation only with read+edit and no
duplicate; otherwise pending + notification; ids only with read), `mcp_get_intake`, `mcp_propose_intake_resolution`, `get_intake`, `resolve_intake`.
Idempotency for facade-implemented operations: `request_hash(&T)`, `idempotency_lookup(..) -> IdempotencyLookup::{New, Replay{result_ref}}`, `idempotency_record(..)`.
Service: `service_status() -> ServiceStatus` (`effective_state(now)` turns a stale heartbeat into `Unavailable`),
`set_service_state(ServiceState, version)`, `service_heartbeat(version)`, `disable_service() -> cancelled jobs`.

### `dashboard`
`home_summary() -> HomeSummary{focus: FocusCounts, status_counts, total_active, activity: [WeekActivity; 8], weeks_with_activity}`
(weeks start on Monday; series from events: created / generations / steps completed + feedback; all origins count).
`list_applications(&ListQuery{status: StatusTab, focus: Focus, search}) -> ApplicationList{rows, status_counts, focus_counts, active_count}`
(status counts apply the search; focus counts are active-only with search; rows sorted by next action).
`list_archived(search) -> Vec<ArchivedRow>` (archived_at desc). `application_detail(app) -> ApplicationDetail` (everything the detail screen shows).
`ApplicationRow.resume: ResumeSummary{version_number, state: ResumeSummaryState, submission: Option<SubmissionBrief>, generating}`.

### `settings`
`settings() -> Settings{ui_language (pt-BR), theme (Dark), first_run_completed, last_backup}`, `set_ui_language`, `set_theme`,
`set_first_run_completed`, `get_setting(key)`, `set_setting(key, value)` (free-form UI prefs such as the accent color).

### `backup`
`export_backup(path) -> BackupSummary`, `inspect_backup(path) -> BackupInspection{created_at, will_upgrade, counts, current_applications, jobs_to_cancel}`,
`restore_backup(path, &RestoreOptions{pre_restore_backup_dir}) -> RestoreOutcome`, `restore_backup_with(.., &dyn DbReplacer)`.
Free: `default_backup_file_name(now)`, `read_backup_file(path)`. Excludes queue, connections/scopes, idempotency keys, intake
requests, notifications, service status and preferences. After restore: empty queue, no connections, approvals kept as history.
Errors: `BackupInvalid`, `BackupChecksumMismatch`, `BackupTooNew`, `BackupBrokenReferences`, `RestoreSwapFailed`.

### `demo`
`demo::seed_demo(&Store, &dyn Clock) -> DemoSummary{seeded, applications, rota_application_id, pending_notifications}` — pt-BR demo
data (no-op when applications exist).
