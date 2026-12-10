//! The project's layers edited (journal/D-new-layers): added, renamed, removed, elements put on one, and what an edit
//! adds put on the layer chosen.

use std::collections::HashSet;

use super::{Edit, EditError, LevelRef, dispatch, level_of, level_of_mut};
use crate::id::Id;
use crate::model::Project;

/// Applies an edit of the layers themselves, or of the elements' layers; names what it did.
pub(super) fn change(project: &mut Project, edit: &Edit) -> Result<String, EditError> {
    match edit {
        Edit::AddLayer { layer } => {
            if layer.name.trim().is_empty() {
                return Err(EditError::EmptyName);
            }
            project.layers.push(layer.clone());
            Ok("add a layer".to_owned())
        }
        Edit::RenameLayer { layer, name } => {
            if name.trim().is_empty() {
                return Err(EditError::EmptyName);
            }
            let layer = project
                .layers
                .iter_mut()
                .find(|l| l.id == *layer)
                .ok_or(EditError::NoLayer)?;
            layer.name.clone_from(name);
            Ok("rename a layer".to_owned())
        }
        Edit::RemoveLayer { layer } => remove(project, *layer),
        Edit::SetLayer { elements, layer } => set(project, elements, *layer),
        _ => unreachable!("only the layers' edits come here"),
    }
}

/// Removes the layer `layer`, its elements' entries with it: they are on the first layer once it is gone, as are
/// the elements that named the new first layer.
fn remove(project: &mut Project, layer: Id) -> Result<String, EditError> {
    let index = project
        .layers
        .iter()
        .position(|l| l.id == layer)
        .ok_or(EditError::NoLayer)?;
    if project.layers.len() == 1 {
        return Err(EditError::LastLayer);
    }
    project.layers.remove(index);
    let first = project.layers[0].id;
    for level in std::iter::once(&mut project.site)
        .chain(project.storeys.iter_mut().map(|storey| &mut storey.level))
    {
        level.layer_of.retain(|_, on| *on != layer && *on != first);
    }
    Ok("remove a layer".to_owned())
}

/// Puts `elements` on `layer`, each on its level; the first layer by no entry.
fn set(project: &mut Project, elements: &[(LevelRef, Id)], layer: Id) -> Result<String, EditError> {
    if !project.layers.iter().any(|l| l.id == layer) {
        return Err(EditError::NoLayer);
    }
    for &(level, id) in elements {
        let level = level_of(project, level).ok_or(EditError::NoLevel)?;
        if !level.ids().any(|held| held == id) {
            return Err(EditError::NoElement(id));
        }
    }
    let first = project.layers.first().map(|l| l.id);
    for &(level, id) in elements {
        let level = level_of_mut(project, level).expect("every level was found above");
        if Some(layer) == first {
            level.layer_of.remove(&id);
        } else {
            level.layer_of.insert(id, layer);
        }
    }
    Ok(match elements.len() {
        1 => "put an element on a layer".to_owned(),
        count => format!("put {count} elements on a layer"),
    })
}

/// Applies `edit`, then puts on `layer` what it added on its levels that is on no layer yet; a cut's new half on its
/// source's layer. Names what `edit` did.
pub(super) fn on_layer(project: &mut Project, layer: Id, edit: &Edit) -> Result<String, EditError> {
    if !project.layers.iter().any(|l| l.id == layer) {
        return Err(EditError::NoLayer);
    }
    let held: HashSet<Id> = project
        .levels()
        .flat_map(crate::model::Level::ids)
        .collect();
    // A cut's new half is its source's: on its source's layer, the first's included.
    let source = match edit {
        Edit::SplitWall {
            level, wall, new, ..
        } => Some((*level, *wall, *new)),
        Edit::SplitRoom {
            level, room, new, ..
        } => Some((*level, *room, *new)),
        _ => None,
    };
    let kept = source.and_then(|(level, from, new)| {
        let on = project.layer_of(level_of(project, level)?, from)?;
        Some((level, new, on))
    });
    let name = dispatch(project, edit)?;
    let first = project.layers.first().map(|l| l.id);
    for level in std::iter::once(&mut project.site)
        .chain(project.storeys.iter_mut().map(|storey| &mut storey.level))
    {
        let added: Vec<Id> = level
            .ids()
            .filter(|id| !held.contains(id) && !level.layer_of.contains_key(id))
            .collect();
        for id in added {
            level.layer_of.insert(id, layer);
        }
    }
    if let Some((level, new, on)) = kept
        && let Some(level) = level_of_mut(project, level)
    {
        if Some(on) == first {
            level.layer_of.remove(&new);
        } else {
            level.layer_of.insert(new, on);
        }
    }
    // The first layer is no entry.
    if Some(layer) == first {
        for level in std::iter::once(&mut project.site)
            .chain(project.storeys.iter_mut().map(|storey| &mut storey.level))
        {
            level.layer_of.retain(|_, on| Some(*on) != first);
        }
    }
    Ok(name)
}
