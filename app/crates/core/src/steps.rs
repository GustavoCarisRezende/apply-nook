//! Per-application selection-process steps, completed strictly in order.
//!
//! Rules: done steps always form a contiguous block at the start; only the current
//! step (first pending) can be marked done and only the last done step can be unmarked;
//! done steps cannot move or be removed; pending steps cannot move before a done step.

use crate::applications;
use crate::db::{Ctx, Store};
use crate::error::{Code, CoreError, Result};
use crate::events::{self, EventData};
use crate::model::Origin;
use crate::util::{date_str, new_id, query_opt, query_vec, time_str, ts, RowExt};
use chrono::{NaiveDate, NaiveTime};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Title shown (pt-BR source text) for a step saved without a title. Steps are stored
/// with an empty title so that the interface can localise this label.
pub const UNTITLED_STEP_TITLE: &str = "Etapa sem título";

/// One step of the selection process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub application_id: String,
    /// 1-based position.
    pub position: u32,
    /// May be empty: see [`UNTITLED_STEP_TITLE`].
    pub title: String,
    pub description: Option<String>,
    /// Private comment of the person.
    pub comment: Option<String>,
    pub planned_date: Option<NaiveDate>,
    pub planned_time: Option<NaiveTime>,
    pub done: bool,
    pub done_on: Option<NaiveDate>,
}

impl Step {
    /// Title or the untitled placeholder.
    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            UNTITLED_STEP_TITLE
        } else {
            &self.title
        }
    }
}

/// X/Y progress: `done` of `total` steps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepProgress {
    pub done: u32,
    pub total: u32,
}

impl StepProgress {
    /// True when there is at least one step and all are done.
    pub fn all_done(&self) -> bool {
        self.total > 0 && self.done == self.total
    }
}

/// Fields of a step to add.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NewStep {
    pub title: String,
    pub description: Option<String>,
    pub planned_date: Option<NaiveDate>,
    pub planned_time: Option<NaiveTime>,
}

/// One row of the "Gerenciar etapas" panel. The order of the list is the new order;
/// existing steps missing from the list are removed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StepEdit {
    /// `None` for a step added in the panel.
    pub id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub comment: Option<String>,
    pub planned_date: Option<NaiveDate>,
    pub planned_time: Option<NaiveTime>,
    pub done: bool,
    /// Completion date (editable to correct records); defaults to today when marking.
    pub done_on: Option<NaiveDate>,
}

impl From<&Step> for StepEdit {
    fn from(s: &Step) -> Self {
        StepEdit {
            id: Some(s.id.clone()),
            title: s.title.clone(),
            description: s.description.clone(),
            comment: s.comment.clone(),
            planned_date: s.planned_date,
            planned_time: s.planned_time,
            done: s.done,
            done_on: s.done_on,
        }
    }
}

fn map_step(row: &rusqlite::Row<'_>) -> Result<Step> {
    Ok(Step {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        position: row.get("position")?,
        title: row.get("title")?,
        description: row.get("description")?,
        comment: row.get("comment")?,
        planned_date: row.date_opt("planned_date")?,
        planned_time: row.time_opt("planned_time")?,
        done: row.flag("done")?,
        done_on: row.date_opt("done_on")?,
    })
}

pub(crate) fn list(ctx: &Ctx<'_>, application_id: &str) -> Result<Vec<Step>> {
    query_vec(
        ctx,
        "SELECT * FROM steps WHERE application_id = ?1 ORDER BY position",
        [application_id],
        map_step,
    )
}

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Step> {
    query_opt(ctx, "SELECT * FROM steps WHERE id = ?1", [id], map_step)?
        .ok_or_else(|| CoreError::not_found("step", id))
}

/// X/Y of a list of steps.
pub fn progress_of(steps: &[Step]) -> StepProgress {
    StepProgress {
        done: steps.iter().filter(|s| s.done).count() as u32,
        total: steps.len() as u32,
    }
}

/// The current step: first pending one.
pub fn current_step(steps: &[Step]) -> Option<&Step> {
    steps.iter().find(|s| !s.done)
}

fn opt_text(v: Option<String>) -> Option<String> {
    crate::util::clean_opt(v)
}

fn set_done(ctx: &Ctx<'_>, step: &Step, done: bool, on: Option<NaiveDate>) -> Result<()> {
    ctx.execute(
        "UPDATE steps SET done = ?2, done_on = ?3, updated_at = ?4 WHERE id = ?1",
        params![step.id, done, on.map(date_str), ts(ctx.now())],
    )?;
    if done {
        crate::actions::complete_linked_to_step(ctx, &step.id)?;
    }
    Ok(())
}

/// Marks the current step as done (today) — counts as activity.
pub(crate) fn complete_in(ctx: &Ctx<'_>, step_id: &str, origin: &Origin) -> Result<Step> {
    let step = get(ctx, step_id)?;
    let steps = list(ctx, &step.application_id)?;
    if current_step(&steps).map(|s| s.id.as_str()) != Some(step_id) {
        return Err(CoreError::rule(Code::StepNotCurrent));
    }
    set_done(ctx, &step, true, Some(ctx.today()))?;
    applications::touch(ctx, &step.application_id)?;
    events::record(
        ctx,
        &step.application_id,
        origin,
        &EventData::StepCompleted {
            step_id: step.id.clone(),
            title: step.title.clone(),
            position: step.position,
        },
    )?;
    get(ctx, step_id)
}

