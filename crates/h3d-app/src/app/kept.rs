//! The projects a browser keeps (journal/D-002, D-010): File > In this browser, with Autosave, each project with when
//! it was last saved, a tap opening it; Manage…, a window removing several at once, asked first, or renaming one,
//! a name taken refused, the project open following its new name; and File > Save as…, a copy kept under a name
//! typed, the project open following it.

use crate::app::typing::TypedFields as _;
use std::collections::BTreeSet;

use eframe::egui;
use h3d_l10n::t;

use super::App;
use super::loading::Stage;
use crate::platform::KeptEntry;

/// What the window managing the projects kept holds between frames.
#[derive(Debug, Default)]
pub(super) struct Manage {
    /// Whether the window is open.
    open: bool,
    /// The projects chosen, by name, for a removal.
    chosen: BTreeSet<String>,
    /// The project being renamed: its name, the name typed, and why the last one was refused.
    renaming: Option<Renaming>,
    /// Whether the removal of the projects chosen is asked about.
    deleting: bool,
    /// The projects whose renaming the store has not answered yet, by their old name: their rows wait.
    pending: BTreeSet<String>,
}

/// A project kept being renamed in the window, or the project open being saved as a copy.
#[derive(Debug)]
pub(super) struct Renaming {
    /// The name it is kept under, or the project's for a copy.
    from: String,
    /// The name typed.
    typed: String,
    /// Why the name typed was refused, for the user.
    refused: Option<String>,
}

/// The name a project kept as `from` takes when renamed to `typed`, its ends trimmed: `None` when it is the same.
///
/// # Errors
///
/// Why not, for the user: the name is empty, or another project kept has it.
fn new_name(kept: &[KeptEntry], from: &str, typed: &str) -> Result<Option<String>, String> {
    if typed.trim() == from {
        return Ok(None);
    }
    free_name(kept, typed).map(Some)
}

/// The name `typed`, its ends trimmed, for a project kept anew.
///
/// # Errors
///
/// Why not, for the user: the name is empty, or a project kept has it.
fn free_name(kept: &[KeptEntry], typed: &str) -> Result<String, String> {
    let to = typed.trim();
    if to.is_empty() {
        return Err(t!("kept-name-empty"));
    }
    if kept.iter().any(|entry| entry.name == to) {
        return Err(t!("kept-name-taken", name = to));
    }
    Ok(to.to_owned())
}

impl App {
    /// The projects the browser keeps, a submenu of File: Autosave, then each project, its last save beside it, a
    /// tap opening it; Manage… opens the window removing or renaming them.
    pub(super) fn kept_menu(&mut self, ui: &mut egui::Ui) {
        if self.platform.store().is_none() {
            return;
        }
        let (mut chosen, mut autosave, mut manage) = (None, false, false);
        ui.menu_button(t!("kept-menu"), |ui| {
            autosave = ui
                .checkbox(&mut self.settings.autosave, t!("kept-autosave"))
                .on_hover_text(t!("kept-autosave-hint"))
                .changed();
            ui.separator();
            if self.saving.kept_projects.is_empty() {
                ui.label(t!("kept-none"));
            }
            // Many projects scroll rather than run past the screen.
            egui::ScrollArea::vertical()
                .max_height(320.0)
                .show(ui, |ui| {
                    for entry in &self.saving.kept_projects {
                        ui.horizontal(|ui| {
                            if ui.button(&entry.name).clicked() {
                                chosen = Some(entry.name.clone());
                            }
                            if let Some(saved) = entry.saved {
                                ui.weak(saved.local());
                            }
                        });
                    }
                });
            ui.separator();
            manage = ui.button(t!("kept-manage")).clicked();
        });
        if autosave && self.settings.autosave && self.opened.as_ref().is_some_and(|o| o.unsaved) {
            // The changes waiting are kept at once, as every edit's will be.
            self.keep(ui.ctx());
        }
        if manage {
            self.saving.manage.open = true;
        }
        if let Some(name) = chosen {
            self.loading(&name, Stage::Fetching);
            if let Some(store) = self.platform.store() {
                store.fetch(&name, &self.inbox, ui.ctx());
            }
        }
    }

