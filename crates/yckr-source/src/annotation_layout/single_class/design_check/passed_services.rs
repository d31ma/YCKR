use super::super::duplication::ProjectSource;
use super::passed_property::PassedProperty;
use super::passing_view::PassingView;
use std::collections::BTreeSet;

pub(super) struct PassedServices<'a> {
    views: Vec<PassingView<'a>>,
}

impl<'a> PassedServices<'a> {
    const REALM: &'static str = "client";
    const VIEW_EXTENSION: &'static str = "html";

    pub(super) fn read(sources: &'a [ProjectSource]) -> Self {
        Self {
            views: sources
                .iter()
                .filter(|source| source.realm() == Self::REALM)
                .filter(|source| source.extension() == Self::VIEW_EXTENSION)
                .map(PassingView::read)
                .collect(),
        }
    }

    pub(super) fn used_names(&self, realm: &str, forms: &[String]) -> Vec<&'a str> {
        let own = realm == Self::REALM;
        self.reached(forms)
            .into_iter()
            .filter(|_| own)
            .flat_map(|passed| self.members_of(passed))
            .collect()
    }

    fn reached(&self, forms: &[String]) -> BTreeSet<PassedProperty<'a>> {
        let mut found = BTreeSet::new();
        let mut fresh: BTreeSet<_> = self
            .views
            .iter()
            .flat_map(|view| view.passes(forms))
            .collect();
        while !fresh.is_empty() {
            found.extend(&fresh);
            fresh = &self.passed_on(&fresh) - &found;
        }
        found
    }

    fn passed_on(&self, fresh: &BTreeSet<PassedProperty<'a>>) -> BTreeSet<PassedProperty<'a>> {
        fresh
            .iter()
            .flat_map(|passed| {
                let names = [passed.property.to_owned()];
                self.component_views(passed.component)
                    .flat_map(move |view| view.passes(&names))
            })
            .collect()
    }

    fn members_of(&self, passed: PassedProperty<'a>) -> Vec<&'a str> {
        self.component_views(passed.component)
            .flat_map(|view| view.members_of(passed.property))
            .collect()
    }

    fn component_views(&self, name: &'a str) -> impl Iterator<Item = &PassingView<'a>> {
        self.views
            .iter()
            .filter(move |view| view.is_component(name))
    }
}