/// Inserts the stages declared at creation (listed in the job posting), in order, without a
/// history event of their own: the creation event already tells where they came from.
pub(crate) fn insert_declared(ctx: &Ctx<'_>, application_id: &str, steps: &[NewStep]) -> Result<()> {
    let mut seen: Vec<String> = Vec::new();
    let mut position = 0u32;
    for s in steps {
        let title = s.title.trim().to_owned();
        if title.is_empty() || seen.contains(&title.to_lowercase()) {
            continue;
        }
        seen.push(title.to_lowercase());
        position += 1;
        let now = ts(ctx.now());
        ctx.execute(
            "INSERT INTO steps (id, application_id, position, title, description, planned_date,
                 planned_time, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
            params![
                new_id(),
                application_id,
                position,
                title,
                opt_text(s.description.clone()),
                s.planned_date.map(date_str),
                s.planned_time.map(time_str),
                now
            ],
        )?;
    }
    Ok(())
}

impl Store {
    /// Steps of an application in order.
    pub fn list_steps(&self, application_id: &str) -> Result<Vec<Step>> {
        self.read(|ctx| list(ctx, application_id))
    }

    /// X/Y progress of an application.
    pub fn step_progress(&self, application_id: &str) -> Result<StepProgress> {
        self.read(|ctx| Ok(progress_of(&list(ctx, application_id)?)))
    }

    /// Appends a pending step (recorded in the history as a steps edit).
    pub fn add_step(&self, application_id: &str, input: NewStep, origin: &Origin) -> Result<Step> {
        self.write(|ctx| {
            applications::get(ctx, application_id)?;
            let position = list(ctx, application_id)?.len() as u32 + 1;
            let id = new_id();
            let now = ts(ctx.now());
            let title = input.title.trim().to_owned();
            ctx.execute(
                "INSERT INTO steps (id, application_id, position, title, description, planned_date,
                     planned_time, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                params![
                    id,
                    application_id,
                    position,
                    title,
                    opt_text(input.description),
                    input.planned_date.map(date_str),
                    input.planned_time.map(time_str),
                    now
                ],
            )?;
            applications::touch(ctx, application_id)?;
            events::record(
                ctx,
                application_id,
                origin,
                &EventData::StepsEdited {
                    added: vec![title],
                    removed: vec![],
                    edited: vec![],
                    reordered: false,
                },
            )?;
            get(ctx, &id)
        })
    }

    /// Marks the current step as done; fails with `StepNotCurrent` otherwise.
    /// Linked next actions are completed too.
    pub fn complete_step(&self, step_id: &str, origin: &Origin) -> Result<Step> {
        self.write(|ctx| complete_in(ctx, step_id, origin))
    }

    /// Unmarks the last done step (a correction kept in the history);
    /// fails with `StepNotLastDone` otherwise.
    pub fn uncomplete_step(&self, step_id: &str, origin: &Origin) -> Result<Step> {
        self.write(|ctx| {
            let step = get(ctx, step_id)?;
            let steps = list(ctx, &step.application_id)?;
            let last_done = steps.iter().rfind(|s| s.done);
            if last_done.map(|s| s.id.as_str()) != Some(step_id) {
                return Err(CoreError::rule(Code::StepNotLastDone));
            }
            set_done(ctx, &step, false, None)?;
            applications::touch(ctx, &step.application_id)?;
            events::record(
                ctx,
                &step.application_id,
                origin,
                &EventData::StepUncompleted {
                    step_id: step.id.clone(),
                    title: step.title.clone(),
                    position: step.position,
                },
            )?;
            get(ctx, step_id)
        })
    }

    /// Saves the comment of a step (the "Etapa concluída" dialog). No history event.
    pub fn set_step_comment(&self, step_id: &str, comment: Option<String>) -> Result<Step> {
        self.write(|ctx| {
            get(ctx, step_id)?;
            ctx.execute(
                "UPDATE steps SET comment = ?2, updated_at = ?3 WHERE id = ?1",
                params![step_id, opt_text(comment), ts(ctx.now())],
            )?;
            get(ctx, step_id)
        })
    }

    /// Applies the whole "Gerenciar etapas" panel atomically, enforcing the order rules.
    /// Records a `StepsEdited` event plus `StepCompleted`/`StepUncompleted` for toggles.
    pub fn save_steps(
        &self,
        application_id: &str,
        edits: Vec<StepEdit>,
        origin: &Origin,
    ) -> Result<Vec<Step>> {
        self.write(|ctx| save_steps_in(ctx, application_id, edits, origin))
    }
}