    /// The projects kept listed again: the ones chosen and the one being renamed kept only while still there.
    pub(super) fn listed(&mut self, entries: Vec<KeptEntry>) {
        let manage = &mut self.saving.manage;
        manage
            .chosen
            .retain(|name| entries.iter().any(|entry| &entry.name == name));
        if manage
            .renaming
            .as_ref()
            .is_some_and(|renaming| !entries.iter().any(|entry| entry.name == renaming.from))
        {
            manage.renaming = None;
        }
        self.saving.kept_projects = entries;
    }

    /// The project kept as `from` renamed (`to`) or not (why): the project open, if it is the one of `ticket` and kept
    /// as `from`, goes on under its new name, and the keepings asked meanwhile are made.
    pub(super) fn renamed(
        &mut self,
        ticket: u64,
        from: &str,
        to: Result<&str, &str>,
        ctx: &egui::Context,
    ) {
        let manage = &mut self.saving.manage;
        manage.pending.remove(from);
        match to {
            Ok(to) => {
                if manage.renaming.as_ref().is_some_and(|r| r.from == from) {
                    manage.renaming = None;
                }
                if manage.chosen.remove(from) {
                    manage.chosen.insert(to.to_owned());
                }
            }
            Err(why) => {
                if let Some(renaming) = manage.renaming.as_mut().filter(|r| r.from == from) {
                    renaming.refused = Some(why.to_owned());
                }
            }
        }
        if ticket != self.opened_at {
            return;
        }
        let Some(opened) = &mut self.opened else {
            return;
        };
        if opened.kept_as.as_deref() != Some(from) {
            return;
        }
        let waiting = opened.renaming.take();
        if let Ok(to) = to {
            // The name kept under is the project's name (journal/D-002): its heading, its export.
            opened.kept_as = Some(to.to_owned());
            to.clone_into(&mut opened.bundle.project.name);
        }
        if waiting == Some(true) {
            self.keep(ctx);
        }
    }

    /// The window managing the projects kept: each with a box to choose it, when it was last saved, and Rename…;
    /// Delete the selected… below, asked first.
    pub(super) fn manage_window(&mut self, ctx: &egui::Context) {
        if self.platform.store().is_none() {
            return;
        }
        let mut open = self.saving.manage.open;
        let mut rename = None;
        egui::Window::new(t!("kept-window"))
            .id(egui::Id::unique("projects in this browser"))
            .open(&mut open)
            // Clear of the menu bar, whose File menu opened it.
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .collapsible(false)
            .default_width(360.0)
            .vscroll(true)
            .show(ctx, |ui| rename = self.manage_ui(ui));
        self.saving.manage.open = open;
        if !open {
            self.saving.manage.renaming = None;
        }
        if let Some((from, to)) = rename {
            self.rename(&from, &to, ctx);
        }
    }

