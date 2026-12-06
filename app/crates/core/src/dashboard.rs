//! Read models of the home screen, the applications list, the archive and the
//! application detail. Home cards and list filters share the same predicates.

use crate::actions::{self, due_kind, Action, DueKind, Focus, NextAction};
use crate::applications::{self, Application, Feedback};
use crate::db::{Ctx, Store};
use crate::descriptions::{self, Description};
use crate::downloads::DownloadRecord;
use crate::error::Result;
use crate::events::{self, Event, EventData};
use crate::generation::{self, Generation, GenerationJob};
use crate::model::{ApplicationStatus, CloseReason, WorkMode};
use crate::resumes::{self, Revision, RevisionState};
use crate::steps::{self, Step, StepProgress};
use crate::str_enum;
use crate::submissions::{self, Submission, SubmissionState};
use crate::util::{normalize, query_vec};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Number of weeks in the activity chart (current week included).
pub const ACTIVITY_WEEKS: usize = 8;

str_enum! {
    /// Status tab of the list ("Ativas" is the default and excludes `Closed`).
    pub enum StatusTab {
        Active => "active",
        Saved => "saved",
        Preparing => "preparing",
        Sent => "sent",
        InProcess => "in_process",
        Offer => "offer",
        Closed => "closed",
    }
}

impl StatusTab {
    fn matches(self, status: ApplicationStatus) -> bool {
        match self {
            StatusTab::Active => status.is_open(),
            StatusTab::Saved => status == ApplicationStatus::Saved,
            StatusTab::Preparing => status == ApplicationStatus::Preparing,
            StatusTab::Sent => status == ApplicationStatus::Sent,
            StatusTab::InProcess => status == ApplicationStatus::InProcess,
            StatusTab::Offer => status == ApplicationStatus::Offer,
            StatusTab::Closed => status == ApplicationStatus::Closed,
        }
    }
}

/// Counts of the four focus cards / list focus chips (active applications only).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusCounts {
    pub overdue: usize,
    pub today: usize,
    pub next7: usize,
    pub to_document: usize,
}

impl FocusCounts {
    /// Count for one focus (`Any` = active applications).
    pub fn get(&self, focus: Focus) -> usize {
        match focus {
            Focus::Any => 0,
            Focus::Overdue => self.overdue,
            Focus::Today => self.today,
            Focus::Next7 => self.next7,
            Focus::ToDocument => self.to_document,
        }
    }
}

/// One week of the activity chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekActivity {
    /// Monday of the week.
    pub week_start: NaiveDate,
    /// "Candidaturas cadastradas".
    pub applications_created: usize,
    /// "Currículos gerados" (PDF generations).
    pub pdfs_generated: usize,
    /// "Etapas e retornos registrados".
    pub steps_and_feedback: usize,
}

impl WeekActivity {
    /// True when any series has a record.
    pub fn has_activity(&self) -> bool {
        self.applications_created + self.pdfs_generated + self.steps_and_feedback > 0
    }
}

/// Home screen data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeSummary {
    pub today: NaiveDate,
    pub focus: FocusCounts,
    /// Active applications per status (Saved … Offer), in order.
    pub status_counts: Vec<(ApplicationStatus, usize)>,
    pub total_active: usize,
    /// Oldest week first.
    pub activity: Vec<WeekActivity>,
    /// "Você teve atividade em N delas".
    pub weeks_with_activity: usize,
}

str_enum! {
    /// What the "Currículo" column shows.
    pub enum ResumeSummaryState {
        None => "none",
        DraftPendingReview => "draft_pending_review",
        ApprovalWithdrawn => "approval_withdrawn",
        Approved => "approved",
        /// Presumed submission with details pending.
        Presumed => "presumed",
        /// Documented submission.
        Sent => "sent",
    }
}

/// Second line of the "Currículo" column: how it was sent or what is missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubmissionBrief {
    pub submission_id: String,
    pub state: SubmissionState,
    pub sent_on: Option<NaiveDate>,
    pub channel: Option<String>,
    /// Presumed: date/channel still to document.
    pub details_pending: bool,
    /// Documented without identifying the file.
    pub document_pending: bool,
    pub external_file_name: Option<String>,
}

/// Resume column of a row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeSummary {
    /// Version shown ("Versão 2 · enviada").
    pub version_number: Option<u32>,
    pub state: ResumeSummaryState,
    pub submission: Option<SubmissionBrief>,
    /// A generation is pending or running.
    pub generating: bool,
}

