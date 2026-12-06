//! Início (04-inicio.md): focus cards, charts and quick add, from `Store::home_summary`.

use std::rc::Rc;

use apply_nook_core::dashboard::WeekActivity;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::charts;
use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::screens::applications::{app_status, create_application, CreateInput, CreateResult};
use crate::{AppWindow, HomeState, LineSeries, PieSlice};

pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let home = app.global::<HomeState>();
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        home.on_quick_add(move || {
            if let Some(app) = weak.upgrade() {
                quick_add(&app, &ctx, false);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        home.on_create_anyway(move || {
            if let Some(app) = weak.upgrade() {
                quick_add(&app, &ctx, true);
            }
        });
    }
    {
        let weak = app.as_weak();
        home.on_dismiss_done(move || {
            if let Some(app) = weak.upgrade() {
                let home = app.global::<HomeState>();
                home.set_qa_done_text("".into());
                home.set_qa_done_id("".into());
            }
        });
    }
}

/// "Adicionar candidatura" (and "Criar mesmo assim" with `force`).
fn quick_add(app: &AppWindow, ctx: &Rc<AppCtx>, force: bool) {
    let home = app.global::<HomeState>();
    let input = CreateInput {
        title: home.get_qa_role().into(),
        company: home.get_qa_company().into(),
        url: String::new(),
        description: String::new(),
        already_sent: home.get_qa_sent(),
    };
    home.set_qa_role_error("".into());
    home.set_qa_company_error("".into());
    home.set_qa_error("".into());
    home.set_dup_open(false);
    match create_application(ctx, input, force) {
        CreateResult::Created(id, text) => {
            home.set_qa_role("".into());
            home.set_qa_company("".into());
            home.set_qa_sent(false);
            home.set_qa_done_text(text.into());
            home.set_qa_done_id(id.into());
            crate::app::refresh_current(app, ctx);
        }
        CreateResult::Invalid(t, c) => {
            home.set_qa_role_error(t.into());
            home.set_qa_company_error(c.into());
        }
        CreateResult::Duplicates(items) => {
            home.set_dup_items(ModelRc::new(VecModel::from(items)));
            home.set_dup_open(true);
        }
        CreateResult::Failed(msg) => home.set_qa_error(msg.into()),
    }
}

fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(v.into_iter().map(SharedString::from).collect::<Vec<_>>()))
}

/// Series of the activity chart, in legend order: created, PDFs generated, steps + feedback.
fn activity_series(weeks: &[WeekActivity]) -> [Vec<i32>; 3] {
    [
        weeks.iter().map(|w| w.applications_created as i32).collect(),
        weeks.iter().map(|w| w.pdfs_generated as i32).collect(),
        weeks.iter().map(|w| w.steps_and_feedback as i32).collect(),
    ]
}

pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let home = app.global::<HomeState>();
    let lang = ctx.lang();
    let today = ctx.today();
    home.set_date_line(i18n::long_date(today, lang).into());
    let Ok(summary) = ctx.store.home_summary() else { return };

    let f = summary.focus;
    let counts = vec![f.overdue as i32, f.today as i32, f.next7 as i32, f.to_document as i32];
    home.set_counts(ModelRc::new(VecModel::from(counts)));

    // Pie: active applications by status (Saved … Offer).
    let by_status: Vec<i32> = summary.status_counts.iter().map(|(_, n)| *n as i32).collect();
    let angles = charts::pie_angles(&by_status);
    let pcts = charts::percentages(&by_status);
    let slices: Vec<PieSlice> = summary
        .status_counts
        .iter()
        .enumerate()
        .map(|(i, (s, n))| PieSlice {
            label: i18n::status_label(app_status(*s), lang).into(),
            count: *n as i32,
            pct: format!("{}%", pcts[i]).into(),
            start: angles[i].0,
            sweep: angles[i].1,
        })
        .collect();
    let total = summary.total_active as i32;
    let summary_text = slices
        .iter()
        .map(|s| format!("{}: {} ({})", s.label, s.count, s.pct))
        .chain(std::iter::once(format!("Total: {total}")))
        .collect::<Vec<_>>()
        .join(", ");
    home.set_pie_summary(summary_text.into());
    home.set_slices(ModelRc::new(VecModel::from(slices)));
    home.set_pie_total(total);

    set_activity(&home, &summary.activity, summary.weeks_with_activity, today, lang);
}

/// Weekly activity: last 8 weeks (Monday start), oldest first.
fn set_activity(home: &HomeState<'_>, weeks: &[WeekActivity], active: usize, today: chrono::NaiveDate, lang: Lang) {
    let labels: Vec<String> = weeks.iter().map(|w| i18n::short_date(w.week_start, today, lang)).collect();
    let tips: Vec<String> = labels.iter().map(|l| format!("{} {l}", lang.pick("Semana de", "Week of"))).collect();
    let names = [
        lang.pick("Candidaturas cadastradas", "Applications added"),
        lang.pick("Currículos gerados", "Resumes generated"),
        lang.pick("Etapas e retornos registrados", "Steps and replies logged"),
    ];
    let values = activity_series(weeks);
    let y_max = values.iter().flatten().copied().max().unwrap_or(1).max(1);
    let activity = labels
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let vals = names.iter().zip(values.iter()).map(|(n, s)| format!("{n} {}", s[i])).collect::<Vec<_>>().join(", ");
            format!("{l}: {vals}")
        })
        .collect::<Vec<_>>()
        .join("; ");
    let series: Vec<LineSeries> = values
        .into_iter()
        .zip(names)
        .map(|(v, name)| LineSeries { label: name.into(), values: ModelRc::new(VecModel::from(v)) })
        .collect();
    home.set_activity_summary(activity.into());
    home.set_series(ModelRc::new(VecModel::from(series)));
    home.set_week_labels(strings(labels));
    home.set_week_tooltips(strings(tips));
    home.set_y_max(y_max);
    home.set_active_weeks(active as i32);
}
