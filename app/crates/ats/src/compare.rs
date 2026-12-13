//! Classification of each requirement against the text extracted from the PDF.

use crate::duration::{has_period, month_index, skill_years, MonthIndex};
use crate::mentions::Matcher;
use crate::vocab::canonical_key;
use crate::{ActionCode, Classification, CompareInput, Condition, Finding, Lang, Mention, ReasonCode, ReqKind, Requirement};

/// State of a condition in the extracted text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Covered,
    Partial,
    /// Not evidenced, but a lost fragment could hold the evidence.
    Lost,
    Missing,
    Unsupported,
}

/// Evidence gathered once per comparison.
struct Context<'a> {
    input: &'a CompareInput<'a>,
    mentions: Vec<Mention>,
    lost_skills: Vec<String>,
    lost_period: bool,
    today: MonthIndex,
}

impl Context<'_> {
    fn positive(&self, skill: &str) -> Vec<&Mention> {
        self.mentions.iter().filter(|m| m.skill == skill && !m.negated).collect()
    }

    fn negated(&self, skill: &str) -> bool {
        self.mentions.iter().any(|m| m.skill == skill && m.negated)
    }

    fn is_lost(&self, skill: &str) -> bool {
        self.lost_skills.iter().any(|s| s == skill)
    }

    fn in_profile(&self, skill: &str) -> bool {
        let key = canonical_key(skill, self.input.vocab);
        self.input.profile_skills.iter().any(|p| canonical_key(p, self.input.vocab) == key)
    }

    fn leaf(&self, skill: &str) -> State {
        if !self.positive(skill).is_empty() {
            State::Covered
        } else if self.is_lost(skill) {
            State::Lost
        } else {
            State::Missing
        }
    }

    fn eval(&self, c: &Condition) -> State {
        match c {
            Condition::Skill(s) => self.leaf(s),
            Condition::Unsupported(_) => State::Unsupported,
            Condition::Any(children) => {
                let states: Vec<State> = children.iter().map(|c| self.eval(c)).collect();
                if states.contains(&State::Covered) {
                    State::Covered
                } else if states.contains(&State::Unsupported) {
                    State::Unsupported
                } else if states.contains(&State::Lost) {
                    State::Lost
                } else if states.contains(&State::Partial) {
                    State::Partial
                } else {
                    State::Missing
                }
            }
            Condition::All(children) => {
                let states: Vec<State> = children.iter().map(|c| self.eval(c)).collect();
                if states.iter().all(|s| *s == State::Covered) {
                    State::Covered
                } else if states.contains(&State::Unsupported) {
                    State::Unsupported
                } else if states.contains(&State::Lost) {
                    State::Lost
                } else if states.iter().any(|s| matches!(s, State::Covered | State::Partial)) {
                    State::Partial
                } else {
                    State::Missing
                }
            }
        }
    }

    /// The skills that only the skills list supports, when the described ones do not
    /// satisfy the condition on their own.
    fn listed_only(&self, c: &Condition, covered: &[String]) -> Option<Vec<String>> {
        let described = self.input.described_skills?;
        let keys: Vec<String> = described.iter().map(|s| canonical_key(s, self.input.vocab)).collect();
        let is_described = |s: &str| keys.contains(&canonical_key(s, self.input.vocab));
        fn met(c: &Condition, has: &dyn Fn(&str) -> bool) -> bool {
            match c {
                Condition::Skill(s) => has(s),
                Condition::All(v) => v.iter().all(|c| met(c, has)),
                Condition::Any(v) => v.iter().any(|c| met(c, has)),
                Condition::Unsupported(_) => false,
            }
        }
        if met(c, &is_described) {
            return None;
        }
        Some(covered.iter().filter(|s| !is_described(s)).cloned().collect())
    }

    /// Skills whose evidence satisfies the condition (the covered alternative of an `Any`).
    fn covered_skills(&self, c: &Condition) -> Vec<String> {
        match c {
            Condition::Skill(s) if self.leaf(s) == State::Covered => vec![s.clone()],
            Condition::Skill(_) | Condition::Unsupported(_) => Vec::new(),
            Condition::All(v) | Condition::Any(v) => v.iter().flat_map(|c| self.covered_skills(c)).collect(),
        }
    }

    /// Leaves without positive evidence.
    fn missing_skills(&self, c: &Condition) -> Vec<String> {
        match c {
            Condition::Skill(s) if self.leaf(s) != State::Covered => vec![s.clone()],
            Condition::Skill(_) | Condition::Unsupported(_) => Vec::new(),
            Condition::Any(_) if self.eval(c) == State::Covered => Vec::new(),
            Condition::All(v) | Condition::Any(v) => v.iter().flat_map(|c| self.missing_skills(c)).collect(),
        }
    }

    fn evidence(&self, skills: &[String]) -> Vec<String> {
        let text = self.input.pdf_text;
        let mut out: Vec<String> = Vec::new();
        for skill in skills {
            if let Some(m) = self.positive(skill).first() {
                let line = line_around(text, m.start, m.end).trim_start_matches(['•', ' ']).to_string();
                if !out.contains(&line) {
                    out.push(line);
                }
            }
        }
        out
    }
}

