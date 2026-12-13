//! Versioned job descriptions, written as plain text or the Markdown subset of
//! [`crate::markdown`]. Changing the words keeps the previous version and withdraws the
//! approvals that used it; changing only the formatting rewrites the current version.

use crate::applications;
use crate::db::{Ctx, Store};
use crate::error::{CoreError, Result};
use crate::events::{self, EventData, InvalidationReason};
use crate::model::{Lang, Origin};
use crate::util::{new_id, query_opt, query_vec, to_json, ts, RowExt};
use apply_nook_ats::LangDetection;
use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// One version of the job description (text and formatting only; nothing in it is
/// followed or executed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Description {
    pub id: String,
    pub application_id: String,
    /// 1, 2, 3… per application.
    pub number: u32,
    pub text: String,
    pub captured_at: DateTime<Utc>,
    /// Detected or confirmed language; `None` = undetermined (coverage unavailable).
    pub lang: Option<Lang>,
    /// True when the person confirmed `lang`.
    pub lang_confirmed: bool,
    pub created_at: DateTime<Utc>,
    pub origin: Origin,
}

fn map_description(row: &rusqlite::Row<'_>) -> Result<Description> {
    Ok(Description {
        id: row.get("id")?,
        application_id: row.get("application_id")?,
        number: row.get("number")?,
        text: row.get("text")?,
        captured_at: row.ts("captured_at")?,
        lang: row.get("lang")?,
        lang_confirmed: row.flag("lang_confirmed")?,
        created_at: row.ts("created_at")?,
        origin: row.json("origin")?,
    })
}

/// Language detected by the comparator for `text`.
pub fn detect_lang(text: &str) -> Option<Lang> {
    match apply_nook_ats::detect_language(text) {
        LangDetection::Detected(l) => Some(Lang::from_ats(l)),
        LangDetection::Undetermined => None,
    }
}

pub(crate) fn get(ctx: &Ctx<'_>, id: &str) -> Result<Description> {
    query_opt(ctx, "SELECT * FROM descriptions WHERE id = ?1", [id], map_description)?
        .ok_or_else(|| CoreError::not_found("description", id))
}

/// Latest description version of an application.
pub(crate) fn current(ctx: &Ctx<'_>, application_id: &str) -> Result<Option<Description>> {
    query_opt(
        ctx,
        "SELECT * FROM descriptions WHERE application_id = ?1 ORDER BY number DESC LIMIT 1",
        [application_id],
        map_description,
    )
}

fn insert_row(
    ctx: &Ctx<'_>,
    application_id: &str,
    text: &str,
    lang: Option<Lang>,
    confirmed: bool,
    origin: &Origin,
) -> Result<Description> {
    let number: u32 = ctx.query_row(
        "SELECT COALESCE(MAX(number), 0) + 1 FROM descriptions WHERE application_id = ?1",
        [application_id],
        |r| r.get(0),
    )?;
    let id = new_id();
    let now = ts(ctx.now());
    ctx.execute(
        "INSERT INTO descriptions (id, application_id, number, text, captured_at, lang,
             lang_confirmed, created_at, origin)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?5, ?8)",
        params![id, application_id, number, text, now, lang, confirmed, to_json(origin)?],
    )?;
    get(ctx, &id)
}

/// Adds a new description version (language detected). The first version is part of
/// the creation; later versions record `DescriptionEdited` and withdraw approvals.
pub(crate) fn insert_version(
    ctx: &Ctx<'_>,
    application_id: &str,
    text: &str,
    origin: &Origin,
) -> Result<Description> {
    let had_previous = current(ctx, application_id)?.is_some();
    let desc = insert_row(ctx, application_id, text, detect_lang(text), false, origin)?;
    if had_previous {
        after_new_version(ctx, &desc, origin)?;
    }
    Ok(desc)
}

fn after_new_version(ctx: &Ctx<'_>, desc: &Description, origin: &Origin) -> Result<()> {
    crate::resumes::invalidate_application_approvals(
        ctx,
        &desc.application_id,
        InvalidationReason::DescriptionEdited,
        origin,
    )?;
    applications::touch(ctx, &desc.application_id)?;
    events::record(
        ctx,
        &desc.application_id,
        origin,
        &EventData::DescriptionEdited {
            description_id: desc.id.clone(),
            number: desc.number,
        },
    )?;
    Ok(())
}

