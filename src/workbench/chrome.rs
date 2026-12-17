//! Title bar with menus and command center, activity bar, status bar, dialogs and
//! notification toasts (VS Code `parts/titlebar`, `activitybar`, `statusbar`, `notifications`).

use super::icons::{self, Icon};
use super::style;
use super::{Action, Dialog, Severity, View, Workbench};
use eframe::egui::{self, pos2, vec2, Align2, FontId, Rect, RichText, Sense, Stroke};
use std::time::Duration;

fn run(wb: &mut Workbench, ui: &mut egui::Ui, label: &str, cmd: &str) {
    let key = wb.keybindings.label_for(cmd).unwrap_or_default();
    let resp = ui.add(egui::Button::new(label).shortcut_text(key).frame(false).min_size(vec2(240.0, 22.0)));
    if resp.clicked() {
        wb.actions.push(Action::Run(cmd.into(), None));
        ui.close_menu();
    }
}

pub fn title_bar(wb: &mut Workbench, ctx: &egui::Context) {
    let pal = wb.pal.clone();
    egui::TopBottomPanel::top("titlebar").exact_height(style::TITLEBAR_HEIGHT).frame(egui::Frame::NONE.fill(pal.title_bg)).show_separator_line(false).show(
        ctx,
        |ui| {
            let r = ui.max_rect();
            ui.horizontal_centered(|ui| {
                ui.add_space(8.0);
                paint_mark(ui.painter(), Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(18.0, 18.0)));
                ui.add_space(26.0);
                ui.style_mut().visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                ui.menu_button("Arquivo", |ui| {
                    run(wb, ui, "Novo arquivo de texto", "workbench.action.files.newUntitledFile");
                    ui.separator();
                    run(wb, ui, "Abrir arquivo...", "workbench.action.files.openFile");
                    run(wb, ui, "Abrir pasta...", "workbench.action.files.openFolder");
                    run(wb, ui, "Fechar pasta", "workbench.action.closeFolder");
                    ui.separator();
                    run(wb, ui, "Salvar", "workbench.action.files.save");
                    run(wb, ui, "Salvar como...", "workbench.action.files.saveAs");
                    run(wb, ui, "Salvar todos", "workbench.action.files.saveAll");
                    ui.separator();
                    run(wb, ui, "Configurações", "workbench.action.openSettings");
                    run(wb, ui, "Atalhos de teclado", "workbench.action.openGlobalKeybindings");
                    run(wb, ui, "Tema de cor", "workbench.action.selectTheme");
                    ui.separator();
                    run(wb, ui, "Voltar à versão salva", "workbench.action.files.revert");
                    run(wb, ui, "Fechar editor", "workbench.action.closeActiveEditor");
                    ui.separator();
                    run(wb, ui, "Sair", "workbench.action.quit");
                });
                ui.menu_button("Editar", |ui| {
                    run(wb, ui, "Desfazer", "undo");
                    run(wb, ui, "Refazer", "redo");
                    ui.separator();
                    run(wb, ui, "Localizar", "actions.find");
                    run(wb, ui, "Substituir", "editor.action.startFindReplaceAction");
                    run(wb, ui, "Localizar nos arquivos", "workbench.view.search");
                    ui.separator();
                    run(wb, ui, "Comentar linha", "editor.action.commentLine");
                });
                ui.menu_button("Seleção", |ui| {
                    run(wb, ui, "Selecionar tudo", "editor.action.selectAll");
                    run(wb, ui, "Expandir seleção da linha", "expandLineSelection");
                    ui.separator();
                    run(wb, ui, "Copiar linha para cima", "editor.action.copyLinesUpAction");
                    run(wb, ui, "Copiar linha para baixo", "editor.action.copyLinesDownAction");
                    run(wb, ui, "Mover linha para cima", "editor.action.moveLinesUpAction");
                    run(wb, ui, "Mover linha para baixo", "editor.action.moveLinesDownAction");
                    ui.separator();
                    run(wb, ui, "Adicionar cursor acima", "editor.action.insertCursorAbove");
                    run(wb, ui, "Adicionar cursor abaixo", "editor.action.insertCursorBelow");
                    run(wb, ui, "Adicionar próxima ocorrência", "editor.action.addSelectionToNextFindMatch");
                });
                ui.menu_button("Exibir", |ui| {
                    run(wb, ui, "Paleta de comandos...", "workbench.action.showCommands");
                    ui.separator();
                    run(wb, ui, "Explorador", "workbench.view.explorer");
                    run(wb, ui, "Buscar", "workbench.view.search");
                    run(wb, ui, "Controle de versão", "workbench.view.scm");
                    run(wb, ui, "Rodar", "workbench.view.debug");
                    run(wb, ui, "Extensões", "workbench.view.extensions");
                    ui.separator();
                    run(wb, ui, "Problemas", "workbench.actions.view.problems");
                    run(wb, ui, "Saída", "workbench.action.output.toggleOutput");
                    run(wb, ui, "Terminal", "workbench.action.terminal.toggleTerminal");
                    ui.separator();
                    run(wb, ui, "Mostrar ou esconder barra lateral", "workbench.action.toggleSidebarVisibility");
                    run(wb, ui, "Mostrar ou esconder painel", "workbench.action.togglePanel");
                    run(wb, ui, "Dividir editor", "workbench.action.splitEditor");
                    run(wb, ui, "Quebra de linha", "editor.action.toggleWordWrap");
                    run(wb, ui, "Mostrar ou esconder minimapa", "editor.action.toggleMinimap");
                    ui.separator();
                    run(wb, ui, "Aumentar zoom", "workbench.action.zoomIn");
                    run(wb, ui, "Diminuir zoom", "workbench.action.zoomOut");
                    run(wb, ui, "Zoom normal", "workbench.action.zoomReset");
                });
                ui.menu_button("Ir", |ui| {
                    run(wb, ui, "Ir para o arquivo...", "workbench.action.quickOpen");
                    run(wb, ui, "Ir para o símbolo...", "workbench.action.gotoSymbol");
                    run(wb, ui, "Ir para a definição", "editor.action.revealDefinition");
                    run(wb, ui, "Ir para as referências", "editor.action.goToReferences");
                    run(wb, ui, "Ir para a linha...", "workbench.action.gotoLine");
                    ui.separator();
                    run(wb, ui, "Próximo problema", "editor.action.marker.next");
                    run(wb, ui, "Problema anterior", "editor.action.marker.prev");
                });
                ui.menu_button("Rodar", |ui| {
                    run(wb, ui, "Iniciar depuração", "workbench.action.debug.start");
                    run(wb, ui, "Rodar sem depurar", "workbench.action.debug.run");
                    run(wb, ui, "Parar depuração", "workbench.action.debug.stop");
                    ui.separator();
                    run(wb, ui, "Pular", "workbench.action.debug.stepOver");
                    run(wb, ui, "Entrar", "workbench.action.debug.stepInto");
                    run(wb, ui, "Sair", "workbench.action.debug.stepOut");
                    run(wb, ui, "Continuar", "workbench.action.debug.continue");
                    ui.separator();
                    run(wb, ui, "Ligar ou desligar breakpoint", "editor.debug.action.toggleBreakpoint");
                    run(wb, ui, "Adicionar configuração...", "debug.addConfiguration");
                });
                ui.menu_button("Terminal", |ui| {
                    run(wb, ui, "Novo terminal", "workbench.action.terminal.new");
                    run(wb, ui, "Rodar tarefa...", "workbench.action.tasks.runTask");
                    run(wb, ui, "Rodar tarefa de build...", "workbench.action.tasks.build");
                    run(wb, ui, "Fechar terminal", "workbench.action.terminal.kill");
                });
                ui.menu_button("Ajuda", |ui| {
                    run(wb, ui, "Boas-vindas", "workbench.action.openWelcome");
                    run(wb, ui, "Mostrar todos os comandos", "workbench.action.showCommands");
                    run(wb, ui, "Lista de atalhos", "workbench.action.openGlobalKeybindings");
                    run(wb, ui, "Mostrar saída do app", "workbench.action.output.toggleOutput");
                });
            });
            // Command center.
            let cw = 380.0f32.min(r.width() * 0.35);
            let cc = Rect::from_center_size(r.center(), vec2(cw, 22.0));
            if cc.min.x > r.min.x + 520.0 {
                let resp = ui.interact(cc, egui::Id::new("command-center"), Sense::click());
                ui.painter().rect(
                    cc,
                    6.0,
                    if resp.hovered() { pal.list_hover } else { pal.input_bg.gamma_multiply(0.6) },
                    Stroke::new(1.0_f32, pal.widget_border),
                    egui::StrokeKind::Inside,
                );
                icons::paint(ui.painter(), Rect::from_center_size(pos2(cc.min.x + 16.0, cc.center().y), vec2(14.0, 14.0)), Icon::Search, pal.desc);
                let name = wb.folder.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Open RustIDE".into());
                ui.painter().text(cc.center(), Align2::CENTER_CENTER, name, FontId::proportional(12.5), pal.title_fg);
                if resp.clicked() {
                    wb.actions.push(Action::Run("workbench.action.quickOpen".into(), None));
                }
            }
            // Layout toggles at the right.
            for (i, (icon, cmd, tip)) in [
                (Icon::Split, "workbench.action.togglePanel", "Mostrar ou esconder painel (Ctrl+J)"),
                (Icon::Files, "workbench.action.toggleSidebarVisibility", "Mostrar ou esconder barra lateral (Ctrl+B)"),
            ]
            .into_iter()
            .enumerate()
            {
                let b = Rect::from_center_size(pos2(r.max.x - 20.0 - i as f32 * 28.0, r.center().y), vec2(22.0, 22.0));
                let resp = ui.interact(b, egui::Id::new(("layout", i)), Sense::click()).on_hover_text(tip);
                if resp.hovered() {
                    ui.painter().rect_filled(b, 4.0, pal.list_hover);
                }
                icons::paint(ui.painter(), b.shrink(4.0), icon, pal.title_fg);
                if resp.clicked() {
                    wb.actions.push(Action::Run(cmd.into(), None));
                }
            }
        },
    );
}

