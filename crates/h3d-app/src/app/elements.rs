//! The Elements window (journal/D-008, lots 4o and 4q): the level's elements found by identifier or name, as a tree
//! (a roof's windows under it, and with the hidden first a wall's openings under it, as they are hidden with it), by
//! category, by storey or the hidden first; a row's eye hides or shows its element, its bin deletes it once confirmed
//! in place; the selection shown, scrolled to as it changes; a shift or command click, or Select several in the edit
//! mode, adds a row to the selection, and the bin of a row selected with others deletes them all (lot 9g). By
//! category, each category under a heading (doors and windows too, apart from their walls) whose bin deletes at once
//! those of its elements the search finds, confirmed as a row's is, and whose eye hides or shows them at once; the
//! storey's floor slab first, under its storey's identifier (lot 9u). By storey (lot 9y), every level from the top,
//! the site last, each under a heading whose eye hides or shows all it holds at once, its elements by category within;
//! a row of another level tapped shows that level. By layer (lot 9za), the level shown's, a heading a layer. A tree
//! (the user's check of 9za): every heading and every host's row folds what is under it by a triangle (`Fold <name>`),
//! open until folded, opened once when the selection newly lies under it; the rows past the room said in their
//! category; a hidden element's name greyed, its eye saying it.

use crate::app::typing::TypedFields as _;
use std::collections::{BTreeSet, HashMap, HashSet};

use eframe::egui::{self, Stroke};
use h3d_core::Id;
use h3d_l10n::t;

use super::App;
use super::eye::{eye, named_eye};
use crate::project::{Element, ElementKind};

/// The element list's order: by category, as the model holds them, the level shown's; every level's by storey, each
/// by category; or the groups holding something hidden first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ElementOrder {
    ByCategory,
    ByStorey,
    /// The level shown's, by the project's layers (journal/D-013).
    ByLayer,
    HiddenFirst,
}

/// An element and those it holds, listed under it.
#[derive(Debug)]
struct Group {
    head: Element,
    children: Vec<Element>,
    /// Whether the search finds the head itself, not only one of its children or the selection: what its category's
    /// heading counts, deletes and hides.
    found: bool,
}

/// What the list asks to confirm, a bin tapped once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Confirming {
    /// An element's deletion, or the selection's it is one of.
    Element(Id),
    /// A category's, all it lists, of the section at that place.
    Category(usize, ElementKind),
}

/// What a row or a heading asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Ask {
    /// To hide its element, or to show it.
    Hide(Id, bool),
    /// To hide its elements, or to show them, at once (lot 9y).
    HideSeveral(Vec<Id>, bool),
    /// Its bin tapped: to confirm the deletion.
    Confirm(Confirming),
    /// Confirmed: to delete its element, or the selection it is one of.
    Delete(Id),
    /// Confirmed: to delete what the category lists, as one edit.
    DeleteSeveral(Vec<Id>),
    /// Its label clicked: to select its element, alone or added to the selection (or taken out) when `true`.
    Select(Id, bool),
}

/// A level's part of the list, or of the level shown, a layer's.
#[derive(Debug)]
struct Section {
    /// Its place in the list, which a category's confirmation names.
    key: usize,
    /// What its folding is kept by: its level's index and its layer, if any; a name may be given twice.
    node: (usize, Option<Id>),
    /// Its name, as its heading says it; `None` for the level shown alone, which needs none.
    heading: Option<String>,
    groups: Vec<Group>,
    /// Its elements hidden, by their own mark or with what holds them.
    hidden: BTreeSet<Id>,
    /// Its elements marked hidden themselves.
    marked: BTreeSet<Id>,
    /// Every element of the level: what its heading hides or shows.
    ids: Vec<Id>,
}