    /// The window's content; the renaming asked for, if any: from, to.
    fn manage_ui(&mut self, ui: &mut egui::Ui) -> Option<(String, String)> {
        // The project open while a keeping or a renaming of it is under way, and those being renamed, wait: neither
        // chosen nor renamed until the store answers.
        let saving = self
            .opened
            .as_ref()
            .filter(|opened| {
                opened.in_flight > 0 || opened.first_keeping.is_some() || opened.renaming.is_some()
            })
            .and_then(|opened| opened.kept_as.clone());
        let kept = &self.saving.kept_projects;
        let manage = &mut self.saving.manage;
        let busy = |manage: &Manage, name: &String| {
            saving.as_ref() == Some(name) || manage.pending.contains(name)
        };
        let mut asked = None;
        if kept.is_empty() {
            ui.label(t!("kept-none"));
        }
        for entry in kept {
            let name = &entry.name;
            let waits = busy(manage, name);
            if let Some(renaming) = manage.renaming.as_mut().filter(|r| &r.from == name) {
                let (submitted, cancelled) = ui
                    .add_enabled_ui(!waits, |ui| {
                        rename_row(ui, renaming, t!("kept-new-name"), t!("kept-rename-button"))
                    })
                    .inner;
                if cancelled {
                    manage.renaming = None;
                } else if submitted {
                    match new_name(kept, name, &renaming.typed) {
                        Ok(None) => manage.renaming = None,
                        Ok(Some(to)) => asked = Some((name.clone(), to)),
                        Err(why) => renaming.refused = Some(why),
                    }
                }
                continue;
            }
            ui.horizontal(|ui| {
                let mut chosen = manage.chosen.contains(name);
                if ui
                    .add_enabled(!waits, egui::Checkbox::new(&mut chosen, name))
                    .changed()
                {
                    if chosen {
                        manage.chosen.insert(name.clone());
                    } else {
                        manage.chosen.remove(name);
                    }
                }
                ui.weak(
                    entry
                        .saved
                        .map_or_else(|| t!("kept-date-unknown"), crate::platform::SavedAt::local),
                );
                if ui
                    .add_enabled(!waits, egui::Button::new(t!("kept-rename")).small())
                    .clicked()
                {
                    manage.renaming = Some(Renaming {
                        from: name.clone(),
                        typed: name.clone(),
                        refused: None,
                    });
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(t!("kept-select-all")).clicked() {
                let free = kept
                    .iter()
                    .map(|entry| entry.name.clone())
                    .filter(|name| !busy(manage, name))
                    .collect();
                manage.chosen = free;
            }
            if ui.button(t!("kept-select-none")).clicked() {
                manage.chosen.clear();
            }
            if ui
                .add_enabled(
                    !manage.chosen.is_empty(),
                    egui::Button::new(t!("kept-delete-selected")),
                )
                .clicked()
            {
                manage.deleting = true;
            }
        });
        asked
    }

    /// Asks the store to rename the project kept as `from` to `to`; the project open, if it is that one, waits for
    /// its new name before it is kept again.
    fn rename(&mut self, from: &str, to: &str, ctx: &egui::Context) {
        if let Some(opened) = &mut self.opened
            && opened.kept_as.as_deref() == Some(from)
        {
            opened.renaming = Some(false);
        }
        self.saving.manage.pending.insert(from.to_owned());
        if let Some(store) = self.platform.store() {
            store.rename(self.opened_at, from, to, &self.inbox, ctx);
        }
    }

    /// Whether the project open waits for the store's answer about its name: a keeping or a renaming under way. A
    /// copy asked meanwhile could be answered first, the earlier answer then naming the copy.
    pub(super) fn naming_under_way(&self) -> bool {
        self.opened.as_ref().is_some_and(|opened| {
            opened.in_flight > 0 || opened.first_keeping.is_some() || opened.renaming.is_some()
        })
    }

    /// File > Save as… in a browser: asks the name the copy is kept under, the project's at first.
    pub(super) fn ask_save_as(&mut self) {
        if let Some(opened) = &self.opened {
            let name = opened.bundle.project.name.clone();
            self.saving.save_as = Some((
                self.opened_at,
                Renaming {
                    from: name.clone(),
                    typed: name,
                    refused: None,
                },
            ));
        }
    }

    /// The window naming the copy Save as… keeps: a name taken or empty refused, as a renaming's. The copy kept, the
    /// project open goes on under its name; the project it was copied from stays as last kept.
    pub(super) fn save_as_window(&mut self, ctx: &egui::Context) {
        // Another project opened meanwhile (a file dropped): the name was asked for one no longer open.
        if self
            .saving
            .save_as
            .as_ref()
            .is_some_and(|(ticket, _)| *ticket != self.opened_at)
        {
            self.saving.save_as = None;
        }
        let busy = self.naming_under_way();
        let Some((_, naming)) = self.saving.save_as.as_mut() else {
            return;
        };
        let mut named = None;
        let mut closed = false;
        egui::Modal::new(egui::Id::unique("save as")).show(ctx, |ui| {
            ui.heading(t!("kept-save-as-title"));
            let (submitted, cancelled) =
                rename_row(ui, naming, t!("kept-name"), t!("kept-save-as-button"));
            if cancelled {
                closed = true;
            } else if submitted {
                // The store's answer about the project's name awaited, which could otherwise name the copy.
                match free_name(&self.saving.kept_projects, &naming.typed) {
                    Ok(_) if busy => naming.refused = Some(t!("kept-save-as-busy")),
                    Ok(name) => named = Some(name),
                    Err(why) => naming.refused = Some(why),
                }
            }
        });
        if closed || named.is_some() {
            self.saving.save_as = None;
        }
        if let Some(name) = named {
            self.keep_copy(&name, ctx);
        }
    }

    /// Keeps the project open as a new project `name`, whole, which it goes on as; asked once the store has
    /// answered about its name.
    fn keep_copy(&mut self, name: &str, ctx: &egui::Context) {
        let Some(opened) = &mut self.opened else {
            return;
        };
        opened.kept_as = None;
        opened.kept_files = None;
        name.clone_into(&mut opened.bundle.project.name);
        self.keep(ctx);
    }

    /// The question before the projects chosen are removed from the browser, which cannot be undone. The project
    /// open, if among them, stays open with its changes not saved anywhere.
    pub(super) fn ask_to_delete(&mut self, ctx: &egui::Context) {
        let manage = &mut self.saving.manage;
        if !manage.deleting {
            return;
        }
        let names: Vec<String> = manage.chosen.iter().cloned().collect();
        let mut choice = None;
        egui::Modal::new(egui::Id::unique("delete kept projects")).show(ctx, |ui| {
            let name = names.first().map_or("", String::as_str);
            ui.heading(t!("kept-delete-title", count = names.len(), name = name));
            if names.len() > 1 {
                ui.label(names.join(", "));
            }
            ui.label(t!("kept-delete-warning"));
            ui.horizontal(|ui| {
                if ui
                    .button(t!("kept-delete-button", count = names.len()))
                    .clicked()
                {
                    choice = Some(true);
                }
                if ui.button(t!("cancel")).clicked() {
                    choice = Some(false);
                }
            });
        });
        let Some(delete) = choice else { return };
        manage.deleting = false;
        if !delete {
            return;
        }
        manage.chosen.clear();
        if let Some(opened) = &mut self.opened
            && opened
                .kept_as
                .as_ref()
                .is_some_and(|name| names.contains(name))
        {
            // Open still: saved again, under a new name, when the user saves it. A keeping or a renaming chosen before
            // it was busy, answered late, no longer says it is saved.
            opened.kept_as = None;
            opened.kept_files = None;
            opened.unsaved = true;
            opened.renaming = None;
            opened.revision += 1;
        }
        if let Some(store) = self.platform.store() {
            store.forget(&names, &self.inbox, ctx);
        }
    }
}

/// A row naming a project: the field's `label`, the name typed, the button `button` and Cancel, why the last name was
/// refused; whether the user named it (the button, or Enter) or cancelled (the button, or Escape).
fn rename_row(
    ui: &mut egui::Ui,
    renaming: &mut Renaming,
    label: String,
    button: String,
) -> (bool, bool) {
    let (mut submitted, mut cancelled) = (false, false);
    ui.horizontal(|ui| {
        let label = ui.label(label);
        let field = ui
            .add_typed(egui::TextEdit::singleline(&mut renaming.typed).desired_width(160.0))
            .labelled_by(label.id);
        if field.changed() {
            renaming.refused = None;
        }
        if field.lost_focus() {
            let (enter, escape) = ui.input(|input| {
                (
                    input.key_pressed(egui::Key::Enter),
                    input.key_pressed(egui::Key::Escape),
                )
            });
            submitted |= enter;
            cancelled |= escape;
        }
        submitted |= ui.button(button).clicked();
        cancelled |= ui.button(t!("cancel")).clicked();
    });
    if let Some(why) = &renaming.refused {
        ui.colored_label(ui.visuals().error_fg_color, why);
    }
    (submitted, cancelled)
}

#[cfg(test)]
mod tests {
    use super::{free_name, new_name};
    use crate::platform::KeptEntry;

    fn kept(names: &[&str]) -> Vec<KeptEntry> {
        names
            .iter()
            .map(|name| KeptEntry {
                name: (*name).to_owned(),
                saved: None,
            })
            .collect()
    }

    #[test]
    fn a_new_name_is_trimmed_and_never_one_taken_nor_empty() {
        let kept = kept(&["Attic", "Barn"]);
        assert_eq!(
            new_name(&kept, "Attic", "  Loft "),
            Ok(Some("Loft".to_owned()))
        );
        assert_eq!(new_name(&kept, "Attic", "Attic "), Ok(None));
        assert!(
            new_name(&kept, "Attic", "Barn")
                .unwrap_err()
                .contains("taken")
        );
        assert!(new_name(&kept, "Attic", "   ").is_err());
    }

    #[test]
    fn a_copy_s_name_is_trimmed_and_never_one_taken_nor_empty() {
        let kept = kept(&["Attic", "Barn"]);
        assert_eq!(free_name(&kept, " Loft "), Ok("Loft".to_owned()));
        // Its own project's name too: the copy would overwrite what it was copied from.
        assert!(free_name(&kept, "Attic").unwrap_err().contains("taken"));
        assert!(free_name(&kept, " ").is_err());
    }
}