pub fn activity_bar(wb: &mut Workbench, ctx: &egui::Context) {
    let pal = wb.pal.clone();
    egui::SidePanel::left("activitybar")
        .exact_width(style::ACTIVITYBAR_WIDTH)
        .resizable(false)
        .frame(egui::Frame::NONE.fill(pal.activity_bg))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let r = ui.max_rect();
            let items = [
                (View::Explorer, Icon::Files, "Explorador (Ctrl+Shift+E)"),
                (View::Search, Icon::Search, "Buscar (Ctrl+Shift+F)"),
                (View::Scm, Icon::Scm, "Controle de versão (Ctrl+Shift+G)"),
                (View::Debug, Icon::Debug, "Rodar e depurar (Ctrl+Shift+D)"),
                (View::Extensions, Icon::Extensions, "Extensões (Ctrl+Shift+X)"),
            ];
            for (i, (view, icon, tip)) in items.into_iter().enumerate() {
                let a = Rect::from_min_size(
                    pos2(r.min.x, r.min.y + i as f32 * style::ACTIVITY_ACTION_HEIGHT),
                    vec2(style::ACTIVITYBAR_WIDTH, style::ACTIVITY_ACTION_HEIGHT),
                );
                let resp = ui.interact(a, egui::Id::new(("activity", i)), Sense::click()).on_hover_text(tip);
                let active = wb.sidebar_visible && wb.view == view;
                if active {
                    ui.painter().vline(a.min.x + 1.0, a.y_range(), Stroke::new(2.0_f32, pal.activity_border));
                }
                let col = if active || resp.hovered() { pal.activity_fg } else { pal.activity_inactive };
                icons::paint(ui.painter(), Rect::from_center_size(a.center(), vec2(24.0, 24.0)), icon, col);
                let badge = match view {
                    View::Scm => wb.scm.change_count(),
                    _ => 0,
                };
                if badge > 0 {
                    let b = Rect::from_center_size(pos2(a.center().x + 10.0, a.center().y + 10.0), vec2(16.0 + if badge > 9 { 6.0 } else { 0.0 }, 16.0));
                    ui.painter().rect_filled(b, 8.0, pal.badge_bg);
                    ui.painter().text(b.center(), Align2::CENTER_CENTER, badge.to_string(), FontId::proportional(9.5), pal.badge_fg);
                }
                if resp.clicked() {
                    if wb.view == view && wb.sidebar_visible {
                        wb.sidebar_visible = false;
                    } else {
                        wb.view = view;
                        wb.sidebar_visible = true;
                    }
                }
            }
            for (i, (icon, tip)) in [(Icon::Gear, "Gerenciar"), (Icon::Account, "Contas")].into_iter().enumerate() {
                let a = Rect::from_min_size(
                    pos2(r.min.x, r.max.y - (i + 1) as f32 * style::ACTIVITY_ACTION_HEIGHT),
                    vec2(style::ACTIVITYBAR_WIDTH, style::ACTIVITY_ACTION_HEIGHT),
                );
                let resp = ui.interact(a, egui::Id::new(("activity-bottom", i)), Sense::click()).on_hover_text(tip);
                icons::paint(
                    ui.painter(),
                    Rect::from_center_size(a.center(), vec2(24.0, 24.0)),
                    icon,
                    if resp.hovered() { pal.activity_fg } else { pal.activity_inactive },
                );
                if i == 0 {
                    resp.context_menu(|ui| {
                        run(wb, ui, "Paleta de comandos...", "workbench.action.showCommands");
                        run(wb, ui, "Configurações", "workbench.action.openSettings");
                        run(wb, ui, "Atalhos de teclado", "workbench.action.openGlobalKeybindings");
                        run(wb, ui, "Temas", "workbench.action.selectTheme");
                    });
                    if resp.clicked() {
                        wb.actions.push(Action::Run("workbench.action.openSettings".into(), None));
                    }
                }
            }
        });
}

