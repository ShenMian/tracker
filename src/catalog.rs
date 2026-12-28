use std::collections::{HashMap, HashSet};

use rayon::prelude::*;

use crate::{config::GroupIdentifier, object::Object};

/// Unique NORAD catalog identifier for a satellite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoradId(pub u64);

/// Deduplicated collection of loaded satellite objects grouped by source.
#[derive(Default)]
pub struct SatelliteCatalog {
    objects: HashMap<NoradId, Object>,
    groups: HashMap<GroupIdentifier, Vec<NoradId>>,
}

impl SatelliteCatalog {
    /// Returns the number of unique satellites currently loaded.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns `true` if no satellites are currently loaded.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Returns `true` if a satellite with the given NORAD ID is loaded.
    pub fn contains(&self, id: NoradId) -> bool {
        self.objects.contains_key(&id)
    }

    /// Returns a reference to the satellite with the given NORAD ID.
    pub fn get(&self, id: NoradId) -> Option<&Object> {
        self.objects.get(&id)
    }

    /// Returns an iterator over all loaded satellite objects.
    pub fn iter(&self) -> impl Iterator<Item = (NoradId, &Object)> {
        self.objects.iter().map(|(&id, object)| (id, object))
    }

    /// Returns a parallel iterator over all loaded satellite objects.
    pub fn par_iter(&self) -> impl ParallelIterator<Item = (NoradId, &Object)> {
        self.objects.par_iter().map(|(&id, object)| (id, object))
    }

    /// Inserts or replaces the members belonging to `group`.
    ///
    /// Satellites shared with other loaded groups are deduplicated by
    /// [`NoradId`]. Any objects that are no longer referenced by any group
    /// after the replacement are removed.
    pub fn insert_group(
        &mut self,
        group: GroupIdentifier,
        objects: impl IntoIterator<Item = Object>,
    ) {
        let mut member_ids = Vec::new();
        let mut seen = HashSet::new();

        for object in objects {
            let id = NoradId(object.elements().norad_id);
            if seen.insert(id) {
                member_ids.push(id);
            }
            self.objects.insert(id, object);
        }

        let replaced = self.groups.insert(group, member_ids).is_some();
        if replaced {
            self.prune_orphans();
        }
    }

    /// Removes `group` and drops any satellites not belonging to another group.
    pub fn remove_group(&mut self, group: &GroupIdentifier) {
        if self.groups.remove(group).is_some() {
            self.prune_orphans();
        }
    }

    /// Clears all loaded groups and satellites.
    pub fn clear(&mut self) {
        self.groups.clear();
        self.objects.clear();
    }

    fn prune_orphans(&mut self) {
        let active_ids: HashSet<NoradId> = self.groups.values().flatten().copied().collect();
        self.objects.retain(|id, _| active_ids.contains(id));
    }
}