impl App {
    /// The Elements window's content: the search, the order, then the tree, a row per element.
    pub(super) fn elements_ui(&mut self, ui: &mut egui::Ui) {
        /// The most rows listed at once: the search narrows the rest; the selection's group is listed all the same.
        const ROWS: usize = 200;
        let Some(opened) = &self.opened else {
            ui.label(t!("elements-no-project"));
            return;
        };
        let selection = self.selection();
        let (query, selected, order) = (
            &mut self.element_query,
            self.selected,
            &mut self.element_order,
        );
        let adding = self.editing.several()
            || ui.input(|input| input.modifiers.shift || input.modifiers.command);
        ui.horizontal(|ui| {
            let label = ui.label(t!("elements-find"));
            ui.add_typed(
                egui::TextEdit::singleline(query)
                    .hint_text(t!("elements-find-hint"))
                    .desired_width(180.0),
            )
            .labelled_by(label.id);
        });
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(order, ElementOrder::ByCategory, t!("elements-by-category"));
            ui.radio_value(order, ElementOrder::ByStorey, t!("elements-by-storey"));
            ui.radio_value(order, ElementOrder::ByLayer, t!("elements-by-layer"));
            ui.radio_value(
                order,
                ElementOrder::HiddenFirst,
                t!("elements-hidden-first"),
            );
        });
        let order = *order;
        let tree = order == ElementOrder::HiddenFirst;
        let sections = sections(
            opened,
            order,
            |element| element.matches(query) || selection.contains(&element.id),
            query,
        );
        let mut listing = Listing {
            selection: &selection,
            selected,
            adding,
            tree,
            scrolled: &mut self.elements_scrolled,
            reached: self.elements_reached,
            confirm: &mut self.elements_confirm,
            seen: Seen::default(),
            room: ROWS,
        };
        let mut asked = None;
        // The list fills the window, resized at will (journal/D-010, R11).
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .id_salt("elements")
            .show(ui, |ui| {
                for section in &sections {
                    if let Some(ask) = listing.section_ui(ui, section) {
                        asked = Some(ask);
                    }
                }
            });
        let Listing {
            scrolled,
            confirm,
            seen,
            ..
        } = listing;
        // Reached: a node folded over it now stays folded.
        self.elements_reached = selected;
        // The selection gone from the list: scrolled to again when it comes back.
        if !seen.selection {
            *scrolled = None;
        }
        // A deletion is confirmed by the very next tap, on "Sure ?": any other tap, Escape, or its element gone from
        // the list forgets it.
        let tapped =
            ui.input(|input| input.pointer.any_click() || input.key_pressed(egui::Key::Escape));
        if !seen.confirm {
            *confirm = None;
        }
        if asked.is_some() || tapped {
            *confirm = None;
        }
        if let Some(asked) = asked {
            self.answer(asked, &selection, ui.ctx());
        }
    }

    /// Does what a row or a heading asked: the deletion confirmed (the selection's, when the row is one of several
    /// selected; what a heading lists, as one edit), the row selected, alone or added, its level shown first when it is
    /// another's; its element hidden or shown, or a heading's, at once.
    fn answer(&mut self, asked: Ask, selection: &[Id], ctx: &egui::Context) {
        match asked {
            Ask::Confirm(what) => self.elements_confirm = Some(what),
            Ask::Delete(id) if selection.len() > 1 && selection.contains(&id) => self.delete(ctx),
            Ask::Delete(id) => self.remove(id, ctx),
            Ask::DeleteSeveral(ids) => self.remove_several(&ids, ctx),
            Ask::Select(id, adding) => {
                let index = self.opened.as_ref().and_then(|opened| {
                    let level = h3d_core::edit::LevelRef::holding(&opened.bundle.project, id)
                        .or_else(|| {
                            opened
                                .floor_slab(id)
                                .map(|_| h3d_core::edit::LevelRef::Storey(id))
                        })?;
                    opened
                        .index_of(level)
                        .filter(|&index| index != opened.level)
                });
                // Of another level, listed by storey: that level shown, the element alone selected.
                if let Some(index) = index {
                    self.show_level(index);
                    self.select(Some(id));
                } else if adding {
                    self.toggle_selected(id);
                } else {
                    self.select(Some(id));
                }
                // Chosen here: already in view, and not to be scrolled to.
                self.elements_scrolled = self.selected;
            }
            Ask::Hide(id, hide) => self.set_hidden(id, hide, ctx),
            Ask::HideSeveral(ids, hide) => self.set_hidden_several(&ids, hide, ctx),
        }
    }
}