pub fn status_bar(wb: &mut Workbench, ctx: &egui::Context) {
    if !wb.settings.bool("workbench.statusBar.visible", true) {
        return;
    }
    let pal = wb.pal.clone();
    let bg = if wb.debug.active() { pal.status_debug_bg } else { pal.status_bg };
    let fg = if wb.debug.active() { pal.button_fg } else { pal.status_fg };
    egui::TopBottomPanel::bottom("statusbar").exact_height(style::STATUSBAR_HEIGHT).frame(egui::Frame::NONE.fill(bg)).show_separator_line(false).show(
        ctx,
        |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.x_range(), r.min.y, Stroke::new(1.0_f32, pal.panel_border));
            let font = FontId::proportional(style::STATUSBAR_FONT);
            let pending: std::cell::RefCell<Vec<Action>> = Default::default();
            let item = |ui: &mut egui::Ui, x: &mut f32, right: bool, text: String, tip: &str, cmd: Option<&str>| {
                let g = ui.painter().layout_no_wrap(text.clone(), font.clone(), fg);
                let w = g.size().x + 16.0;
                let rr = if right {
                    Rect::from_min_size(pos2(*x - w, r.min.y), vec2(w, r.height()))
                } else {
                    Rect::from_min_size(pos2(*x, r.min.y), vec2(w, r.height()))
                };
                let resp = ui.interact(rr, egui::Id::new(("status", text.clone(), right)), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rr, 0.0, pal.list_hover);
                }
                ui.painter().galley(pos2(rr.min.x + 8.0, rr.center().y - g.size().y / 2.0), g, fg);
                if !tip.is_empty() {
                    resp.clone().on_hover_text(tip);
                }
                if resp.clicked() {
                    if let Some(c) = cmd {
                        pending.borrow_mut().push(Action::Run(c.into(), None));
                    }
                }
                if right {
                    *x -= w;
                } else {
                    *x += w;
                }
            };
            // Remote indicator.
            let rem = Rect::from_min_size(r.min, vec2(34.0, r.height()));
            ui.painter().rect_filled(rem, 0.0, pal.remote_bg);
            icons::paint(ui.painter(), Rect::from_center_size(rem.center(), vec2(14.0, 14.0)), Icon::Remote, pal.remote_fg);
            let mut x = rem.max.x + 2.0;
            if wb.scm.root.is_some() {
                let st = &wb.scm.status;
                let sync = if st.ahead + st.behind > 0 { format!("  ↓{} ↑{}", st.behind, st.ahead) } else { String::new() };
                item(ui, &mut x, false, format!("⎇ {}{}", st.branch, sync), "Trocar de branch ou tag...", Some("git.checkout"));
            }
            let (e, w) = wb.problems.values().flatten().fold((0, 0), |(e, w), d| match d.severity {
                rustide_lsp::Severity::Error => (e + 1, w),
                rustide_lsp::Severity::Warning => (e, w + 1),
                _ => (e, w),
            });
            item(ui, &mut x, false, format!("⊗ {e}  ⚠ {w}"), "Nenhum problema", Some("workbench.actions.view.problems"));
            if wb.debug.active() {
                item(ui, &mut x, false, "▶ Debugging".into(), "", Some("workbench.view.debug"));
            }
            if let Some((m, t)) = &wb.status_message {
                if t.elapsed() < Duration::from_secs(5) {
                    let m = m.clone();
                    item(ui, &mut x, false, m, "", None);
                }
            }
            if !wb.lsp.progress.is_empty() {
                let p: String = wb.lsp.progress.chars().take(60).collect();
                item(ui, &mut x, false, format!("⟳ {p}"), "", None);
            }
            let mut rx = r.max.x - 4.0;
            item(ui, &mut rx, true, "🔔".into(), "Notificações", Some("notifications.toggleList"));
            if let Some(id) = wb.active_doc_id() {
                let (pos, sels, tab, spaces, enc, eol, lang, selected) = {
                    let d = &wb.docs[&id];
                    let p = d.ed.primary();
                    let selected: usize = d.ed.selections.iter().map(|s| d.ed.model.text_in(s.start(), s.end()).chars().count()).sum();
                    (
                        p.head,
                        d.ed.selections.len(),
                        d.ed.options.tab_size,
                        d.ed.options.insert_spaces,
                        d.encoding,
                        d.ed.model.eol.label(),
                        d.language.clone(),
                        selected,
                    )
                };
                if let Some(s) = wb.lsp.status_for(&lang) {
                    item(ui, &mut rx, true, format!("{{}} {s}"), "Servidor de linguagem", Some("workbench.action.output.toggleOutput"));
                }
                item(ui, &mut rx, true, super::document::language_name(&lang), "Escolha a linguagem", Some("workbench.action.editor.changeLanguageMode"));
                item(ui, &mut rx, true, eol.into(), "Escolha o fim de linha", Some("workbench.action.editor.changeEOL"));
                item(ui, &mut rx, true, enc.into(), "Escolha a codificação", None);
                item(
                    ui,
                    &mut rx,
                    true,
                    if spaces { format!("Espaços: {tab}") } else { format!("Tabulação: {tab}") },
                    "Escolha a indentação",
                    Some("editor.action.indentationToggle"),
                );
                let text = if sels > 1 {
                    format!("{sels} seleções ({selected} caracteres)")
                } else if selected > 0 {
                    format!("Ln {}, Col {} ({selected} selecionados)", pos.line + 1, pos.col + 1)
                } else {
                    format!("Ln {}, Col {}", pos.line + 1, pos.col + 1)
                };
                item(ui, &mut rx, true, text, "Ir para a linha", Some("workbench.action.gotoLine"));
            }
            let _ = item;
            wb.actions.extend(pending.into_inner());
        },
    );
}

