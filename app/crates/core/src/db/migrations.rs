//! Versioned schema migrations (`PRAGMA user_version`).

use crate::error::Result;
use crate::util::{new_id, ts};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

/// `(version, name, sql)` for every migration, in order.
pub const MIGRATIONS: &[(i64, &str, &str)] = &[
    (1, "0001_initial", include_str!("migrations/0001_initial.sql")),
    (2, "0002_education_level", include_str!("migrations/0002_education_level.sql")),
    (3, "0003_benefits", include_str!("migrations/0003_benefits.sql")),
    (4, "0004_notification_batches", include_str!("migrations/0004_notification_batches.sql")),
    (5, "0005_notification_application_index", include_str!("migrations/0005_notification_application_index.sql")),
    (6, "0006_activity_list_markers", include_str!("migrations/0006_activity_list_markers.sql")),
];

/// Schema version this binary knows.
pub const LATEST_SCHEMA_VERSION: i64 = MIGRATIONS[MIGRATIONS.len() - 1].0;

/// Current `user_version` of a connection.
pub(crate) fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Applies every migration above the current version up to `target`.
pub(crate) fn migrate(conn: &mut Connection, target: i64) -> Result<()> {
    let current = schema_version(conn)?;
    if current > LATEST_SCHEMA_VERSION {
        return Err(crate::CoreError::SchemaMismatch {
            found: current,
            expected: LATEST_SCHEMA_VERSION,
        });
    }
    for (version, _name, sql) in MIGRATIONS {
        if *version <= current || *version > target {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        if *version == 6 {
            mark_activity_lines(&tx)?;
        }
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

/// Migration 6: a line of an experience is a list item only when it starts with "- ".
/// Every line written before that was one, so each gets the marker and looks the same:
/// experiences, adjusted texts of drafts and suggestions still waiting for the person.
fn mark_activity_lines(conn: &Connection) -> Result<()> {
    let rows = |sql: &str| -> Result<Vec<(String, String)>> {
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    };
    let mark_array = |value: &mut Value| {
        if let Some(lines) = value.as_array_mut() {
            for line in lines {
                if let Some(text) = line.as_str() {
                    *line = Value::String(marked(text));
                }
            }
        }
    };
    for (id, json) in rows("SELECT id, bullets FROM experiences")? {
        let mut value: Value = serde_json::from_str(&json)?;
        mark_array(&mut value);
        conn.execute("UPDATE experiences SET bullets = ?2 WHERE id = ?1", [&id, &value.to_string()])?;
    }
    for (id, json) in rows("SELECT id, content FROM resume_revisions")? {
        let mut value: Value = serde_json::from_str(&json)?;
        let sections = value.get_mut("sections").and_then(Value::as_array_mut);
        for section in sections.into_iter().flatten().filter(|s| s["kind"] == "experience") {
            for item in section.get_mut("items").and_then(Value::as_array_mut).into_iter().flatten() {
                if let Some(text) = item.get("adjusted_text").and_then(Value::as_str) {
                    let lines: Vec<String> = text.lines().filter(|l| !l.trim().is_empty()).map(marked).collect();
                    item["adjusted_text"] = Value::String(lines.join("\n"));
                }
            }
        }
        conn.execute("UPDATE resume_revisions SET content = ?2 WHERE id = ?1", [&id, &value.to_string()])?;
    }
    let pending = "SELECT id, payload FROM notifications
         WHERE kind = 'profile_bullets_suggestion' AND state = 'pending'";
    for (id, json) in rows(pending)? {
        let mut value: Value = serde_json::from_str(&json)?;
        if let Some(lines) = value.get_mut("bullets") {
            mark_array(lines);
        } else if let Some(object) = value.as_object_mut() {
            for inner in object.values_mut() {
                if let Some(lines) = inner.get_mut("bullets") {
                    mark_array(lines);
                }
            }
        }
        conn.execute("UPDATE notifications SET payload = ?2 WHERE id = ?1", [&id, &value.to_string()])?;
    }
    Ok(())
}

fn marked(line: &str) -> String {
    let words = line.trim().trim_start_matches(['•', '·', '‣', '◦']).trim_start();
    if words.starts_with("- ") {
        words.to_owned()
    } else {
        format!("- {}", words.strip_prefix("* ").unwrap_or(words))
    }
}

/// Inserts singleton rows that every database needs.
pub(crate) fn ensure_defaults(conn: &Connection, now: DateTime<Utc>) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO meta (key, value) VALUES ('instance_id', ?1)",
        [new_id()],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO service_status (id, installed, state, updated_at)
         VALUES (1, 0, 'not_installed', ?1)",
        [ts(now)],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO profile_identity (id, display_name, updated_at)
         VALUES ('identity', '', ?1)",
        [ts(now)],
    )?;
    Ok(())
}

/// The database instance identifier stored in `meta`.
pub(crate) fn instance_id(conn: &Connection) -> Result<String> {
    Ok(conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'instance_id'",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_lines_written_before_the_marker_keep_being_list_items() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, 5).unwrap();
        conn.execute_batch(
            r#"INSERT INTO experiences (id, role, org, start_month, bullets, position, created_at, updated_at)
               VALUES ('e', 'Dev', 'Acme', '2022-01', '["Criei APIs","• Fiz testes","- Já marcada"]', 0, 'now', 'now');"#,
        )
        .unwrap();
        migrate(&mut conn, 6).unwrap();
        let bullets: String = conn.query_row("SELECT bullets FROM experiences", [], |r| r.get(0)).unwrap();
        assert_eq!(bullets, r#"["- Criei APIs","- Fiz testes","- Já marcada"]"#);
    }

    #[test]
    fn marking_activity_lines_keeps_the_approvals() {
        let store = crate::Store::open_in_memory().unwrap();
        let ui = crate::Origin::Ui;
        let job = store
            .add_experience(crate::profile::ExperienceInput {
                role: "Dev".into(),
                org: "Acme".into(),
                start: "2022-01".parse().ok(),
                current: true,
                bullets: vec!["Criei APIs".into()],
                ..Default::default()
            })
            .unwrap();
        let app = store
            .create_application(
                crate::applications::NewApplication { title: "Dev".into(), company: "Rota".into(), ..Default::default() },
                &ui,
            )
            .unwrap();
        let content = crate::resumes::DraftContent {
            sections: vec![crate::resumes::DraftSection {
                kind: crate::resumes::ResumeSection::Experience,
                items: vec![crate::resumes::DraftItem::new(crate::profile::ProfileItemKind::Experience, job.id.clone())],
            }],
            ..Default::default()
        };
        let input = crate::resumes::DraftInput { content, lang: None, ignored_suggestions: vec![] };
        let rev = store.create_resume_version(&app.id, input, &ui).unwrap();
        store.approve_revision(&rev.id, None, &ui).unwrap();

        store.write(|ctx| mark_activity_lines(ctx)).unwrap();

        assert_eq!(store.get_profile().unwrap().experiences[0].bullets, ["- Criei APIs"]);
        assert!(store.get_revision(&rev.id).unwrap().is_current());
        assert!(store.stale_sources(&rev.id).unwrap().is_empty());
    }
}
