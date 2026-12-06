//! Next actions and the focus filters shared by the home cards and the list.

use crate::applications;
use crate::db::{Ctx, Store};
use crate::error::{CoreError, Result};
use crate::events::{self, EventData};
use crate::model::Origin;
use crate::steps::{self, Step};
use crate::str_enum;
use crate::util::{date_str, new_id, query_opt, query_vec, required, time_str, to_json, ts, RowExt};
use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// A next action / interview registered for an application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub id: String,
    pub application_id: String,
    pub description: String,
    pub due_date: Option<NaiveDate>,
    pub due_time: Option<NaiveTime>,
    pub done: bool,
    pub done_at: Option<DateTime<Utc>>,
    /// Step this action belongs to; completing the step completes the action.
    pub step_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub origin: Origin,
}

/// Input for [`Store::add_action`] and [`Store::update_action`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ActionInput {
    pub description: String,
    pub due_date: Option<NaiveDate>,
    pub due_time: Option<NaiveTime>,
    pub step_id: Option<String>,
}

/// Where the next action comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NextActionSource {
    /// A registered action.
    Action { action_id: String },
    /// The current step, which has a planned date and no pending action linked to it.
    Step { step_id: String },
}

str_enum! {
    /// How the due date relates to today (red / blue / neutral in the UI).
    pub enum DueKind {
        Overdue => "overdue",
        Today => "today",
        Upcoming => "upcoming",
        NoDate => "no_date",
    }
}

/// The next action of an application: the earliest pending one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextAction {
    pub source: NextActionSource,
    /// Action description, or the step title (may be empty for untitled steps).
    pub description: String,
    pub due_date: Option<NaiveDate>,
    pub due_time: Option<NaiveTime>,
    /// Step the action completes, if any.
    pub step_id: Option<String>,
}

impl NextAction {
    /// Due kind relative to `today`.
    pub fn due_kind(&self, today: NaiveDate) -> DueKind {
        due_kind(self.due_date, today)
    }
}

/// Due kind of an optional date relative to `today`.
pub fn due_kind(due: Option<NaiveDate>, today: NaiveDate) -> DueKind {
    match due {
        None => DueKind::NoDate,
        Some(d) if d < today => DueKind::Overdue,
        Some(d) if d == today => DueKind::Today,
        Some(_) => DueKind::Upcoming,
    }
}

str_enum! {
    /// Focus filter ("Filtro por próxima ação"), identical on home cards and the list.
    pub enum Focus {
        /// No focus filter ("Qualquer").
        Any => "any",
        /// Next action due before today.
        Overdue => "overdue",
        /// Next action due today.
        Today => "today",
        /// Next action due from tomorrow to today + 7 days (today excluded).
        Next7 => "next7",
        /// Active presumed submission or submission with document pending.
        ToDocument => "to_document",
    }
}

impl Focus {
    /// The four focus cards of the home screen, in display order.
    pub const CARDS: [Focus; 4] = [Focus::Overdue, Focus::Today, Focus::Next7, Focus::ToDocument];

    /// Pure focus predicate for an *active* application.
    pub fn matches(self, next: Option<&NextAction>, to_document: bool, today: NaiveDate) -> bool {
        let due = next.and_then(|n| n.due_date);
        match self {
            Focus::Any => true,
            Focus::Overdue => due.is_some_and(|d| d < today),
            Focus::Today => due == Some(today),
            Focus::Next7 => due.is_some_and(|d| d > today && d <= today + Duration::days(7)),
            Focus::ToDocument => to_document,
        }
    }
}

fn map_action(row: &rusqlite::Row<'_>) -> Result<Action> {
    Ok(Action {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        description: row.get("description")?,
        due_date: row.date_opt("due_date")?,
        due_time: row.time_opt("due_time")?,
        done: row.flag("done")?,
        done_at: row.ts_opt("done_at")?,
        step_id: row.get("step_id")?,
        created_at: row.ts("created_at")?,
        origin: row.json("origin")?,
    })
}

pub(crate) fn list(ctx: &Ctx<'_>, application_id: &str) -> Result<Vec<Action>> {
    query_vec(
        ctx,
        "SELECT * FROM actions WHERE application_id = ?1 ORDER BY done, due_date IS NULL, due_date, due_time, created_at",
        [application_id],
        map_action,
    )
}

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Action> {
    query_opt(ctx, "SELECT * FROM actions WHERE id = ?1", [id], map_action)?
        .ok_or_else(|| CoreError::not_found("action", id))
}