/// The trimmed line containing a byte range, shortened around it when long.
fn line_around(text: &str, start: usize, end: usize) -> String {
    const MAX: usize = 160;
    let ls = text[..start].rfind('\n').map_or(0, |i| i + 1);
    let le = text[end..].find('\n').map_or(text.len(), |i| end + i);
    let line = text[ls..le].trim();
    if line.chars().count() <= MAX {
        return line.to_string();
    }
    let rel = text[ls..start].chars().count();
    let from = rel.saturating_sub(MAX / 2);
    let cut: String = text[ls..le].chars().skip(from).take(MAX).collect();
    format!("…{}…", cut.trim())
}

/// Today's month from the system clock (UTC), for open ranges ("atual", "present").
fn current_month() -> MonthIndex {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (y, m) = civil_from_days((secs / 86_400) as i64);
    month_index(y, m)
}

/// Converts days since 1970-01-01 into (year, month) (proleptic Gregorian).
fn civil_from_days(z: i64) -> (i32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y as i32, m as u32)
}

/// Compares the requirements with the text extracted from the PDF.
///
/// One finding per requirement, no overall score. Open ranges ("atual",
/// "present") end in the current month of the system clock; use
/// [`compare_at`] for a fixed reference month.
pub fn compare(input: &CompareInput) -> Vec<Finding> {
    compare_with_today(input, current_month())
}

/// Same as [`compare`] with an explicit reference month for open ranges.
pub fn compare_at(input: &CompareInput, year: i32, month: u32) -> Vec<Finding> {
    compare_with_today(input, month_index(year, month))
}

fn compare_with_today(input: &CompareInput, today: MonthIndex) -> Vec<Finding> {
    let matcher = Matcher::new(input.vocab);
    let lost_skills = input
        .lost_fragments
        .iter()
        .flat_map(|f| matcher.mentions(f, input.lang))
        .filter(|m| !m.negated)
        .map(|m| m.skill)
        .collect();
    let ctx = Context {
        input,
        mentions: matcher.mentions(input.pdf_text, input.lang),
        lost_skills,
        lost_period: input.lost_fragments.iter().any(|f| has_period(f, today)),
        today,
    };
    input.requirements.iter().map(|r| classify(&ctx, r)).collect()
}

fn finding(req: &Requirement, classification: Classification) -> Finding {
    Finding {
        requirement: req.clone(),
        classification,
        evidence: Vec::new(),
        missing: Vec::new(),
        reason: None,
        action: ActionCode::None,
        action_args: Vec::new(),
    }
}

fn classify(ctx: &Context, req: &Requirement) -> Finding {
    let state = ctx.eval(&req.condition);
    let covered = ctx.covered_skills(&req.condition);
    let missing = ctx.missing_skills(&req.condition);
    let mut f = match state {
        State::Unsupported => {
            let mut f = finding(req, Classification::NeedsReview);
            f.reason = Some(ReasonCode::OutsideRules);
            f.action = ActionCode::ReviewManually;
            f
        }
        State::Lost => {
            let mut f = finding(req, Classification::NeedsReview);
            f.reason = Some(ReasonCode::ExtractionIncomplete);
            f.action = ActionCode::FixExtraction;
            f.missing = missing.clone();
            f
        }
        State::Missing => missing_finding(ctx, req, &missing),
        State::Partial => {
            let mut f = finding(req, Classification::Partial);
            f.missing = missing.clone();
            suggest_from_profile(ctx, &mut f, &missing);
            if f.action == ActionCode::None {
                f.action = ActionCode::ConfirmInProfile;
                f.action_args = missing.clone();
            }
            f
        }
        State::Covered => match ctx.listed_only(&req.condition, &covered) {
            Some(listed) => {
                let mut f = finding(req, Classification::Partial);
                f.reason = Some(ReasonCode::ListedOnly);
                f.action = ActionCode::DescribeInItem;
                f.action_args = listed.clone();
                f.missing = listed;
                f
            }
            None => finding(req, Classification::Covered),
        },
    };
    f.evidence = ctx.evidence(&covered);
    if matches!(state, State::Covered | State::Partial) {
        if let Some(min) = req.min_years {
            apply_duration(ctx, &mut f, &covered, min, &req.condition);
        }
    }
    if req.kind == ReqKind::SuggestedDependency {
        adjust_dependency(ctx, &mut f, &missing);
    }
    f
}

