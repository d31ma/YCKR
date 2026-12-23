use super::{Input, Marker, Registration, clients, injected_field, parameters};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

pub(super) struct TestProviders<'a> {
    input: &'a Input<'a>,
    markers: &'a [Marker],
    names: BTreeSet<String>,
}

impl<'a> TestProviders<'a> {
    const TEST: &'static str = "test";
    const SETUP: &'static str = "configuration";
    const FIELD_MARKERS: [&'static str; 2] = ["Needs", "Named"];
    pub(super) const LINKS: &'static str = "providers";
    pub(super) const PROVIDED: &'static str = "provided";

    pub(super) fn link(
        input: &'a Input<'a>,
        markers: &'a [Marker],
        registrations: &mut [Registration],
    ) {
        if registrations.iter().any(Self::is_test) {
            Self::new(input, markers, registrations).link_all(registrations);
        }
    }

    fn new(input: &'a Input<'a>, markers: &'a [Marker], registrations: &[Registration]) -> Self {
        let names = registrations
            .iter()
            .filter(|item| !Self::is_test(item))
            .filter(|item| !item.data.contains_key(Self::SETUP))
            .map(|item| item.name.clone())
            .collect();
        Self {
            input,
            markers,
            names,
        }
    }

    fn is_test(item: &Registration) -> bool {
        item.data.contains_key(Self::TEST)
    }

    fn link_all(&self, registrations: &mut [Registration]) {
        let links: Vec<_> = registrations.iter().map(|item| self.links(item)).collect();
        let provided: BTreeSet<String> = links
            .iter()
            .flat_map(|links| links.values().filter_map(Value::as_str))
            .map(str::to_owned)
            .collect();
        for (item, links) in registrations.iter_mut().zip(links) {
            Self::record(item, links, &provided);
        }
    }

    fn record(item: &mut Registration, links: Map<String, Value>, provided: &BTreeSet<String>) {
        if !links.is_empty() {
            item.data.insert(Self::LINKS.to_owned(), links.into());
        }
        if provided.contains(&item.name) {
            item.data.insert(Self::PROVIDED.to_owned(), true.into());
        }
    }

    fn links(&self, item: &Registration) -> Map<String, Value> {
        let types = self.field_types(item);
        item.constructor
            .iter()
            .flatten()
            .filter_map(|field| Some((field.clone(), self.provider(item, &types, field)?.into())))
            .collect()
    }

    fn field_types(&self, item: &Registration) -> Vec<(String, String)> {
        let body = item.open + 1..item.close;
        let written = crate::yon::required_fields(self.input.path, self.input.source, body);
        self.documented_types(item)
            .into_iter()
            .chain(written.unwrap_or_default())
            .filter(|(_, kind)| !kind.is_empty())
            .collect()
    }

    fn documented_types(&self, item: &Registration) -> Vec<(String, String)> {
        self.markers
            .iter()
            .filter(|marker| (item.open..item.close).contains(&marker.span.start))
            .filter(|marker| Self::FIELD_MARKERS.contains(&marker.name.as_str()))
            .filter_map(|marker| Some((injected_field(self.input, marker).ok()?, marker)))
            .flat_map(|(field, marker)| {
                [marker.span.start, marker.target].map(|at| (field.clone(), self.documented(at)))
            })
            .collect()
    }

    fn documented(&self, at: usize) -> String {
        parameters::documented_field_type(self.input.source, &self.input.code, at)
    }

    fn provider(
        &self,
        item: &Registration,
        types: &[(String, String)],
        field: &str,
    ) -> Option<String> {
        let kind = types.iter().find(|(name, _)| name == field);
        let qualifier = item
            .data
            .get("qualifiers")
            .and_then(|qualifiers| qualifiers.get(field))
            .and_then(Value::as_str);
        let kind = kind.map_or("", |(_, kind)| kind);
        match clients::matching_providers(&self.names, qualifier, kind, field).as_slice() {
            [provider] => Some((*provider).clone()),
            _ => None,
        }
    }
}
