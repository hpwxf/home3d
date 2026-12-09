//! The Elements window (journal/D-008, lots 4o and 4q): the level's elements found by identifier or name, as a tree
//! (a roof's windows under it, and with the hidden first a wall's openings under it, as they are hidden with it), by
//! category or the hidden first; a row's box hides or shows its element, its bin deletes it once confirmed in place;
//! the selection shown, scrolled to as it changes; a shift or command click, or Select several in the edit mode, adds
//! a row to the selection, and the bin of a row selected with others deletes them all (lot 9g). By category, each
//! category under a heading (doors and windows too, apart from their walls) whose bin deletes at once those of its
//! elements the search finds, confirmed as a row's is; the storey's floor slab first, under its storey's identifier
//! (lot 9u).

use std::collections::{HashMap, HashSet};

use eframe::egui::{self, Stroke};
use h3d_core::Id;

use super::App;
use crate::project::{Element, ElementKind};

/// The element list's order: by category, as the model holds them, or the groups holding something hidden first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ElementOrder {
    ByCategory,
    HiddenFirst,
}

/// An element and those it holds, listed under it.
#[derive(Debug)]
struct Group {
    head: Element,
    children: Vec<Element>,
    /// Whether the search finds the head itself, not only one of its children or the selection: what its category's
    /// heading counts and deletes.
    found: bool,
}

/// What the list asks to confirm, a bin tapped once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Confirming {
    /// An element's deletion, or the selection's it is one of.
    Element(Id),
    /// A category's, all it lists.
    Category(ElementKind),
}

/// What a row or a heading asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// To hide its element, or to show it.
    Hide(Id, bool),
    /// Its bin tapped: to confirm the deletion.
    Confirm(Confirming),
    /// Confirmed: to delete its element, or the selection it is one of.
    Delete(Id),
    /// Confirmed: to delete what the category lists, as one edit.
    DeleteCategory(ElementKind),
    /// Its label clicked: to select its element, alone or added to the selection (or taken out) when `true`.
    Select(Id, bool),
}