/// Validates the final ordering against the original steps.
fn validate_plan(original: &[Step], edits: &[StepEdit]) -> Result<()> {
    let by_id: HashMap<&str, &Step> = original.iter().map(|s| (s.id.as_str(), s)).collect();
    for e in edits {
        if let Some(id) = &e.id {
            if !by_id.contains_key(id.as_str()) {
                return Err(CoreError::not_found("step", id.clone()));
            }
        }
    }
    // Done steps cannot be removed.
    for s in original.iter().filter(|s| s.done) {
        if !edits.iter().any(|e| e.id.as_deref() == Some(s.id.as_str())) {
            return Err(CoreError::rule(Code::StepDoneCannotBeRemoved));
        }
    }
    // Originally done steps keep their positions.
    for (old_idx, s) in original.iter().enumerate().filter(|(_, s)| s.done) {
        let new_idx = edits.iter().position(|e| e.id.as_deref() == Some(s.id.as_str()));
        if new_idx != Some(old_idx) {
            return Err(CoreError::rule(Code::StepInvalidOrder));
        }
    }
    // Done steps form a contiguous prefix.
    let first_pending = edits.iter().position(|e| !e.done).unwrap_or(edits.len());
    if edits[first_pending..].iter().any(|e| e.done) {
        return Err(CoreError::rule(Code::StepNotCurrent));
    }
    Ok(())
}

fn save_steps_in(
    ctx: &Ctx<'_>,
    application_id: &str,
    edits: Vec<StepEdit>,
    origin: &Origin,
) -> Result<Vec<Step>> {
    applications::get(ctx, application_id)?;
    let original = list(ctx, application_id)?;
    validate_plan(&original, &edits)?;
    let by_id: HashMap<String, Step> = original.iter().map(|s| (s.id.clone(), s.clone())).collect();

    let mut added = Vec::new();
    let mut edited = Vec::new();
    let mut toggles: Vec<(Step, bool)> = Vec::new();
    let kept: Vec<&str> = edits.iter().filter_map(|e| e.id.as_deref()).collect();
    let removed: Vec<String> = original
        .iter()
        .filter(|s| !kept.contains(&s.id.as_str()))
        .map(|s| s.title.clone())
        .collect();
    let old_order: Vec<&str> = original
        .iter()
        .filter(|s| kept.contains(&s.id.as_str()))
        .map(|s| s.id.as_str())
        .collect();
    let reordered = old_order != kept;

    for s in original.iter().filter(|s| !kept.contains(&s.id.as_str())) {
        ctx.execute("DELETE FROM steps WHERE id = ?1", [&s.id])?;
    }

    let now = ts(ctx.now());
    for (idx, e) in edits.into_iter().enumerate() {
        let position = idx as u32 + 1;
        let title = e.title.trim().to_owned();
        let done_on = if e.done {
            Some(e.done_on.unwrap_or_else(|| ctx.today()))
        } else {
            None
        };
        let description = opt_text(e.description);
        let comment = opt_text(e.comment);
        let planned_date = e.planned_date.map(date_str);
        let planned_time = e.planned_time.map(time_str);
        match e.id {
            None => {
                let id = new_id();
                ctx.execute(
                    "INSERT INTO steps (id, application_id, position, title, description, comment,
                         planned_date, planned_time, done, done_on, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
                    params![
                        id,
                        application_id,
                        position,
                        title,
                        description,
                        comment,
                        planned_date,
                        planned_time,
                        e.done,
                        done_on.map(date_str),
                        now
                    ],
                )?;
                added.push(title);
                if e.done {
                    toggles.push((get(ctx, &id)?, true));
                }
            }
            Some(id) => {
                let old = &by_id[&id];
                let content_changed = old.title != title
                    || old.description != description
                    || old.comment != comment
                    || old.planned_date.map(date_str) != planned_date
                    || old.planned_time.map(time_str) != planned_time
                    || (old.done && e.done && old.done_on != done_on);
                ctx.execute(
                    "UPDATE steps SET position = ?2, title = ?3, description = ?4, comment = ?5,
                         planned_date = ?6, planned_time = ?7, done = ?8, done_on = ?9, updated_at = ?10
                     WHERE id = ?1",
                    params![
                        id,
                        position,
                        title,
                        description,
                        comment,
                        planned_date,
                        planned_time,
                        e.done,
                        done_on.map(date_str),
                        now
                    ],
                )?;
                if content_changed {
                    edited.push(title.clone());
                }
                if old.done != e.done {
                    toggles.push((get(ctx, &id)?, e.done));
                }
            }
        }
    }

    for (step, done) in &toggles {
        if *done {
            crate::actions::complete_linked_to_step(ctx, &step.id)?;
        }
        let data = if *done {
            EventData::StepCompleted {
                step_id: step.id.clone(),
                title: step.title.clone(),
                position: step.position,
            }
        } else {
            EventData::StepUncompleted {
                step_id: step.id.clone(),
                title: step.title.clone(),
                position: step.position,
            }
        };
        events::record(ctx, application_id, origin, &data)?;
    }
    if !added.is_empty() || !removed.is_empty() || !edited.is_empty() || reordered {
        events::record(
            ctx,
            application_id,
            origin,
            &EventData::StepsEdited {
                added,
                removed,
                edited,
                reordered,
            },
        )?;
    }
    applications::touch(ctx, application_id)?;
    list(ctx, application_id)
}