/// Marks pending actions linked to `step_id` as done.
pub(crate) fn complete_linked_to_step(ctx: &Ctx<'_>, step_id: &str) -> Result<()> {
    ctx.execute(
        "UPDATE actions SET done = 1, done_at = ?2, updated_at = ?2 WHERE step_id = ?1 AND done = 0",
        params![step_id, ts(ctx.now())],
    )?;
    Ok(())
}

/// Computes the next action from pending actions and the current step.
///
/// Candidates are the pending actions plus the current step when it has a planned
/// date and no pending action is linked to it. The earliest due date wins (time
/// breaks ties, undated last, actions before steps, then creation order).
pub fn next_action(actions: &[Action], steps: &[Step]) -> Option<NextAction> {
    let mut candidates: Vec<(NextAction, i32, DateTime<Utc>)> = actions
        .iter()
        .filter(|a| !a.done)
        .map(|a| {
            (
                NextAction {
                    source: NextActionSource::Action {
                        action_id: a.id.clone(),
                    },
                    description: a.description.clone(),
                    due_date: a.due_date,
                    due_time: a.due_time,
                    step_id: a.step_id.clone(),
                },
                0,
                a.created_at,
            )
        })
        .collect();
    if let Some(step) = steps::current_step(steps) {
        let linked = actions
            .iter()
            .any(|a| !a.done && a.step_id.as_deref() == Some(step.id.as_str()));
        if step.planned_date.is_some() && !linked {
            candidates.push((
                NextAction {
                    source: NextActionSource::Step {
                        step_id: step.id.clone(),
                    },
                    description: step.title.clone(),
                    due_date: step.planned_date,
                    due_time: step.planned_time,
                    step_id: Some(step.id.clone()),
                },
                1,
                DateTime::<Utc>::MIN_UTC,
            ));
        }
    }
    candidates
        .into_iter()
        .min_by(|(a, ra, ca), (b, rb, cb)| {
            (a.due_date.is_none(), a.due_date, a.due_time.unwrap_or(NaiveTime::MIN), *ra, *ca).cmp(&(
                b.due_date.is_none(),
                b.due_date,
                b.due_time.unwrap_or(NaiveTime::MIN),
                *rb,
                *cb,
            ))
        })
        .map(|(n, _, _)| n)
}

/// What [`Store::complete_next_action`] did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CompletedNext {
    /// The current step was completed (the UI opens the comment dialog).
    Step { step: Step },
    /// An action without step was completed.
    Action { action: Action },
    /// There was no next action.
    Nothing,
}

fn complete_action_in(ctx: &Ctx<'_>, action: &Action, origin: &Origin) -> Result<Action> {
    ctx.execute(
        "UPDATE actions SET done = 1, done_at = ?2, updated_at = ?2 WHERE id = ?1",
        params![action.id, ts(ctx.now())],
    )?;
    applications::touch(ctx, &action.application_id)?;
    events::record(
        ctx,
        &action.application_id,
        origin,
        &EventData::ActionCompleted {
            action_id: action.id.clone(),
            description: action.description.clone(),
        },
    )?;
    get(ctx, &action.id)
}

fn validate_step_link(ctx: &Ctx<'_>, application_id: &str, step_id: Option<&str>) -> Result<()> {
    if let Some(sid) = step_id {
        let step = steps::get(ctx, sid)?;
        if step.application_id != application_id {
            return Err(CoreError::invalid("step_id"));
        }
    }
    Ok(())
}

impl Store {
    /// Actions of an application (pending first, by due date).
    pub fn list_actions(&self, application_id: &str) -> Result<Vec<Action>> {
        self.read(|ctx| list(ctx, application_id))
    }