fn missing_finding(ctx: &Context, req: &Requirement, missing: &[String]) -> Finding {
    let mut f = finding(req, Classification::Missing);
    f.missing = missing.to_vec();
    if !missing.is_empty() && missing.iter().all(|s| ctx.negated(s)) {
        f.reason = Some(ReasonCode::Negated);
    }
    suggest_from_profile(ctx, &mut f, missing);
    if f.action == ActionCode::None && f.reason != Some(ReasonCode::Negated) {
        f.action = ActionCode::ConfirmInProfile;
        f.action_args = missing.to_vec();
    }
    f
}

fn suggest_from_profile(ctx: &Context, f: &mut Finding, missing: &[String]) {
    let in_profile: Vec<String> = missing.iter().filter(|s| ctx.in_profile(s)).cloned().collect();
    if !in_profile.is_empty() {
        f.action = ActionCode::AddFromProfile;
        f.action_args = in_profile;
    }
}

/// Applies a minimum duration to a covered (or partial) condition.
fn apply_duration(ctx: &Context, f: &mut Finding, covered: &[String], min: f32, condition: &Condition) {
    let years: Vec<(String, Option<f32>)> = covered
        .iter()
        .map(|s| (s.clone(), skill_years(ctx.input.pdf_text, &ctx.positive(s), ctx.today)))
        .collect();
    let enough = |y: &Option<f32>| y.is_some_and(|y| y + 1e-3 >= min);
    let satisfied = match condition {
        Condition::Any(_) => years.iter().any(|(_, y)| enough(y)),
        _ => !years.is_empty() && years.iter().all(|(_, y)| enough(y)),
    };
    if satisfied {
        return;
    }
    if ctx.lost_period {
        set_review(f, ReasonCode::ExtractionIncomplete, ActionCode::FixExtraction);
    } else if years.iter().any(|(_, y)| y.is_none()) {
        set_review(f, ReasonCode::DurationUndetermined, ActionCode::ReviewManually);
    } else {
        f.classification = Classification::Partial;
        f.reason = Some(ReasonCode::InsufficientDuration);
        let short: Vec<String> = years
            .iter()
            .filter(|(_, y)| !enough(y))
            .map(|(s, y)| duration_gap(ctx.input.lang, s, y.unwrap_or(0.0), min))
            .collect();
        f.missing.extend(short);
        if f.action == ActionCode::None {
            let in_profile: Vec<String> = covered.iter().filter(|s| ctx.in_profile(s)).cloned().collect();
            f.action = if in_profile.is_empty() { ActionCode::ReviewManually } else { ActionCode::AddFromProfile };
            f.action_args = in_profile;
        }
    }
}

fn set_review(f: &mut Finding, reason: ReasonCode, action: ActionCode) {
    f.classification = Classification::NeedsReview;
    f.reason = Some(reason);
    f.action = action;
}

/// "Java: 2 de 3 anos" / "Java: 2 of 3 years" (quoted in the resume language).
fn duration_gap(lang: Lang, skill: &str, have: f32, min: f32) -> String {
    let fmt = |v: f32| {
        let r = (v * 10.0).round() / 10.0;
        if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r:.1}") }
    };
    match lang {
        Lang::PtBr => format!("{skill}: {} de {} anos", fmt(have), fmt(min)),
        Lang::EnUs => format!("{skill}: {} of {} years", fmt(have), fmt(min)),
    }
}

/// A suggested dependency without evidence is a point to confirm, unless the
/// profile already confirms it (then it is a fact to add to the resume).
fn adjust_dependency(ctx: &Context, f: &mut Finding, missing: &[String]) {
    if f.classification != Classification::Missing {
        return;
    }
    if missing.iter().all(|s| ctx.in_profile(s)) {
        return;
    }
    f.classification = Classification::NeedsReview;
    f.action = ActionCode::ConfirmDependency;
    f.action_args = missing.to_vec();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1));
        assert_eq!(civil_from_days(20_792), (2026, 12));
    }
}