impl App {
    /// The Elements window's content: the search, the order, then the tree, a row per element.
    pub(super) fn elements_ui(&mut self, ui: &mut egui::Ui) {
        /// The most rows listed at once: the search narrows the rest; the selection's group is listed all the same.
        const ROWS: usize = 200;
        let Some(opened) = &self.opened else {
            ui.label("No project.");
            return;
        };
        let level = opened.shown();
        let marked = &level.hidden;
        let hidden = level.hidden_ids();
        let selection = self.selection();
        let (query, selected, order) = (
            &mut self.element_query,
            self.selected,
            &mut self.element_order,
        );
        let adding = self.editing.several()
            || ui.input(|input| input.modifiers.shift || input.modifiers.command);
        ui.horizontal(|ui| {
            let label = ui.label("Find");
            ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text("identifier or name")
                    .desired_width(180.0),
            )
            .labelled_by(label.id);
        });
        ui.horizontal(|ui| {
            ui.radio_value(order, ElementOrder::ByCategory, "By category");
            ui.radio_value(order, ElementOrder::HiddenFirst, "Hidden first");
        });
        let by_category = *order == ElementOrder::ByCategory;
        let mut groups = arranged(
            groups(opened.elements(), &hosts(level, !by_category)),
            |element| element.matches(query) || selection.contains(&element.id),
            (!by_category).then_some(&hidden),
        );
        for group in &mut groups {
            group.found = group.head.matches(query);
        }
        let listed = listed(&groups, selected, ROWS);
        let mut asked = None;
        let (scrolled, confirm) = (&mut self.elements_scrolled, &mut self.elements_confirm);
        let (mut shown_selection, mut shown_confirm) = (false, false);
        // The list fills the window, resized at will (journal/D-010, R-new-resized).
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("elements")
            .show(ui, |ui| {
                let (mut skipped, mut heading) = (0, None::<ElementKind>);
                for (group, listed) in groups.iter().zip(&listed) {
                    if !listed {
                        skipped += 1 + group.children.len();
                        continue;
                    }
                    // Rows left out before this one: said where they are.
                    if skipped > 0 {
                        ui.label(format!("{skipped} more: narrow the search"));
                        skipped = 0;
                    }
                    // A category's heading over its first group listed; none for the floor slab, one a storey.
                    let kind = group.head.kind;
                    let first = heading.replace(kind) != Some(kind);
                    if by_category && first && kind != ElementKind::FloorSlab {
                        let confirming = *confirm == Some(Confirming::Category(kind));
                        shown_confirm |= confirming;
                        asked = category_heading(ui, kind, &groups, confirming).or(asked);
                    }
                    for (depth, element) in std::iter::once((0, &group.head))
                        .chain(group.children.iter().map(|child| (1, child)))
                    {
                        let row = Row {
                            element,
                            depth,
                            hidden: hidden.contains(&element.id),
                            marked: marked.contains(&element.id),
                            confirming: *confirm == Some(Confirming::Element(element.id)),
                        };
                        shown_confirm |= row.confirming;
                        if let Some(ask) = row.ui(ui, (&selection, selected, adding), scrolled) {
                            asked = Some(ask);
                        }
                        shown_selection |= selected == Some(element.id);
                    }
                }
                if skipped > 0 {
                    ui.label(format!("{skipped} more: narrow the search"));
                }
            });
        // The selection gone from the list: scrolled to again when it comes back.
        if !shown_selection {
            *scrolled = None;
        }
        // A deletion is confirmed by the very next tap, on "Sure ?": any other tap, Escape, or its element gone from
        // the list forgets it.
        let tapped =
            ui.input(|input| input.pointer.any_click() || input.key_pressed(egui::Key::Escape));
        if !shown_confirm {
            *confirm = None;
        }
        if asked.is_some() || tapped {
            *confirm = None;
        }
        if let Some(asked) = asked {
            self.answer(asked, (&selection, &groups), ui.ctx());
        }
    }

    /// Does what a row or a heading asked: the deletion confirmed (the selection's, when the row is one of several
    /// selected; what a heading lists of the `groups` listed, as one edit), the row selected, alone or added, its
    /// element hidden or shown.
    fn answer(&mut self, asked: Ask, (selection, groups): (&[Id], &[Group]), ctx: &egui::Context) {
        match asked {
            Ask::Confirm(what) => self.elements_confirm = Some(what),
            Ask::Delete(id) if selection.len() > 1 && selection.contains(&id) => self.delete(ctx),
            Ask::Delete(id) => self.remove(id, ctx),
            Ask::DeleteCategory(kind) => {
                // Its category's elements the search keeps, what they hold going with them.
                let ids: Vec<Id> = groups
                    .iter()
                    .filter(|group| group.head.kind == kind && group.found)
                    .map(|group| group.head.id)
                    .collect();
                self.remove_several(&ids, ctx);
            }
            Ask::Select(id, adding) => {
                if adding {
                    self.toggle_selected(id);
                } else {
                    self.select(Some(id));
                }
                // Chosen here: already in view, and not to be scrolled to.
                self.elements_scrolled = self.selected;
            }
            Ask::Hide(id, hide) => self.set_hidden(id, hide, ctx),
        }
    }
}

/// Who holds whom in `level`: a roof window its roof, and with `openings` an opening its wall.
fn hosts(level: &h3d_core::model::Level, openings: bool) -> HashMap<Id, Id> {
    level
        .openings
        .iter()
        .filter(|_| openings)
        .map(|opening| (opening.id, opening.wall))
        .chain(
            level
                .roofs
                .iter()
                .flat_map(|roof| roof.windows.iter().map(move |window| (window.id, roof.id))),
        )
        .chain(
            level
                .roofs
                .iter()
                .flat_map(|roof| roof.slope_windows().map(move |window| (window.id, roof.id))),
        )
        .collect()
}

/// The groups `wanted` asks for: a head when it or one of its children is wanted, with those of its children wanted
/// (all, when the head is). With `hidden`, the groups holding anything hidden first; stable, by category within each.
/// Without, by category: each kind's heads together, the kinds in the order they first come.
fn arranged(
    mut groups: Vec<Group>,
    wanted: impl Fn(&Element) -> bool,
    hidden: Option<&std::collections::BTreeSet<Id>>,
) -> Vec<Group> {
    groups.retain_mut(|group| {
        if wanted(&group.head) {
            return true;
        }
        group.children.retain(|child| wanted(child));
        !group.children.is_empty()
    });
    if let Some(hidden) = hidden {
        groups.sort_by_key(|group| {
            !std::iter::once(&group.head)
                .chain(&group.children)
                .any(|element| hidden.contains(&element.id))
        });
    } else {
        // Doors or windows whose wall is elsewhere, listed in the model's order, would come in turns.
        let mut first: HashMap<ElementKind, usize> = HashMap::new();
        for (index, group) in groups.iter().enumerate() {
            first.entry(group.head.kind).or_insert(index);
        }
        groups.sort_by_key(|group| first[&group.head.kind]);
    }
    groups
}