    /// Registers a next action.
    pub fn add_action(&self, application_id: &str, input: ActionInput, origin: &Origin) -> Result<Action> {
        self.write(|ctx| {
            applications::get(ctx, application_id)?;
            let description = required(&input.description, "description")?;
            validate_step_link(ctx, application_id, input.step_id.as_deref())?;
            let id = new_id();
            let now = ts(ctx.now());
            ctx.execute(
                "INSERT INTO actions (id, application_id, description, due_date, due_time, step_id,
                     created_at, updated_at, origin)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8)",
                params![
                    id,
                    application_id,
                    description,
                    input.due_date.map(date_str),
                    input.due_time.map(time_str),
                    input.step_id,
                    now,
                    to_json(origin)?
                ],
            )?;
            applications::touch(ctx, application_id)?;
            get(ctx, &id)
        })
    }

    /// Edits or reschedules an action ("Reagendar").
    pub fn update_action(&self, action_id: &str, input: ActionInput) -> Result<Action> {
        self.write(|ctx| {
            let action = get(ctx, action_id)?;
            let description = required(&input.description, "description")?;
            validate_step_link(ctx, &action.application_id, input.step_id.as_deref())?;
            ctx.execute(
                "UPDATE actions SET description = ?2, due_date = ?3, due_time = ?4, step_id = ?5,
                     updated_at = ?6 WHERE id = ?1",
                params![
                    action_id,
                    description,
                    input.due_date.map(date_str),
                    input.due_time.map(time_str),
                    input.step_id,
                    ts(ctx.now())
                ],
            )?;
            applications::touch(ctx, &action.application_id)?;
            get(ctx, action_id)
        })
    }

    /// Completes an action. An action linked to the current step completes the step
    /// (which completes the action); otherwise only the action is completed.
    pub fn complete_action(&self, action_id: &str, origin: &Origin) -> Result<Action> {
        self.write(|ctx| {
            let action = get(ctx, action_id)?;
            if action.done {
                return Ok(action);
            }
            if let Some(step_id) = &action.step_id {
                let steps = steps::list(ctx, &action.application_id)?;
                if steps::current_step(&steps).map(|s| s.id.as_str()) == Some(step_id.as_str()) {
                    steps::complete_in(ctx, step_id, origin)?;
                    return get(ctx, action_id);
                }
            }
            complete_action_in(ctx, &action, origin)
        })
    }

    /// Reopens a completed action.
    pub fn reopen_action(&self, action_id: &str) -> Result<Action> {
        self.write(|ctx| {
            let action = get(ctx, action_id)?;
            ctx.execute(
                "UPDATE actions SET done = 0, done_at = NULL, updated_at = ?2 WHERE id = ?1",
                params![action_id, ts(ctx.now())],
            )?;
            applications::touch(ctx, &action.application_id)?;
            get(ctx, action_id)
        })
    }

    /// Deletes an action.
    pub fn delete_action(&self, action_id: &str) -> Result<()> {
        self.write(|ctx| {
            let action = get(ctx, action_id)?;
            ctx.execute("DELETE FROM actions WHERE id = ?1", [action_id])?;
            applications::touch(ctx, &action.application_id)?;
            Ok(())
        })
    }

    /// The next action of an application (see [`next_action`]).
    pub fn next_action(&self, application_id: &str) -> Result<Option<NextAction>> {
        self.read(|ctx| Ok(next_action(&list(ctx, application_id)?, &steps::list(ctx, application_id)?)))
    }

    /// "Marcar como concluída" on the next-action banner: completes the current step
    /// when the next action is (or is linked to) it, otherwise the action itself.
    pub fn complete_next_action(&self, application_id: &str, origin: &Origin) -> Result<CompletedNext> {
        self.write(|ctx| {
            let actions = list(ctx, application_id)?;
            let all_steps = steps::list(ctx, application_id)?;
            let Some(next) = next_action(&actions, &all_steps) else {
                return Ok(CompletedNext::Nothing);
            };
            let current = steps::current_step(&all_steps).map(|s| s.id.clone());
            if let Some(step_id) = next.step_id.as_ref().filter(|s| Some(*s) == current.as_ref()) {
                let step = steps::complete_in(ctx, step_id, origin)?;
                return Ok(CompletedNext::Step { step });
            }
            match next.source {
                NextActionSource::Action { action_id } => {
                    let action = get(ctx, &action_id)?;
                    Ok(CompletedNext::Action {
                        action: complete_action_in(ctx, &action, origin)?,
                    })
                }
                NextActionSource::Step { .. } => Ok(CompletedNext::Nothing),
            }
        })
    }
}
