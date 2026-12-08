//! The building blocks of `project.xml` (`docs/lh3d-format.md`): objects and their containers, placements, number
//! lists and contours.

use glam::{DVec2, DVec3};
use h3d_core::{Angle, Id};
use roxmltree::Node;

use crate::archive::Error;

/// The objects (elements with a `class`) directly held by `node`'s containers (`products`, `auxiliaryProducts`,
/// `openingFillings`…), in document order.
pub fn child_objects<'a, 'input>(node: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children()
        .filter(|container| container.is_element() && container.attribute("class").is_none())
        .flat_map(|container| container.children())
        .filter(|item| item.is_element() && item.attribute("class").is_some())
}

/// The first child element named `name`.
#[must_use]
pub fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|child| child.is_element() && child.has_tag_name(name))
}

/// The object's class.
#[must_use]
pub fn class<'a>(node: Node<'a, '_>) -> &'a str {
    node.attribute("class").unwrap_or_default()
}

/// The object's identifier, from its `GUID`.
///
/// # Errors
/// No `GUID`, or not a UUID.
pub fn guid(node: Node<'_, '_>) -> Result<Id, Error> {
    let text = node
        .attribute("GUID")
        .ok_or_else(|| Error::Unexpected(format!("a {} without GUID", class(node))))?;
    text.parse()
        .map_err(|_| Error::Unexpected(format!("a {} with GUID `{text}`", class(node))))
}

/// A number attribute.
///
/// # Errors
/// Missing or not a number.
pub fn number(node: Node<'_, '_>, name: &str) -> Result<f64, Error> {
    let text = node
        .attribute(name)
        .ok_or_else(|| Error::Unexpected(format!("a {} without {name}", class(node))))?;
    text.trim()
        .parse()
        .map_err(|_| Error::Unexpected(format!("{name}=`{text}` on a {}", class(node))))
}

/// Comma- or space-separated numbers, as `location="1,2,3"`; a `-` after a digit starts a new number, as contours
/// write `6.748125-3.8531456`.
#[must_use]
pub fn numbers(text: &str) -> Vec<f64> {
    let mut values = Vec::new();
    let mut current = String::new();
    let mut flush = |current: &mut String| {
        if let Ok(value) = current.parse() {
            values.push(value);
        }
        current.clear();
    };
    for c in text.chars() {
        match c {
            '0'..='9' | '.' | 'e' | 'E' => current.push(c),
            '-' | '+' => {
                let exponent = current.ends_with(['e', 'E']);
                if !exponent {
                    flush(&mut current);
                }
                current.push(c);
            }
            _ => flush(&mut current),
        }
    }
    flush(&mut current);
    values
}

/// A point from `"x,y,z"`.
///
/// # Errors
/// Fewer than three numbers.
pub fn point3(text: &str) -> Result<DVec3, Error> {
    match numbers(text).as_slice() {
        [x, y, z, ..] => Ok(DVec3::new(*x, *y, *z)),
        _ => Err(Error::Unexpected(format!("`{text}` is not a 3D point"))),
    }
}

/// A contour `F1M x y x y … Z` as its points; empty when it has none. Only straight segments appear in the files
/// seen (`docs/lh3d-format.md`).
#[must_use]
pub fn contour(text: &str) -> Vec<DVec2> {
    let Some((_, path)) = text.split_once('M') else {
        return Vec::new();
    };
    numbers(path)
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[x, y]| DVec2::new(x, y))
        .collect()
}

/// Where an object stands: `<place location direction scale>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The origin, relative to the parent (a storey's content is relative to the storey).
    pub location: DVec3,
    /// The rotation about `z`, counter-clockwise.
    pub rotation: Angle,
    /// Whether the rotation also tilts out of the plan (its quaternion has `x` or `y` parts): what reads only its turn
    /// about `z` lays the object flat.
    pub tilted: bool,
    /// The whole rotation, tilt included, for what lies on a slope (roof windows).
    pub orientation: glam::DQuat,
    /// The scale, `1,1,1` when absent.
    pub scale: DVec3,
}

impl Place {
    /// The object's `<place>`, or the identity when it has none.
    ///
    /// # Errors
    /// A malformed location, direction or scale.
    pub fn of(node: Node<'_, '_>) -> Result<Self, Error> {
        let Some(place) = child(node, "place") else {
            return Ok(Self::identity());
        };
        let location = place
            .attribute("location")
            .map_or(Ok(DVec3::ZERO), point3)?;
        let scale = place.attribute("scale").map_or(Ok(DVec3::ONE), point3)?;
        let (rotation, tilted, orientation) =
            match place.attribute("direction").map(numbers).as_deref() {
                None => (Angle::ZERO, false, glam::DQuat::IDENTITY),
                Some([qx, qy, qz, qw]) => (
                    Angle::radians(2.0 * qz.atan2(*qw)),
                    qx.abs() > 1e-6 || qy.abs() > 1e-6,
                    // A quaternion of no length turns nothing.
                    glam::DVec4::new(*qx, *qy, *qz, *qw)
                        .try_normalize()
                        .map_or(glam::DQuat::IDENTITY, glam::DQuat::from_vec4),
                ),
                Some(_) => {
                    return Err(Error::Unexpected(format!(
                        "a {} with direction `{}`",
                        class(node),
                        place.attribute("direction").unwrap_or_default()
                    )));
                }
            };
        Ok(Self {
            location,
            rotation,
            tilted,
            orientation,
            scale,
        })
    }

    /// No move, no turn.
    #[must_use]
    pub fn identity() -> Self {
        Self {
            location: DVec3::ZERO,
            rotation: Angle::ZERO,
            tilted: false,
            orientation: glam::DQuat::IDENTITY,
            scale: DVec3::ONE,
        }
    }

    /// A point of the object's plan frame carried into its parent's: turned, then moved (scale left out).
    #[must_use]
    pub fn apply(&self, local: DVec2) -> DVec2 {
        let (sin, cos) = self.rotation.in_radians().sin_cos();
        DVec2::new(cos * local.x - sin * local.y, sin * local.x + cos * local.y)
            + self.location.truncate()
    }
}

#[cfg(test)]
#[expect(
    clippy::unreadable_literal,
    reason = "the literals copy LH3D's text exactly, as it writes them"
)]
mod tests {
    use super::{contour, numbers, point3};
    use glam::DVec2;

    #[test]
    fn numbers_split_on_commas_spaces_and_glued_signs() {
        assert_eq!(numbers("1,2.5,-3"), [1.0, 2.5, -3.0]);
        assert_eq!(
            numbers("6.748125-3.8531456 0 0"),
            [6.748125, -3.8531456, 0.0, 0.0]
        );
        assert_eq!(
            numbers("8.318146e-07 0 2.86143e-09"),
            [8.318146e-07, 0.0, 2.86143e-09]
        );
        assert_eq!(numbers("1e+2-1"), [100.0, -1.0]);
    }

    #[test]
    fn contours_read_their_points() {
        let points = contour("F1M0 0 3.1374512 0 3.1374512 4.9982357 0 4.9982357 0 0");
        assert_eq!(points.len(), 5);
        assert_eq!(points[2], DVec2::new(3.137_451_2, 4.998_235_7));
        assert_eq!(contour("F1"), Vec::<DVec2>::new());
        assert_eq!(contour("F1M0 0 1 0 1 1Z").len(), 3);
    }

    #[test]
    fn points_need_three_numbers() {
        assert!(point3("1,2").is_err());
        assert_eq!(point3("1,2,3").unwrap().z, 3.0);
    }
}