/// A category's heading: its name and the count of its `groups` the search finds, its bin on the right where the
/// rows' are, asking first, when it finds any; "Sure ?" in its place when `confirming`. What it asks, if anything. A
/// roof window goes only with its roof: no bin.
fn category_heading(
    ui: &mut egui::Ui,
    kind: ElementKind,
    groups: &[Group],
    confirming: bool,
) -> Option<Ask> {
    let count = groups
        .iter()
        .filter(|group| group.head.kind == kind && group.found)
        .count();
    let mut asked = None;
    let name = kind.name();
    // The heading and its bin agree: "Door (1)", "Delete the 1 door".
    let plural = if count == 1 { "" } else { "s" };
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if confirming {
                ui.add_space(BIN.x);
                if ui.button("Sure ?").clicked() {
                    asked = Some(Ask::DeleteCategory(kind));
                }
            } else if kind == ElementKind::RoofWindow || count == 0 {
                ui.add_space(BIN.x);
            } else if bin(
                ui,
                &format!("Delete the {count} {}{plural}", name.to_lowercase()),
            )
            .clicked()
            {
                asked = Some(Ask::Confirm(Confirming::Category(kind)));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{name}{plural} ({count})")).strong(),
                    )
                    .truncate(),
                );
            });
        });
    });
    asked
}

/// The elements as groups, in the model's order: a head for each element no other holds (an opening whose wall is
/// not on the level among them), and under it, in the model's order too, those it holds, wherever the model lists
/// them.
fn groups(elements: Vec<Element>, host: &HashMap<Id, Id>) -> Vec<Group> {
    let ids: HashSet<Id> = elements.iter().map(|element| element.id).collect();
    let (mut held, mut heads) = (Vec::new(), Vec::new());
    for element in elements {
        match host.get(&element.id) {
            Some(parent) if ids.contains(parent) && !host.contains_key(parent) => {
                held.push((*parent, element));
            }
            _ => heads.push(element),
        }
    }
    let at: HashMap<Id, usize> = heads
        .iter()
        .enumerate()
        .map(|(index, head)| (head.id, index))
        .collect();
    let mut groups: Vec<Group> = heads
        .into_iter()
        .map(|head| Group {
            head,
            children: Vec::new(),
            found: true,
        })
        .collect();
    for (parent, element) in held {
        if let Some(&index) = at.get(&parent) {
            groups[index].children.push(element);
        }
    }
    groups
}

/// Which groups are listed: the first ones, up to `limit` rows, and the one holding `selected` past them.
fn listed(groups: &[Group], selected: Option<Id>, limit: usize) -> Vec<bool> {
    let mut rows = 0;
    groups
        .iter()
        .map(|group| {
            let size = 1 + group.children.len();
            let holds = std::iter::once(&group.head)
                .chain(&group.children)
                .any(|element| selected == Some(element.id));
            let listed = rows < limit || holds;
            if listed {
                rows += size;
            }
            listed
        })
        .collect()
}

/// A row of the list: its box, its label indented by its depth, its bin on the right.
struct Row<'a> {
    element: &'a Element,
    depth: u8,
    /// Hidden, by its own mark or its host's.
    hidden: bool,
    /// Marked hidden itself.
    marked: bool,
    /// Its bin tapped once: "Sure ?" in its place.
    confirming: bool,
}

/// The bin's place on a row: wider than the bin drawn, for a finger.
const BIN: egui::Vec2 = egui::vec2(28.0, 22.0);