/// A row of the applications list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicationRow {
    pub id: String,
    pub title: String,
    pub company: String,
    pub location: Option<String>,
    pub work_mode: Option<WorkMode>,
    pub status: ApplicationStatus,
    pub close_reason: Option<CloseReason>,
    pub progress: StepProgress,
    pub next_action: Option<NextAction>,
    pub next_action_due: DueKind,
    pub to_document: bool,
    pub resume: ResumeSummary,
    pub updated_at: DateTime<Utc>,
}

/// List filters (combined with AND).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListQuery {
    pub status: StatusTab,
    pub focus: Focus,
    /// Case- and accent-insensitive search on title and company.
    pub search: String,
}

impl Default for ListQuery {
    fn default() -> Self {
        ListQuery {
            status: StatusTab::Active,
            focus: Focus::Any,
            search: String::new(),
        }
    }
}

impl ListQuery {
    /// True when any filter differs from the default ("Limpar filtros").
    pub fn is_filtered(&self) -> bool {
        *self != ListQuery::default()
    }
}

/// Result of the list query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicationList {
    pub rows: Vec<ApplicationRow>,
    /// Count per status tab (search applied).
    pub status_counts: BTreeMap<StatusTab, usize>,
    /// Count per focus over active applications (search applied).
    pub focus_counts: FocusCounts,
    /// Active applications (header count, no filter).
    pub active_count: usize,
}

/// A row of the archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchivedRow {
    pub id: String,
    pub title: String,
    pub company: String,
    pub location: Option<String>,
    pub work_mode: Option<WorkMode>,
    /// Status when archived (unchanged while archived).
    pub status: ApplicationStatus,
    pub close_reason: Option<CloseReason>,
    pub progress: StepProgress,
    pub resume: ResumeSummary,
    pub archived_at: DateTime<Utc>,
    /// A generation requested before archiving is still open (result goes to history).
    pub open_generation: bool,
}

/// Everything the detail screen shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApplicationDetail {
    pub application: Application,
    pub today: NaiveDate,
    pub steps: Vec<Step>,
    pub progress: StepProgress,
    pub actions: Vec<Action>,
    pub next_action: Option<NextAction>,
    /// Newest first.
    pub events: Vec<Event>,
    pub feedback: Vec<Feedback>,
    pub description: Option<Description>,
    pub description_versions: usize,
    /// Newest first.
    pub revisions: Vec<Revision>,
    pub generations: Vec<Generation>,
    pub submissions: Vec<Submission>,
    pub open_jobs: Vec<GenerationJob>,
    pub downloads: Vec<DownloadRecord>,
    pub resume: ResumeSummary,
}

/// Facts computed per application for rows and counts.
struct Facts {
    app: Application,
    progress: StepProgress,
    next: Option<NextAction>,
    to_document: bool,
    resume: ResumeSummary,
}

fn resume_summary(revisions: &[Revision], subs: &[Submission], generating: bool) -> ResumeSummary {
    // `subs` is newest first.
    let active_sub = subs
        .iter()
        .find(|s| matches!(s.state, SubmissionState::Presumed | SubmissionState::Documented));
    if let Some(s) = active_sub {
        return ResumeSummary {
            version_number: s.revision_number,
            state: if s.state == SubmissionState::Presumed {
                ResumeSummaryState::Presumed
            } else {
                ResumeSummaryState::Sent
            },
            submission: Some(SubmissionBrief {
                submission_id: s.id.clone(),
                state: s.state,
                sent_on: s.sent_on,
                channel: s.channel.clone(),
                details_pending: s.state == SubmissionState::Presumed,
                document_pending: s.document_pending,
                external_file_name: s.external_file_name.clone(),
            }),
            generating,
        };
    }
    let latest = revisions.iter().max_by_key(|r| r.number);
    ResumeSummary {
        version_number: latest.map(|r| r.number),
        state: match latest.map(Revision::state) {
            None => ResumeSummaryState::None,
            Some(RevisionState::Draft) => ResumeSummaryState::DraftPendingReview,
            Some(RevisionState::ApprovalWithdrawn) => ResumeSummaryState::ApprovalWithdrawn,
            Some(RevisionState::Approved) => ResumeSummaryState::Approved,
        },
        submission: None,
        generating,
    }
}

fn open_job_apps(ctx: &Ctx<'_>) -> Result<Vec<String>> {
    query_vec(
        ctx,
        "SELECT DISTINCT application_id FROM generation_jobs
         WHERE state IN ('pending', 'running') AND application_id IS NOT NULL",
        [],
        |r| Ok(r.get::<_, String>(0)?),
    )
}

