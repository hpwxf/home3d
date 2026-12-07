//! Element identifiers: 128 bits written as UUIDs, so that LH3D's GUIDs are kept on import and a second import of
//! the same file finds the same elements (journal/D-005).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An element's identifier.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(u128);

impl Id {
    /// An identifier from its 128 bits.
    #[must_use]
    pub const fn from_u128(bits: u128) -> Self {
        Self(bits)
    }

    /// The identifier's 128 bits.
    #[must_use]
    pub const fn as_u128(self) -> u128 {
        self.0
    }

    /// The last 8 hexadecimal digits of its UUID, as the user reads them on the plan: enough to tell a project's
    /// elements apart, and to find an imported one in its LH3D file, whose GUID ends with them.
    #[must_use]
    pub fn short(self) -> String {
        format!("{:08x}", self.0 & 0xffff_ffff)
    }
}

/// Why a string is not an identifier.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a UUID: `{0}`")]
pub struct ParseIdError(String);

impl FromStr for Id {
    type Err = ParseIdError;

    /// Reads `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`, with or without the braces LH3D writes around it.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || ParseIdError(text.to_owned());
        let inner = text.trim();
        let inner = inner
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
            .unwrap_or(inner);
        let groups: Vec<&str> = inner.split('-').collect();
        if groups.iter().map(|group| group.len()).collect::<Vec<_>>() != [8, 4, 4, 4, 12] {
            return Err(error());
        }
        let hex: String = groups.concat();
        u128::from_str_radix(&hex, 16)
            .map(Self)
            .map_err(|_| error())
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hex = format!("{:032x}", self.0);
        write!(
            f,
            "{}-{}-{}-{}-{}",
            &hex[0..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
        )
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({self})")
    }
}

impl Serialize for Id {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::Id;

    #[test]
    fn reads_lh3d_guids_and_writes_plain_uuids() {
        let id: Id = "{0B252398-df6d-4b98-ab20-d69e40002f7a}".parse().unwrap();
        assert_eq!(id.to_string(), "0b252398-df6d-4b98-ab20-d69e40002f7a");
        assert_eq!(id.to_string().parse::<Id>().unwrap(), id);
    }

    #[test]
    fn rejects_what_is_not_a_uuid() {
        assert!("0b252398df6d4b98ab20d69e40002f7a".parse::<Id>().is_err());
        assert!(
            "{0b252398-df6d-4b98-ab20-d69e40002f7}"
                .parse::<Id>()
                .is_err()
        );
        assert!(
            "zb252398-df6d-4b98-ab20-d69e40002f7a"
                .parse::<Id>()
                .is_err()
        );
    }

    #[test]
    fn serialises_as_a_string() {
        let id = Id::from_u128(1);
        assert_eq!(
            serde_json::to_string(&id).unwrap(),
            "\"00000000-0000-0000-0000-000000000001\""
        );
    }

    #[test]
    fn a_short_identifier_ends_the_guid() {
        let id: super::Id = "{548a074b-0000-4000-8000-1234cafe9e2d}".parse().unwrap();
        assert_eq!(id.short(), "cafe9e2d");
        assert_eq!(super::Id::from_u128(5).short(), "00000005");
    }
}
