//! Resume builder helpers: preview by selection and pilot suggestions.

use crate::vocab::{builtin_vocab, canonical_key};
use crate::{Condition, ItemSkills, Requirement, SelectionStatus, SkillVocab, Suggestion};

fn keys(skills: &[String], vocab: &[SkillVocab]) -> Vec<String> {
    skills.iter().map(|s| canonical_key(s, vocab)).collect()
}

/// Whether a condition is satisfied by a set of skill keys.
fn satisfied(c: &Condition, have: &[String], vocab: &[SkillVocab]) -> bool {
    match c {
        Condition::Skill(s) => have.contains(&canonical_key(s, vocab)),
        Condition::All(v) => v.iter().all(|c| satisfied(c, have, vocab)),
        Condition::Any(v) => v.iter().any(|c| satisfied(c, have, vocab)),
        Condition::Unsupported(_) => false,
    }
}

fn leaves(c: &Condition) -> Vec<&str> {
    match c {
        Condition::Skill(s) => vec![s.as_str()],
        Condition::All(v) | Condition::Any(v) => v.iter().flat_map(leaves).collect(),
        Condition::Unsupported(_) => Vec::new(),
    }
}

fn has_unsupported(c: &Condition) -> bool {
    match c {
        Condition::Unsupported(_) => true,
        Condition::All(v) | Condition::Any(v) => v.iter().any(has_unsupported),
        Condition::Skill(_) => false,
    }
}

/// Status of a requirement against the current resume selection (preview,
/// not the PDF analysis): `InSelection` when the selected skills satisfy the
/// condition, `Partial` when only part of it is selected, `OutOfSelection`
/// when the profile has the evidence but nothing selected shows it,
/// `NoEvidence` when the profile does not support it and `ReviewYourself` for
/// conditions outside the rules. Names are compared through the built-in
/// aliases, ignoring case and accents.
pub fn selection_status(req: &Requirement, selected_skills: &[String], profile_skills: &[String]) -> SelectionStatus {
    if has_unsupported(&req.condition) {
        return SelectionStatus::ReviewYourself;
    }
    let vocab = builtin_vocab();
    let selected = keys(selected_skills, &vocab);
    if satisfied(&req.condition, &selected, &vocab) {
        return SelectionStatus::InSelection;
    }
    let leaves = leaves(&req.condition);
    if leaves.iter().any(|s| selected.contains(&canonical_key(s, &vocab))) {
        return SelectionStatus::Partial;
    }
    let profile = keys(profile_skills, &vocab);
    if leaves.iter().any(|s| profile.contains(&canonical_key(s, &vocab))) {
        SelectionStatus::OutOfSelection
    } else {
        SelectionStatus::NoEvidence
    }
}

/// Pilot suggestions: profile items linked to at least `min_shared` of the
/// job's skills, most shared first (stable). `matched` lists the shared job
/// skills, in the job's order, for the "why" text.
pub fn suggest_items(job_skills: &[String], items: &[ItemSkills], min_shared: usize) -> Vec<Suggestion> {
    let vocab = builtin_vocab();
    let mut out: Vec<Suggestion> = items
        .iter()
        .filter_map(|item| {
            let item_keys = keys(&item.skills, &vocab);
            let mut matched: Vec<String> = Vec::new();
            for skill in job_skills {
                let key = canonical_key(skill, &vocab);
                if item_keys.contains(&key) && !matched.iter().any(|m| canonical_key(m, &vocab) == key) {
                    matched.push(skill.clone());
                }
            }
            (matched.len() >= min_shared.max(1)).then(|| Suggestion { item_id: item.item_id.clone(), matched })
        })
        .collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.matched.len()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReqKind;

    fn req(c: Condition) -> Requirement {
        Requirement { id: 1, kind: ReqKind::Required, excerpt: String::new(), condition: c, min_years: None }
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn statuses() {
        let and = req(Condition::All(vec![Condition::Skill("Java".into()), Condition::Skill("SQL".into())]));
        assert_eq!(selection_status(&and, &s(&["java", "SQL"]), &[]), SelectionStatus::InSelection);
        assert_eq!(selection_status(&and, &s(&["Java"]), &s(&["SQL"])), SelectionStatus::Partial);
        assert_eq!(selection_status(&and, &[], &s(&["SQL"])), SelectionStatus::OutOfSelection);
        assert_eq!(selection_status(&and, &[], &s(&["Go"])), SelectionStatus::NoEvidence);
        let or = req(Condition::Any(vec![Condition::Skill("Java".into()), Condition::Skill("Kotlin".into())]));
        assert_eq!(selection_status(&or, &s(&["Kotlin"]), &[]), SelectionStatus::InSelection);
        let alias = req(Condition::Skill("PostgreSQL".into()));
        assert_eq!(selection_status(&alias, &s(&["Postgres"]), &[]), SelectionStatus::InSelection);
        let other = req(Condition::Unsupported("Experiência com produtos financeiros".into()));
        assert_eq!(selection_status(&other, &[], &[]), SelectionStatus::ReviewYourself);
    }

    #[test]
    fn suggestions_need_two_shared_skills() {
        let items = vec![
            ItemSkills { item_id: "p1".into(), skills: s(&["Spring Boot"]) },
            ItemSkills { item_id: "p2".into(), skills: s(&["Spring Boot", "Postgres", "Docker"]) },
            ItemSkills { item_id: "p3".into(), skills: s(&["Spring Boot", "Postgres", "Kafka"]) },
        ];
        let got = suggest_items(&s(&["Spring Boot", "PostgreSQL", "Kafka"]), &items, 2);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].item_id, "p3");
        assert_eq!(got[0].matched, s(&["Spring Boot", "PostgreSQL", "Kafka"]));
        assert_eq!(got[1].matched, s(&["Spring Boot", "PostgreSQL"]));
    }
}