fn facts_for(ctx: &Ctx<'_>, app: Application, generating: bool) -> Result<Facts> {
    let all_steps = steps::list(ctx, &app.id)?;
    let acts = actions::list(ctx, &app.id)?;
    let subs = submissions::list(ctx, &app.id)?;
    let revisions = resumes::list(ctx, &app.id)?;
    Ok(Facts {
        progress: steps::progress_of(&all_steps),
        next: actions::next_action(&acts, &all_steps),
        to_document: subs.iter().any(Submission::needs_documenting),
        resume: resume_summary(&revisions, &subs, generating),
        app,
    })
}

fn all_facts(ctx: &Ctx<'_>, archived: bool) -> Result<Vec<Facts>> {
    let open = open_job_apps(ctx)?;
    applications::all(ctx)?
        .into_iter()
        .filter(|a| a.archived_at.is_some() == archived)
        .map(|a| {
            let generating = open.contains(&a.id);
            facts_for(ctx, a, generating)
        })
        .collect()
}

fn focus_counts(facts: &[&Facts], today: NaiveDate) -> FocusCounts {
    let count = |f: Focus| {
        facts
            .iter()
            .filter(|x| x.app.is_active() && f.matches(x.next.as_ref(), x.to_document, today))
            .count()
    };
    FocusCounts {
        overdue: count(Focus::Overdue),
        today: count(Focus::Today),
        next7: count(Focus::Next7),
        to_document: count(Focus::ToDocument),
    }
}