impl Row<'_> {
    /// Draws the row: the selection highlighted (the elements selected, the last of them, whether a click adds), the
    /// last scrolled to when it changed. What the row asks, if anything.
    fn ui(
        &self,
        ui: &mut egui::Ui,
        (selection, selected, adding): (&[Id], Option<Id>, bool),
        scrolled: &mut Option<Id>,
    ) -> Option<Ask> {
        let element = self.element;
        let with_host = self.hidden && !self.marked;
        let mut asked = None;
        let short = element.id.short();
        let kind = element.kind.name();
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // The bin's place first, on the right, so that every row's lines up. Tapped once, "Sure ?" shows
                // left of it and the place itself stays empty: a double tap forgets rather than deletes. A roof
                // window goes only with its roof (journal/D-005): no bin.
                if self.confirming {
                    ui.add_space(BIN.x);
                    if ui.button("Sure ?").clicked() {
                        asked = Some(Ask::Delete(element.id));
                    }
                } else if element.kind == ElementKind::RoofWindow {
                    ui.add_space(BIN.x);
                } else if bin(
                    ui,
                    &if selection.len() > 1 && selection.contains(&element.id) {
                        format!("Delete the {} selected", selection.len())
                    } else {
                        format!("Delete {kind} {short}")
                    },
                )
                .clicked()
                {
                    asked = Some(Ask::Confirm(Confirming::Element(element.id)));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(18.0 * f32::from(self.depth));
                    // A box per row: ticked, shown; named after the element for accessibility. Hidden with its
                    // host, none to tick: showing the host shows it. A floor slab, no element of the level, has
                    // no hidden mark.
                    let mut shown = !self.hidden;
                    let can_hide = !with_host && element.kind != ElementKind::FloorSlab;
                    let tick = ui.add_enabled(can_hide, egui::Checkbox::without_text(&mut shown));
                    tick.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::CheckBox,
                            can_hide,
                            shown,
                            format!("Shown: {kind} {short}"),
                        )
                    });
                    if tick.changed() {
                        asked = Some(Ask::Hide(element.id, !shown));
                    }
                    let mark = if with_host {
                        " (hidden with its host)"
                    } else if self.hidden {
                        " (hidden)"
                    } else {
                        ""
                    };
                    let text = format!("{kind} {} {short}{mark}", element.name);
                    let is_selected = selection.contains(&element.id);
                    // A long name cut short, the row kept to the window's width.
                    let label = ui.add(egui::Button::selectable(is_selected, text).truncate());
                    if label.clicked() {
                        asked = Some(Ask::Select(element.id, adding));
                    } else if selected == Some(element.id) && *scrolled != selected {
                        label.scroll_to_me(Some(egui::Align::Center));
                        *scrolled = selected;
                    }
                });
            });
        });
        asked
    }
}

/// A bin, drawn: egui's fonts hold no glyph for it. Its place [`BIN`], for a finger; named `name` for accessibility.
fn bin(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let (place, response) = ui.allocate_exact_size(BIN, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let colour = if response.hovered() {
        ui.visuals().error_fg_color
    } else {
        ui.visuals().weak_text_color()
    };
    let stroke = Stroke::new(1.2, colour);
    let painter = ui.painter_at(place);
    let rect = egui::Rect::from_center_size(place.center(), egui::vec2(16.0, 16.0));
    let at = |x: f32, y: f32| rect.min + egui::vec2(x, y);
    // The lid and its handle, the can narrowing downwards, two ribs.
    painter.line_segment([at(2.5, 4.0), at(13.5, 4.0)], stroke);
    painter.line_segment([at(6.0, 4.0), at(6.0, 2.0)], stroke);
    painter.line_segment([at(6.0, 2.0), at(10.0, 2.0)], stroke);
    painter.line_segment([at(10.0, 2.0), at(10.0, 4.0)], stroke);
    let can = vec![at(4.0, 5.5), at(12.0, 5.5), at(11.0, 14.0), at(5.0, 14.0)];
    painter.add(egui::Shape::closed_line(can, stroke));
    for x in [6.8, 9.2] {
        painter.line_segment([at(x, 7.0), at(x, 12.5)], stroke);
    }
    response
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use h3d_core::Id;

    use super::{groups, listed};
    use crate::project::{Element, ElementKind};

    fn element(n: u128, kind: ElementKind) -> Element {
        Element {
            id: Id::from_u128(n),
            kind,
            name: String::new(),
        }
    }

    #[test]
    fn held_elements_go_under_their_host_wherever_listed() {
        // A window listed before its wall; a roof window under its roof; a door whose wall is elsewhere.
        let elements = vec![
            element(10, ElementKind::Window),
            element(1, ElementKind::Wall),
            element(2, ElementKind::Roof),
            element(20, ElementKind::RoofWindow),
            element(30, ElementKind::Door),
        ];
        let host = HashMap::from([
            (Id::from_u128(10), Id::from_u128(1)),
            (Id::from_u128(20), Id::from_u128(2)),
            (Id::from_u128(30), Id::from_u128(99)),
        ]);
        let groups = groups(elements, &host);
        let shape: Vec<(u128, Vec<u128>)> = groups
            .iter()
            .map(|group| {
                (
                    group.head.id.as_u128(),
                    group
                        .children
                        .iter()
                        .map(|child| child.id.as_u128())
                        .collect(),
                )
            })
            .collect();
        assert_eq!(shape, [(1, vec![10]), (2, vec![20]), (30, vec![])]);
    }

    #[test]
    fn the_selection_s_group_is_listed_past_the_limit() {
        let groups = groups(
            (1..=5).map(|n| element(n, ElementKind::Wall)).collect(),
            &HashMap::new(),
        );
        assert_eq!(listed(&groups, None, 2), [true, true, false, false, false]);
        assert_eq!(
            listed(&groups, Some(Id::from_u128(5)), 2),
            [true, true, false, false, true]
        );
    }
}
