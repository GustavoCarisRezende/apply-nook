//! Arquivadas (13-arquivadas.md): archived applications with search, Recuperar and
//! Excluir (confirmation dialog), from `Store::list_archived`.

use std::cell::RefCell;
use std::rc::Rc;

use apply_nook_core::dashboard::ArchivedRow as CoreRow;
use apply_nook_core::{ApplicationStatus, Origin};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::ctx::AppCtx;
use crate::i18n::{self, Lang};
use crate::screens::applications::{app_status, company_line, error_text, place_text, resume_texts};
use crate::{AppWindow, ArchivedRow, ArchivedState};

thread_local! {
    /// Application waiting for the delete confirmation.
    static PENDING_DELETE: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn bind(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ArchivedState>();
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_search_changed(move || {
            if let Some(app) = weak.upgrade() {
                refresh(&app, &ctx);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_restore(move |id| {
            if let Some(app) = weak.upgrade() {
                restore(&app, &ctx, &id);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_ask_delete(move |id| {
            if let Some(app) = weak.upgrade() {
                ask_delete(&app, &ctx, &id);
            }
        });
    }
    {
        let weak = app.as_weak();
        let ctx = ctx.clone();
        st.on_confirm_delete(move || {
            if let Some(app) = weak.upgrade() {
                confirm_delete(&app, &ctx);
            }
        });
    }
}

/// Opening the page: empty search, no leftover confirmation.
pub fn enter(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ArchivedState>();
    st.set_query("".into());
    st.set_toast_text("".into());
    st.set_delete_open(false);
    refresh(app, ctx);
}

/// "Casa Norte · Desenvolvedor Front-end Pleno" (canvas wording of messages and labels).
fn label(company: &str, title: &str) -> String {
    format!("{company} · {title}")
}

fn find(ctx: &AppCtx, id: &str) -> Option<CoreRow> {
    ctx.store.list_archived("").ok()?.into_iter().find(|r| r.id == id)
}

fn restore(app: &AppWindow, ctx: &Rc<AppCtx>, id: &str) {
    let lang = ctx.lang();
    let st = app.global::<ArchivedState>();
    match ctx.store.unarchive_application(id, &Origin::Ui) {
        Ok(a) => {
            let status = i18n::status_label(app_status(a.status), lang);
            let text = match lang {
                Lang::PtBr => format!("{} voltou para Candidaturas, na situação {status}.", label(&a.company, &a.title)),
                Lang::EnUs => format!("{} is back in Applications, with status {status}.", label(&a.company, &a.title)),
            };
            st.set_toast_text(text.into());
            st.set_toast_restore(true);
            st.set_toast_tab(if a.status == ApplicationStatus::Closed { 6 } else { 0 });
        }
        Err(e) => {
            st.set_toast_text(error_text(&e, lang).into());
            st.set_toast_restore(false);
        }
    }
    crate::app::refresh_current(app, ctx);
}

fn ask_delete(app: &AppWindow, ctx: &Rc<AppCtx>, id: &str) {
    let Some(row) = find(ctx, id) else {
        crate::app::refresh_current(app, ctx);
        return;
    };
    let st = app.global::<ArchivedState>();
    st.set_delete_name(label(&row.company, &row.title).into());
    st.set_delete_generating(row.open_generation);
    PENDING_DELETE.with(|p| *p.borrow_mut() = Some(row.id));
    st.set_delete_open(true);
}

fn confirm_delete(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let lang = ctx.lang();
    let st = app.global::<ArchivedState>();
    st.set_delete_open(false);
    let Some(id) = PENDING_DELETE.with(|p| p.borrow_mut().take()) else { return };
    let name = st.get_delete_name().to_string();
    let text = match ctx.store.delete_application(&id) {
        Ok(out) => {
            let mut t = match lang {
                Lang::PtBr => format!("{name} foi excluída."),
                Lang::EnUs => format!("{name} was deleted."),
            };
            match (out.cancelled_jobs, lang) {
                (0, _) => {}
                (1, _) => t.push_str(lang.pick(" 1 geração de PDF foi cancelada.", " 1 PDF generation was cancelled.")),
                (n, Lang::PtBr) => t.push_str(&format!(" {n} gerações de PDF foram canceladas.")),
                (n, Lang::EnUs) => t.push_str(&format!(" {n} PDF generations were cancelled.")),
            }
            t
        }
        Err(e) => error_text(&e, lang),
    };
    st.set_toast_text(text.into());
    st.set_toast_restore(false);
    crate::app::refresh_current(app, ctx);
}

/// "1 candidatura arquivada" / "3 candidaturas arquivadas".
fn count_text(n: usize, lang: Lang) -> String {
    match (n, lang) {
        (1, _) => lang.pick("1 candidatura arquivada", "1 archived application").into(),
        (n, Lang::PtBr) => format!("{n} candidaturas arquivadas"),
        (n, Lang::EnUs) => format!("{n} archived applications"),
    }
}

fn empty_text(total: usize, query: &str, lang: Lang) -> String {
    if total == 0 {
        return lang.pick("Nenhuma candidatura arquivada.", "No archived applications.").into();
    }
    match lang {
        Lang::PtBr => format!("Nenhuma candidatura arquivada corresponde a \"{}\".", query.trim()),
        Lang::EnUs => format!("No archived application matches \"{}\".", query.trim()),
    }
}

pub fn refresh(app: &AppWindow, ctx: &Rc<AppCtx>) {
    let st = app.global::<ArchivedState>();
    let lang = ctx.lang();
    let today = ctx.today();
    let query = st.get_query().to_string();
    let (Ok(all), Ok(rows)) = (ctx.store.list_archived(""), ctx.store.list_archived(&query)) else { return };
    let model: Vec<ArchivedRow> = rows
        .iter()
        .map(|r| {
            let (cv, mut note) = resume_texts(&r.resume, today, lang);
            if r.open_generation {
                note = lang
                    .pick(
                        "Geração de PDF em andamento. O resultado vai para o histórico.",
                        "PDF generation in progress. The result goes to the history.",
                    )
                    .into();
            }
            ArchivedRow {
                id: r.id.clone().into(),
                label: label(&r.company, &r.title).into(),
                role: r.title.clone().into(),
                company: company_line(&r.company, &place_text(r.work_mode, r.location.as_deref(), lang)).into(),
                status: app_status(r.status),
                done: r.progress.done as i32,
                total: r.progress.total as i32,
                cv: cv.into(),
                cv_note: note.into(),
                archived: i18n::short_date(ctx.store.clock().local_date(r.archived_at), today, lang).into(),
                generating: r.open_generation,
            }
        })
        .collect();
    st.set_count_text(count_text(all.len(), lang).into());
    st.set_empty_text(empty_text(all.len(), &query, lang).into());
    st.set_rows(ModelRc::new(VecModel::from(model)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts() {
        assert_eq!(count_text(1, Lang::PtBr), "1 candidatura arquivada");
        assert_eq!(count_text(3, Lang::EnUs), "3 archived applications");
        assert_eq!(empty_text(0, "x", Lang::PtBr), "Nenhuma candidatura arquivada.");
        assert_eq!(empty_text(2, " rust ", Lang::PtBr), "Nenhuma candidatura arquivada corresponde a \"rust\".");
    }
}
