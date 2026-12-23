//! Binds the Slint window to the ViewModel: callbacks become commands,
//! service calls run on the tokio runtime, and every change re-renders
//! the window from the ViewModel's views.

use crate::config::Config;
use crate::service::{HttpService, InProcessService, Mode, ServiceError, TimetableService};
use crate::texts::Lang;
use crate::viewmodel::{Busy, CellState, DesktopViewModel};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

slint::include_modules!();

/// State shared by the callbacks (all on the UI thread).
struct App {
    ui: slint::Weak<AppWindow>,
    vm: RefCell<DesktopViewModel>,
    service: RefCell<Option<Arc<dyn TimetableService>>>,
    config: Config,
    rt: tokio::runtime::Handle,
}

/// Opens the main window and runs until it is closed.
pub fn run(config: Config, rt: tokio::runtime::Handle) -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let app = Rc::new(App {
        ui: ui.as_weak(),
        vm: RefCell::new(DesktopViewModel::new(config.lang, config.mode)),
        service: RefCell::new(None),
        config,
        rt,
    });
    wire(&ui, &app);
    app.render();
    App::switch_mode(&app, app.config.mode);
    ui.run()
}

fn wire(ui: &AppWindow, app: &Rc<App>) {
    let a = app.clone();
    ui.on_solve(move || App::solve(&a));
    let a = app.clone();
    ui.on_import_excel(move || App::import(&a, None));
    let a = app.clone();
    ui.on_replace(move || {
        let data = a.vm.borrow_mut().take_pending_import();
        if let Some(data) = data {
            App::import(&a, Some(data));
        }
    });
    let a = app.clone();
    ui.on_export_pdf(move || a.export());
    let a = app.clone();
    ui.on_set_mode(move |standalone| {
        let mode = if standalone {
            Mode::Standalone
        } else {
            Mode::Connected
        };
        if a.vm.borrow().mode != mode {
            App::switch_mode(&a, mode);
        }
    });
    let a = app.clone();
    ui.on_select(move |key| {
        a.vm.borrow_mut().select(&key);
        a.render();
    });
    let a = app.clone();
    ui.on_set_lang(move |lang| {
        a.vm.borrow_mut()
            .set_lang(if lang == "ar" { Lang::Ar } else { Lang::Fr });
        a.render();
    });
    let a = app.clone();
    ui.on_dismiss(move || {
        a.vm.borrow_mut().dismiss();
        a.render();
    });
}