pub fn dialogs(wb: &mut Workbench, ctx: &egui::Context) {
    let Some(d) = wb.dialog.take() else { return };
    let pal = wb.pal.clone();
    let mut keep = true;
    let mut result: Option<(String, std::path::PathBuf, String)> = None;
    let mut save_choice: Option<u8> = None;
    let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
    let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let mut dialog = d;
    egui::Window::new("dialog")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 80.0))
        .fixed_size(vec2(420.0, 0.0))
        .frame(egui::Frame::window(&ctx.style()).fill(pal.widget_bg))
        .show(ctx, |ui| match &mut dialog {
            Dialog::Input { title, value, action, target } => {
                ui.label(RichText::new(title.as_str()).strong());
                let te = ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
                te.request_focus();
                if let Err(e) = rustide_files::ops::validate_name(value) {
                    if !value.is_empty() {
                        ui.label(RichText::new(e).color(pal.error).size(12.0));
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() || enter {
                        result = Some((action.clone(), target.clone(), value.clone()));
                    }
                    if ui.button("Cancelar").clicked() || esc {
                        keep = false;
                    }
                });
            }
            Dialog::Confirm { title, detail, action, target } => {
                ui.label(RichText::new(title.as_str()).strong());
                ui.label(RichText::new(detail.as_str()).color(pal.desc));
                ui.horizontal(|ui| {
                    if ui.button("Apagar").clicked() || enter {
                        result = Some((action.clone(), target.clone(), String::new()));
                    }
                    if ui.button("Cancelar").clicked() || esc {
                        keep = false;
                    }
                });
            }
            Dialog::SaveChanges { tab_group, tab_index } => {
                let name = wb
                    .groups
                    .get(*tab_group)
                    .and_then(|g| g.tabs.get(*tab_index))
                    .and_then(|t| if let super::Tab::Doc(id) = t { wb.docs.get(id).map(|d| d.title()) } else { None })
                    .unwrap_or_default();
                ui.label(RichText::new(format!("Salvar as alterações em {name}?")).strong());
                ui.label(RichText::new("Se não salvar, as alterações se perdem.").color(pal.desc));
                ui.horizontal(|ui| {
                    if ui.button("Salvar").clicked() || enter {
                        save_choice = Some(0);
                    }
                    if ui.button("Não salvar").clicked() {
                        save_choice = Some(1);
                    }
                    if ui.button("Cancelar").clicked() || esc {
                        save_choice = Some(2);
                    }
                });
            }
        });
    if let Dialog::SaveChanges { tab_group, tab_index } = &dialog {
        let (g, t) = (*tab_group, *tab_index);
        match save_choice {
            Some(0) => {
                if let Some(super::Tab::Doc(id)) = wb.groups.get(g).and_then(|gr| gr.tabs.get(t)).cloned() {
                    if wb.save_doc(id, false) {
                        wb.close_tab(g, t, true);
                    }
                }
                return;
            }
            Some(1) => {
                wb.close_tab(g, t, true);
                return;
            }
            Some(_) => return,
            None => {}
        }
    }
    if let Some((action, target, value)) = result {
        wb.file_dialog_result(&action, &target, &value);
        return;
    }
    if keep {
        wb.dialog = Some(dialog);
    }
}

