use super::{RestRefusal, RouteMatch};
use std::cmp::Reverse;

pub(super) struct RouteCandidate {
    matching_parts: u32,
    fixed_length: bool,
    parts: usize,
    found: Result<RouteMatch, RestRefusal>,
}

impl RouteCandidate {
    pub(super) const fn fixed(matching_parts: u32, parts: usize, matched: RouteMatch) -> Self {
        Self {
            matching_parts,
            fixed_length: true,
            parts,
            found: Ok(matched),
        }
    }

    pub(super) const fn rest(
        matching_parts: u32,
        parts: usize,
        found: Result<RouteMatch, RestRefusal>,
    ) -> Self {
        Self {
            matching_parts,
            fixed_length: false,
            parts,
            found,
        }
    }

    pub(super) const fn order(&self) -> Reverse<(u32, bool, usize)> {
        Reverse((self.matching_parts, self.fixed_length, self.parts))
    }

    pub(super) fn into_found(self) -> Result<RouteMatch, RestRefusal> {
        self.found
    }
}