/// Monday of the week containing `d`.
pub fn week_start(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

fn activity(ctx: &Ctx<'_>, today: NaiveDate) -> Result<Vec<WeekActivity>> {
    let current = week_start(today);
    let first = current - Duration::weeks(ACTIVITY_WEEKS as i64 - 1);
    let mut weeks: Vec<WeekActivity> = (0..ACTIVITY_WEEKS)
        .map(|i| WeekActivity {
            week_start: first + Duration::weeks(i as i64),
            applications_created: 0,
            pdfs_generated: 0,
            steps_and_feedback: 0,
        })
        .collect();
    let since = first
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_utc()
        - Duration::days(1);
    for e in events::recorded_since(ctx, since)? {
        let day = ctx.clock().local_date(e.recorded_at);
        if day < first || day > today {
            continue;
        }
        let idx = ((week_start(day) - first).num_days() / 7) as usize;
        let w = &mut weeks[idx];
        match e.data {
            EventData::Created { .. } => w.applications_created += 1,
            EventData::ResumeGenerated { .. } => w.pdfs_generated += 1,
            ref d if d.is_step_or_feedback() => w.steps_and_feedback += 1,
            _ => {}
        }
    }
    Ok(weeks)
}

fn row(f: &Facts, today: NaiveDate) -> ApplicationRow {
    ApplicationRow {
        id: f.app.id.clone(),
        title: f.app.title.clone(),
        company: f.app.company.clone(),
        location: f.app.location.clone(),
        work_mode: f.app.work_mode,
        status: f.app.status,
        close_reason: f.app.close_reason,
        progress: f.progress,
        next_action_due: due_kind(f.next.as_ref().and_then(|n| n.due_date), today),
        next_action: f.next.clone(),
        to_document: f.to_document,
        resume: f.resume.clone(),
        updated_at: f.app.updated_at,
    }
}

fn sort_rows(rows: &mut [ApplicationRow]) {
    rows.sort_by(|a, b| {
        let key = |r: &ApplicationRow| {
            let n = r.next_action.as_ref();
            (
                n.and_then(|n| n.due_date).is_none(),
                n.and_then(|n| n.due_date),
                n.and_then(|n| n.due_time),
            )
        };
        key(a).cmp(&key(b)).then(b.updated_at.cmp(&a.updated_at))
    });
}

fn search_matches(app: &Application, needle: &str) -> bool {
    needle.is_empty() || normalize(&app.title).contains(needle) || normalize(&app.company).contains(needle)
}

impl Store {
    /// Home screen: focus cards, active applications per status and weekly activity.
    pub fn home_summary(&self) -> Result<HomeSummary> {
        self.read(|ctx| {
            let today = ctx.today();
            let facts = all_facts(ctx, false)?;
            let refs: Vec<&Facts> = facts.iter().collect();
            let active: Vec<&Facts> = facts.iter().filter(|f| f.app.is_active()).collect();
            let status_counts = ApplicationStatus::ACTIVE
                .iter()
                .map(|s| (*s, active.iter().filter(|f| f.app.status == *s).count()))
                .collect();
            let activity = activity(ctx, today)?;
            Ok(HomeSummary {
                today,
                focus: focus_counts(&refs, today),
                status_counts,
                total_active: active.len(),
                weeks_with_activity: activity.iter().filter(|w| w.has_activity()).count(),
                activity,
            })
        })
    }

    /// Applications list with status tab, focus and search combined, sorted by next
    /// action (overdue first, then by due date, undated last).
    pub fn list_applications(&self, query: &ListQuery) -> Result<ApplicationList> {
        self.read(|ctx| {
            let today = ctx.today();
            let needle = normalize(&query.search);
            let facts = all_facts(ctx, false)?;
            let searched: Vec<&Facts> = facts.iter().filter(|f| search_matches(&f.app, &needle)).collect();
            let status_counts = StatusTab::ALL
                .iter()
                .map(|t| (*t, searched.iter().filter(|f| t.matches(f.app.status)).count()))
                .collect();
            let mut rows: Vec<ApplicationRow> = searched
                .iter()
                .filter(|f| query.status.matches(f.app.status))
                .filter(|f| {
                    query.focus == Focus::Any
                        || (f.app.is_active() && query.focus.matches(f.next.as_ref(), f.to_document, today))
                })
                .map(|f| row(f, today))
                .collect();
            sort_rows(&mut rows);
            Ok(ApplicationList {
                rows,
                status_counts,
                focus_counts: focus_counts(&searched, today),
                active_count: facts.iter().filter(|f| f.app.is_active()).count(),
            })
        })
    }

    /// Archived applications, most recently archived first, with search.
    pub fn list_archived(&self, search: &str) -> Result<Vec<ArchivedRow>> {
        self.read(|ctx| {
            let needle = normalize(search);
            let mut rows: Vec<ArchivedRow> = all_facts(ctx, true)?
                .into_iter()
                .filter(|f| search_matches(&f.app, &needle))
                .map(|f| ArchivedRow {
                    id: f.app.id.clone(),
                    title: f.app.title.clone(),
                    company: f.app.company.clone(),
                    location: f.app.location.clone(),
                    work_mode: f.app.work_mode,
                    status: f.app.status,
                    close_reason: f.app.close_reason,
                    progress: f.progress,
                    open_generation: f.resume.generating,
                    resume: f.resume.clone(),
                    archived_at: f.app.archived_at.expect("archived"),
                })
                .collect();
            rows.sort_by(|a, b| b.archived_at.cmp(&a.archived_at));
            Ok(rows)
        })
    }

    /// Everything the detail screen needs in one consistent read.
    pub fn application_detail(&self, application_id: &str) -> Result<ApplicationDetail> {
        self.read(|ctx| {
            let application = applications::get(ctx, application_id)?;
            let all_steps = steps::list(ctx, application_id)?;
            let acts = actions::list(ctx, application_id)?;
            let revisions = resumes::list(ctx, application_id)?;
            let subs = submissions::list(ctx, application_id)?;
            let open_jobs: Vec<GenerationJob> = query_vec(
                ctx,
                "SELECT id FROM generation_jobs WHERE application_id = ?1 AND state IN ('pending', 'running')",
                [application_id],
                |r| Ok(r.get::<_, String>(0)?),
            )?
            .into_iter()
            .map(|id| generation::queue::get(ctx, &id))
            .collect::<Result<_>>()?;
            let feedback = applications::feedback_for(ctx, application_id)?;
            let description_versions: i64 = ctx.query_row(
                "SELECT COUNT(*) FROM descriptions WHERE application_id = ?1",
                [application_id],
                |r| r.get(0),
            )?;
            Ok(ApplicationDetail {
                today: ctx.today(),
                progress: steps::progress_of(&all_steps),
                next_action: actions::next_action(&acts, &all_steps),
                resume: resume_summary(&revisions, &subs, !open_jobs.is_empty()),
                steps: all_steps,
                actions: acts,
                events: events::list_for(ctx, application_id)?,
                feedback,
                description: descriptions::current(ctx, application_id)?,
                description_versions: description_versions as usize,
                generations: generation::list_for_application(ctx, application_id)?,
                downloads: crate::downloads::list_for(ctx, application_id)?,
                revisions,
                submissions: subs,
                open_jobs,
                application,
            })
        })
    }
}
