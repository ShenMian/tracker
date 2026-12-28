use crate::config::{GroupConfig, GroupIdentifier};

/// The `Group` type.
///
/// Type [`Group`] represents a group of satellites.
#[derive(Clone, Eq, Debug)]
pub struct Group {
    label: String,
    identifier: GroupIdentifier,
}

impl Group {
    /// Returns the label.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Returns the group identifier.
    pub fn identifier(&self) -> &GroupIdentifier {
        &self.identifier
    }
}

impl PartialEq for Group {
    fn eq(&self, other: &Self) -> bool {
        self.identifier == other.identifier
    }
}

impl From<GroupConfig> for Group {
    fn from(config: GroupConfig) -> Self {
        Self {
            label: config.label,
            identifier: config.identifier,
        }
    }
}