/// What the list drew of what it keeps between frames.
#[derive(Debug, Default)]
struct Seen {
    /// The selection's row.
    selection: bool,
    /// The confirmation asked.
    confirm: bool,
}

/// What the list keeps while its sections are drawn: the selection and how a click selects, the scroll and the
/// confirmation asked, what was seen of them, the rows still to list.
struct Listing<'a> {
    selection: &'a [Id],
    selected: Option<Id>,
    /// Whether a click adds to the selection.
    adding: bool,
    /// Whether the hidden come first, as a tree with no category headings.
    tree: bool,
    scrolled: &'a mut Option<Id>,
    /// The selection the folded nodes last opened for.
    reached: Option<Id>,
    confirm: &'a mut Option<Confirming>,
    /// What of them was drawn.
    seen: Seen,
    /// The rows still to list.
    room: usize,
}

impl Listing<'_> {
    /// A level's part of the list, as a tree: by storey or by layer, its heading, whose eye hides or shows all it
    /// holds at once, folding what is under it; its categories' headings, unless the hidden come first, each folding
    /// its rows; a host's row folding what it holds; as many rows as the room left. What it asks, if anything.
    fn section_ui(&mut self, ui: &mut egui::Ui, section: &Section) -> Option<Ask> {
        let mut asked = None;
        let Some(name) = &section.heading else {
            self.categories_ui(ui, section, &mut asked);
            return asked;
        };
        // Open while any of its elements is not marked hidden, or it holds none: a tap marks them all hidden; all
        // marked, shows them all.
        let on =
            section.ids.is_empty() || section.ids.iter().any(|id| !section.marked.contains(id));
        let holds = section
            .groups
            .iter()
            .any(|group| self.holds_selection(group));
        let id = ui.make_persistent_id(("elements level", section.node));
        let (clicked, open) = node(ui, id, (name, self.reaching(holds)), |ui| {
            named_eye(
                ui,
                on,
                (name, true),
                &t!("elements-shown-level", level = name),
            )
            .clicked()
        });
        if clicked && !section.ids.is_empty() {
            asked = Some(Ask::HideSeveral(section.ids.clone(), on));
        }
        if open {
            ui.indent(id, |ui| self.categories_ui(ui, section, &mut asked));
        }
        asked
    }

    /// Whether the selection is an element of `group`: the nodes over it open once for it.
    fn holds_selection(&self, group: &Group) -> bool {
        self.selected.is_some_and(|selected| {
            std::iter::once(&group.head)
                .chain(&group.children)
                .any(|element| element.id == selected)
        })
    }

    /// Whether a node holding the selection (`holds`) opens: the selection newly chosen, not yet reached; folded over
    /// it afterwards, it stays folded.
    fn reaching(&self, holds: bool) -> bool {
        holds && self.reached != self.selected
    }

    /// The section's groups, by category under their headings unless the hidden come first; the rows unfolded alone
    /// counted against the room left.
    fn categories_ui(&mut self, ui: &mut egui::Ui, section: &Section, asked: &mut Option<Ask>) {
        let groups = &section.groups;
        let mut start = 0;
        while start < groups.len() {
            let kind = groups[start].head.kind;
            let end = if self.tree {
                groups.len()
            } else {
                (start..groups.len())
                    .find(|&index| groups[index].head.kind != kind)
                    .unwrap_or(groups.len())
            };
            let chunk = start..end;
            start = end;
            // A category's heading over its groups; none for the floor slab, one a storey.
            if self.tree || kind == ElementKind::FloorSlab {
                self.groups_ui(ui, section, chunk, asked);
                continue;
            }
            let confirming = *self.confirm == Some(Confirming::Category(section.key, kind));
            self.seen.confirm |= confirming;
            let holds = groups[chunk.clone()]
                .iter()
                .any(|group| self.holds_selection(group));
            let id = ui.make_persistent_id(("elements kind", section.node, kind));
            // Named after its level or layer too, as its eye is: by storey, a storey's walls apart from another's.
            let kinds = kind.plural().to_lowercase();
            let plural = match &section.heading {
                Some(heading) => t!("elements-kinds-of", kinds = kinds, level = heading.as_str()),
                None => kinds,
            };
            let (ask, open) = node(ui, id, (&plural, self.reaching(holds)), |ui| {
                category_heading(ui, section, kind, confirming)
            });
            if ask.is_some() {
                *asked = ask;
            }
            if open {
                ui.indent(id, |ui| self.groups_ui(ui, section, chunk, asked));
            }
        }
    }

    /// The groups `range` of the section, as many as the room left (the selection's always): a host's row folding the
    /// rows of what it holds, a row alone in line with them; those left out said after them.
    fn groups_ui(
        &mut self,
        ui: &mut egui::Ui,
        section: &Section,
        range: std::ops::Range<usize>,
        asked: &mut Option<Ask>,
    ) {
        let groups = &section.groups[range];
        let listed = listed(groups, self.selected, self.room);
        self.room = self.room.saturating_sub(
            groups
                .iter()
                .zip(&listed)
                .filter(|(_, listed)| **listed)
                .map(|(group, _)| 1 + group.children.len())
                .sum(),
        );
        let mut skipped = 0;
        for (group, listed) in groups.iter().zip(listed) {
            if !listed {
                skipped += 1 + group.children.len();
                continue;
            }
            if skipped > 0 {
                ui.label(t!("elements-more", count = skipped));
                skipped = 0;
            }
            if group.children.is_empty() {
                ui.horizontal(|ui| {
                    // In line with the rows that have a triangle.
                    ui.add_space(FOLD.x + ui.spacing().item_spacing.x);
                    self.row_ui(ui, section, &group.head, asked);
                });
                continue;
            }
            let holds = group
                .children
                .iter()
                .any(|child| self.selected == Some(child.id));
            let id = ui.make_persistent_id(("elements host", group.head.id));
            let name = format!("{} {}", group.head.kind.name(), group.head.id.short());
            let ((), open) = node(ui, id, (&name, self.reaching(holds)), |ui| {
                self.row_ui(ui, section, &group.head, asked);
            });
            if open {
                ui.indent(id, |ui| {
                    for child in &group.children {
                        ui.horizontal(|ui| {
                            ui.add_space(FOLD.x + ui.spacing().item_spacing.x);
                            self.row_ui(ui, section, child, asked);
                        });
                    }
                });
            }
        }
        if skipped > 0 {
            ui.label(t!("elements-more", count = skipped));
        }
    }

    /// The row of `element`, its eye, its name, its bin: what it asks into `asked`.
    fn row_ui(
        &mut self,
        ui: &mut egui::Ui,
        section: &Section,
        element: &Element,
        asked: &mut Option<Ask>,
    ) {
        let row = Row {
            element,
            hidden: section.hidden.contains(&element.id),
            marked: section.marked.contains(&element.id),
            confirming: *self.confirm == Some(Confirming::Element(element.id)),
        };
        self.seen.confirm |= row.confirming;
        if let Some(ask) = row.ui(
            ui,
            (self.selection, self.selected, self.adding),
            self.scrolled,
        ) {
            *asked = Some(ask);
        }
        self.seen.selection |= self.selected == Some(element.id);
    }
}