/// Same words and same requirements: only the formatting changed. Line breaks matter to
/// the requirement reader, so comparing words alone is not enough.
fn is_reformat(ctx: &Ctx<'_>, current: &Description, text: &str) -> Result<bool> {
    use crate::markdown::{fingerprint, unformatted};
    if fingerprint(&current.text) != fingerprint(text) {
        return Ok(false);
    }
    let Some(lang) = current.lang else {
        return Ok(true);
    };
    let vocab = apply_nook_ats::merge_vocab(&crate::profile::load(ctx)?.vocab());
    let read = |t: &str| -> Vec<_> {
        apply_nook_ats::extract_requirements(&unformatted(t), lang.to_ats(), &vocab)
            .into_iter()
            .map(|r| (r.kind, r.condition, r.min_years))
            .collect()
    };
    Ok(read(&current.text) == read(text))
}

fn is_used(ctx: &Ctx<'_>, description_id: &str) -> Result<bool> {
    let n: i64 = ctx.query_row(
        "SELECT (SELECT COUNT(*) FROM approvals WHERE description_id = ?1)
              + (SELECT COUNT(*) FROM generations WHERE description_id = ?1)",
        [description_id],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

impl Store {
    /// Saves a new description text for the application. The previous version is kept;
    /// approvals of this application are withdrawn (they used the old text).
    /// Saving the same text again is a no-op, and a change of formatting only (same
    /// words) rewrites the current version and keeps the approvals.
    pub fn set_description(
        &self,
        application_id: &str,
        text: &str,
        origin: &Origin,
    ) -> Result<Description> {
        let text = crate::util::required(text, "description")?;
        self.write(|ctx| {
            applications::get(ctx, application_id)?;
            if let Some(cur) = current(ctx, application_id)? {
                if cur.text == text {
                    return Ok(cur);
                }
                if is_reformat(ctx, &cur, &text)? {
                    ctx.execute("UPDATE descriptions SET text = ?2 WHERE id = ?1", params![cur.id, text])?;
                    applications::touch(ctx, application_id)?;
                    events::record(
                        ctx,
                        application_id,
                        origin,
                        &EventData::DescriptionFormatted { description_id: cur.id.clone(), number: cur.number },
                    )?;
                    return get(ctx, &cur.id);
                }
            }
            let desc = insert_row(ctx, application_id, &text, detect_lang(&text), false, origin)?;
            after_new_version(ctx, &desc, origin)?;
            Ok(desc)
        })
    }

    /// Confirms or corrects the language of a description. If the version was already
    /// used by an approval or generation, a new version with the same text is created
    /// (so the old report stays historical and a new approval is required).
    pub fn confirm_description_language(
        &self,
        description_id: &str,
        lang: Lang,
        origin: &Origin,
    ) -> Result<Description> {
        self.write(|ctx| {
            let desc = get(ctx, description_id)?;
            if desc.lang == Some(lang) && desc.lang_confirmed {
                return Ok(desc);
            }
            if is_used(ctx, &desc.id)? {
                let new = insert_row(ctx, &desc.application_id, &desc.text, Some(lang), true, origin)?;
                after_new_version(ctx, &new, origin)?;
                return Ok(new);
            }
            ctx.execute(
                "UPDATE descriptions SET lang = ?2, lang_confirmed = 1 WHERE id = ?1",
                params![desc.id, lang],
            )?;
            get(ctx, &desc.id)
        })
    }

    /// Latest description of an application, if any.
    pub fn current_description(&self, application_id: &str) -> Result<Option<Description>> {
        self.read(|ctx| current(ctx, application_id))
    }

    /// A specific description version.
    pub fn get_description(&self, id: &str) -> Result<Description> {
        self.read(|ctx| get(ctx, id))
    }

    /// All versions, newest first.
    pub fn list_descriptions(&self, application_id: &str) -> Result<Vec<Description>> {
        self.read(|ctx| {
            query_vec(
                ctx,
                "SELECT * FROM descriptions WHERE application_id = ?1 ORDER BY number DESC",
                [application_id],
                map_description,
            )
        })
    }
}