impl App {
    /// Runs `work` on the tokio runtime, then `done` on the UI thread.
    fn spawn<T: Send + 'static>(
        app: &Rc<Self>,
        work: impl Future<Output = T> + Send + 'static,
        done: impl FnOnce(&Rc<Self>, T) + 'static,
    ) {
        let handle = app.rt.spawn(work);
        let this = app.clone();
        let spawned = slint::spawn_local(async move {
            match handle.await {
                Ok(value) => done(&this, value),
                Err(e) => this
                    .vm
                    .borrow_mut()
                    .fail(ServiceError::Failed(e.to_string())),
            }
            this.render();
        });
        if let Err(e) = spawned {
            app.vm
                .borrow_mut()
                .fail(ServiceError::Failed(e.to_string()));
        }
    }

    fn service(&self) -> Option<Arc<dyn TimetableService>> {
        self.service.borrow().clone()
    }

    fn switch_mode(app: &Rc<Self>, mode: Mode) {
        {
            let mut vm = app.vm.borrow_mut();
            vm.mode = mode;
            vm.busy = Some(Busy::Load);
        }
        app.render();
        let config = app.config.clone();
        Self::spawn(
            app,
            async move {
                let service: Arc<dyn TimetableService> = match mode {
                    Mode::Standalone => Arc::new(
                        InProcessService::open(&config.database_url, config.backend()).await?,
                    ),
                    Mode::Connected => Arc::new(HttpService::new(
                        &config.server_url,
                        Duration::from_secs(config.server_timeout_s.max(1)),
                    )?),
                };
                let snapshot = service.snapshot().await;
                Ok::<_, ServiceError>((service, snapshot))
            },
            move |app, result| match result {
                Ok((service, snapshot)) => {
                    let mut vm = app.vm.borrow_mut();
                    vm.service_changed(service.mode(), service.location(), service.solver());
                    vm.loaded(snapshot);
                    *app.service.borrow_mut() = Some(service);
                }
                Err(e) => app.vm.borrow_mut().fail(e),
            },
        );
    }

    fn solve(app: &Rc<Self>) {
        let Some(service) = app.service() else { return };
        app.vm.borrow_mut().busy = Some(Busy::Solve);
        app.render();
        let limit = app.config.time_limit_s;
        Self::spawn(
            app,
            async move { service.solve(limit).await },
            |app, result| {
                let ok = result.is_ok();
                app.vm.borrow_mut().solved(result);
                if ok {
                    Self::reload_keeping_notice(app);
                }
            },
        );
    }

    /// Reloads after a write, keeping the message of the write.
    fn reload_keeping_notice(app: &Rc<Self>) {
        let notice = app.vm.borrow().notice.clone();
        let Some(service) = app.service() else { return };
        Self::spawn(
            app,
            async move { service.snapshot().await },
            move |app, snapshot| {
                let mut vm = app.vm.borrow_mut();
                vm.loaded(snapshot);
                if vm.notice.as_ref().is_none_or(|n| !n.error) {
                    vm.notice = notice;
                }
            },
        );
    }

    /// Picks a workbook (unless `data` is the import being confirmed), reads
    /// it with `edt-data`, then imports it.
    fn import(app: &Rc<Self>, confirmed: Option<edt_domain::SchoolData>) {
        let Some(service) = app.service() else { return };
        let replace = confirmed.is_some();
        let source: Result<edt_domain::SchoolData, std::path::PathBuf> = match confirmed {
            Some(data) => Ok(data),
            None => {
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("Excel", &["xlsx"])
                    .pick_file()
                else {
                    return;
                };
                Err(path)
            }
        };
        app.vm.borrow_mut().busy = Some(Busy::Import);
        app.render();
        let command = app.config.import_command.clone();
        Self::spawn(
            app,
            async move {
                let data = match source {
                    Ok(data) => data,
                    Err(path) => crate::import::read_workbook(&command, &path)
                        .await
                        .map_err(ServiceError::Failed)?,
                };
                let result = service.import_school(&data, replace).await;
                Ok::<_, ServiceError>((data, result))
            },
            |app, outcome| match outcome {
                Ok((data, result)) => {
                    let ok = result.is_ok();
                    app.vm.borrow_mut().imported(data, result);
                    if ok {
                        Self::reload_keeping_notice(app);
                    }
                }
                Err(e) => app.vm.borrow_mut().fail(e),
            },
        );
    }

    /// Writes the week shown as a PDF (always in French: Latin fonts only).
    fn export(&self) {
        let (week, footer) = {
            let vm = self.vm.borrow();
            if vm.placeholder().is_some() {
                return;
            }
            let week = vm.week_in(Lang::Fr);
            let footer = format!(
                "École Plus · Kenitra · emploi du temps 2026-2027 · {}",
                vm.version_label().unwrap_or("-")
            );
            (week, footer)
        };
        let name = week
            .title
            .split(" — ")
            .next()
            .unwrap_or("semaine")
            .replace(['.', ' ', '/', '\\', ':'], "-");
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(format!("edt-{}.pdf", name.trim_matches('-')))
            .save_file()
        else {
            return;
        };
        let result = std::fs::write(&path, crate::pdf::week_pdf(&week, &footer))
            .map(|()| path.display().to_string())
            .map_err(|e| format!("{}: {e}", path.display()));
        self.vm.borrow_mut().exported(result);
        self.render();
    }

    /// Copies the ViewModel's views into the window.
    fn render(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let vm = self.vm.borrow();
        let t = vm.t();
        let rtl = vm.lang.is_rtl();
        ui.set_texts(Texts {
            window_title: t.window_title.into(),
            import: t.import.into(),
            export: t.export.into(),
            standalone: t.standalone.into(),
            connected: t.connected.into(),
            last_solve: t.last_solve.into(),
            sync: t.sync.into(),
            replace: t.replace.into(),
            dismiss: t.dismiss.into(),
            school: t.school.into(),
        });
        ui.set_rtl(rtl);
        ui.set_lang_ar(rtl);
        ui.set_standalone(vm.mode == Mode::Standalone);
        ui.set_busy(vm.busy.is_some());
        ui.set_solve_label(vm.solve_label().into());

        let sections: Vec<SidebarSection> = vm
            .sidebar()
            .into_iter()
            .map(|s| SidebarSection {
                title: s.title.into(),
                items: model(
                    s.items
                        .into_iter()
                        .map(|i| SidebarItem {
                            key: i.key.into(),
                            label: i.label.into(),
                            selected: i.selected,
                        })
                        .collect(),
                ),
            })
            .collect();
        ui.set_sidebar(model(sections));

        let week = vm.week();
        // Arabic reads the week from right to left: Monday on the right.
        fn order<T>(rtl: bool, mut v: Vec<T>) -> Vec<T> {
            if rtl {
                v.reverse();
            }
            v
        }
        ui.set_week_title(week.title.into());
        ui.set_week_summary(week.summary.into());
        ui.set_days(model(
            order(rtl, week.days)
                .into_iter()
                .map(SharedString::from)
                .collect(),
        ));
        let rows: Vec<GridRow> = week
            .rows
            .into_iter()
            .zip(week.times)
            .map(|(cells, time)| GridRow {
                time: time.into(),
                cells: model(
                    order(rtl, cells)
                        .into_iter()
                        .map(|c| GridCell {
                            text: c.text.into(),
                            state: match c.state {
                                CellState::Free => 0,
                                CellState::Busy => 1,
                                CellState::Closed => 2,
                            },
                        })
                        .collect(),
                ),
            })
            .collect();
        ui.set_rows(model(rows));
        ui.set_placeholder(vm.placeholder().unwrap_or_default().into());

        let panel = vm.solve_panel();
        ui.set_has_solve(panel.is_some());
        ui.set_violations_label(vm.lang.hard_constraints().into());
        if let Some(p) = panel {
            ui.set_solve_ok(p.ok);
            ui.set_violations(p.violations.into());
            ui.set_solve_lines(model(p.lines.into_iter().map(SharedString::from).collect()));
        } else {
            ui.set_solve_lines(model(Vec::new()));
        }
        ui.set_sync_text(vm.sync_text().into());
        ui.set_status(model(
            vm.status().into_iter().map(SharedString::from).collect(),
        ));
        match &vm.notice {
            Some(n) => {
                ui.set_notice(n.text.clone().into());
                ui.set_notice_error(n.error);
                ui.set_can_replace(n.can_replace);
            }
            None => {
                ui.set_notice(SharedString::new());
                ui.set_can_replace(false);
            }
        }
    }
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}