/// The place of a node's triangle, for a finger (points).
const FOLD: egui::Vec2 = egui::vec2(18.0, 20.0);

/// A node of the tree: its triangle, pointing right folded and down unfolded, a tap folding or unfolding it, named
/// `Fold <name>` for accessibility as a disclosure triangle; then `header`, in line. Opened when `reaching` (the
/// selection newly under it). What `header` gave, and whether its body shows; the state kept by `id`.
fn node<R>(
    ui: &mut egui::Ui,
    id: egui::Id,
    (name, reaching): (&str, bool),
    header: impl FnOnce(&mut egui::Ui) -> R,
) -> (R, bool) {
    let mut open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(true) || reaching;
    let given = ui
        .horizontal(|ui| {
            let (place, response) = ui.allocate_exact_size(FOLD, egui::Sense::click());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::accesskit::Role::DisclosureTriangle,
                    true,
                    t!("elements-fold", name = name),
                )
            });
            if response.clicked() {
                open = !open;
            }
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_expanded(open));
            let colour = if response.hovered() {
                ui.visuals().strong_text_color()
            } else {
                ui.visuals().text_color()
            };
            let c = place.center();
            let points = if open {
                vec![
                    c + egui::vec2(-4.0, -2.0),
                    c + egui::vec2(4.0, -2.0),
                    c + egui::vec2(0.0, 3.0),
                ]
            } else {
                vec![
                    c + egui::vec2(-2.0, -4.0),
                    c + egui::vec2(3.0, 0.0),
                    c + egui::vec2(-2.0, 4.0),
                ]
            };
            ui.painter()
                .add(egui::Shape::convex_polygon(points, colour, Stroke::NONE));
            header(ui)
        })
        .inner;
    ui.data_mut(|data| data.insert_temp(id, open));
    (given, open)
}