pub fn notifications(wb: &mut Workbench, ctx: &egui::Context) {
    let pal = wb.pal.clone();
    let live: Vec<usize> = wb
        .notifications
        .iter()
        .enumerate()
        .filter(|(_, n)| n.at.elapsed() < Duration::from_secs(if matches!(n.severity, Severity::Error) { 12 } else { 6 }))
        .map(|(i, _)| i)
        .collect();
    if live.is_empty() || wb.screenshot.is_some() {
        return;
    }
    let screen = ctx.screen_rect();
    let mut y = screen.max.y - style::STATUSBAR_HEIGHT - 10.0;
    for i in live.into_iter().rev().take(3) {
        let n = &wb.notifications[i];
        let (icon, col) = match n.severity {
            Severity::Error => (Icon::Error, pal.error),
            Severity::Warning => (Icon::Warning, pal.warning),
            Severity::Info => (Icon::Info, pal.info),
        };
        let text = n.text.clone();
        let h = 56.0;
        y -= h + 6.0;
        egui::Area::new(egui::Id::new(("toast", i))).fixed_pos(pos2(screen.max.x - 460.0, y)).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::NONE.fill(pal.widget_bg).stroke(Stroke::new(1.0_f32, pal.widget_border)).corner_radius(style::RADIUS_POPOVER).inner_margin(12).show(
                ui,
                |ui| {
                    ui.set_width(430.0);
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        icons::paint(ui.painter(), r, icon, col);
                        ui.add(egui::Label::new(RichText::new(text).color(pal.fg)).wrap());
                    });
                },
            );
        });
    }
}

/// Draws the Open RustIDE mark (see `brand.rs`) as vector shapes in `r`.
pub(super) fn paint_mark(p: &egui::Painter, r: Rect) {
    use crate::brand::{BRACKETS, CANVAS, CORNER, CREAM, CURSOR, CYAN, INK, STROKE};
    let k = r.width() / CANVAS;
    let at = |(x, y): (f32, f32)| pos2(r.min.x + x * k, r.min.y + y * k);
    let rgb = |c: [u8; 3]| egui::Color32::from_rgb(c[0], c[1], c[2]);
    p.rect_filled(r, CORNER * k, rgb(CREAM));
    let capsule = |a: (f32, f32), b: (f32, f32), c: egui::Color32| {
        p.line_segment([at(a), at(b)], Stroke::new(STROKE * k, c));
        p.circle_filled(at(a), STROKE * k / 2.0, c);
        p.circle_filled(at(b), STROKE * k / 2.0, c);
    };
    for l in BRACKETS {
        for s in l.windows(2) {
            capsule(s[0], s[1], rgb(INK));
        }
    }
    capsule(CURSOR[0], CURSOR[1], rgb(CYAN));
}