/// The list's sections in `order`: the level shown's alone; every level's from the top by storey; the level shown's
/// by layer, a section a layer; each its groups `wanted` asks for, those the search `query` finds marked so.
fn sections(
    opened: &crate::project::Opened,
    order: ElementOrder,
    wanted: impl Fn(&Element) -> bool,
    query: &str,
) -> Vec<Section> {
    let names = opened.level_names();
    let project = &opened.bundle.project;
    // Each section: its level, its heading, and the layer it keeps, if any.
    let parts: Vec<(usize, Option<String>, Option<Id>)> = match order {
        ElementOrder::ByStorey => (0..names.len())
            .rev()
            .map(|index| (index, Some(names[index].clone()), None))
            .collect(),
        ElementOrder::ByLayer => project
            .layers
            .iter()
            .map(|layer| (opened.level, Some(layer.name.clone()), Some(layer.id)))
            .collect(),
        ElementOrder::ByCategory | ElementOrder::HiddenFirst => vec![(opened.level, None, None)],
    };
    let tree = order == ElementOrder::HiddenFirst;
    parts
        .into_iter()
        .enumerate()
        .filter_map(|(key, (index, heading, layer))| {
            let level = project.levels().nth(index)?;
            // A storey's floor slab is on no layer: listed by storey and by category, not by layer.
            let on = |id: Id| {
                layer.is_none_or(|layer| {
                    level.ids().any(|held| held == id) && project.layer_of(level, id) == Some(layer)
                })
            };
            let hidden = level.hidden_ids();
            let elements = opened
                .elements_of_level(index)
                .into_iter()
                .filter(|element| on(element.id))
                .collect();
            let mut groups = arranged(
                groups(elements, &hosts(level, tree)),
                &wanted,
                tree.then_some(&hidden),
            );
            for group in &mut groups {
                group.found = group.head.matches(query);
            }
            Some(Section {
                key,
                node: (index, layer),
                heading,
                groups,
                hidden,
                marked: level.hidden.clone(),
                ids: level.ids().filter(|&id| on(id)).collect(),
            })
        })
        .collect()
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

/// A category's heading: its eye, which hides or shows at once what it lists (lot 9y), its name and the count of the
/// `section`'s groups of its kind the search finds, its bin on the right where the rows' are, asking first, when it
/// finds any; "Sure ?" in its place when `confirming`. What it asks, if anything. A roof window goes only with its roof:
/// no bin.
fn category_heading(
    ui: &mut egui::Ui,
    section: &Section,
    kind: ElementKind,
    confirming: bool,
) -> Option<Ask> {
    let ids: Vec<Id> = section
        .groups
        .iter()
        .filter(|group| group.head.kind == kind && group.found)
        .map(|group| group.head.id)
        .collect();
    let count = ids.len();
    let mut asked = None;
    // The heading and its bin agree: "Door (1)", "Delete the 1 door".
    let (name, names) = (kind.name(), kind.plural());
    // Its eye named after the kind and, by storey, the level: "Shown: walls of Ground floor".
    let lower = names.to_lowercase();
    let eye_name = if let Some(level) = &section.heading {
        t!(
            "elements-shown-kinds-of",
            kinds = lower.as_str(),
            level = level.as_str()
        )
    } else {
        t!("elements-shown-kinds", kinds = lower.as_str())
    };
    // By the elements' own marks: a door hidden only with its wall is marked by none, and a tap marks it.
    let on = ids.iter().any(|id| !section.marked.contains(id));
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if confirming {
                ui.add_space(BIN.x);
                if ui.button(t!("elements-sure")).clicked() {
                    asked = Some(Ask::DeleteSeveral(ids.clone()));
                }
            } else if kind == ElementKind::RoofWindow || count == 0 {
                ui.add_space(BIN.x);
            } else if bin(
                ui,
                &t!(
                    "elements-delete-kind",
                    count = count,
                    kind = name.to_lowercase(),
                    kinds = lower.as_str()
                ),
            )
            .clicked()
            {
                asked = Some(Ask::Confirm(Confirming::Category(section.key, kind)));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                // A roof window is hidden with its roof: no eye of its own.
                if kind == ElementKind::RoofWindow || count == 0 {
                    ui.add_space(super::eye::EYE.x);
                } else if eye(ui, on, true, &eye_name).clicked() {
                    asked = Some(Ask::HideSeveral(ids.clone(), on));
                }
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(t!(
                            "elements-heading",
                            count = count,
                            kind = name.as_str(),
                            kinds = names.as_str()
                        ))
                        .strong(),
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

/// A row of the list: its eye, its label, its bin on the right; its indent the tree's.
struct Row<'a> {
    element: &'a Element,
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
                    if ui.button(t!("elements-sure")).clicked() {
                        asked = Some(Ask::Delete(element.id));
                    }
                } else if element.kind == ElementKind::RoofWindow {
                    ui.add_space(BIN.x);
                } else if bin(
                    ui,
                    &if selection.len() > 1 && selection.contains(&element.id) {
                        t!("elements-delete-selected", count = selection.len())
                    } else {
                        t!(
                            "elements-delete-one",
                            kind = kind.as_str(),
                            id = short.as_str()
                        )
                    },
                )
                .clicked()
                {
                    asked = Some(Ask::Confirm(Confirming::Element(element.id)));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    // An eye per row: open, shown; named after the element for accessibility. Hidden with its
                    // host, greyed: showing the host shows it. A floor slab, no element of the level, has no
                    // hidden mark.
                    let shown = !self.hidden;
                    let can_hide = !with_host && element.kind != ElementKind::FloorSlab;
                    let eye_name = t!(
                        "elements-shown-one",
                        kind = kind.as_str(),
                        id = short.as_str()
                    );
                    if eye(ui, shown, can_hide, &eye_name).clicked() {
                        asked = Some(Ask::Hide(element.id, shown));
                    }
                    // Hidden, its name greyed: the eye says it, no word more (the user's check of 9za).
                    let mut text = egui::RichText::new(format!("{kind} {} {short}", element.name));
                    if self.hidden {
                        text = text.weak();
                    }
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
