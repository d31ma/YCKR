use super::super::duplication::ProjectSource;
use super::access_scan::AccessScan;
use super::passed_property::PassedProperty;
use super::view_tag::ViewTag;

pub(super) struct PassingView<'a> {
    component: Option<String>,
    tags: Vec<ViewTag<'a>>,
    accesses: Vec<(&'a str, &'a str)>,
}

impl<'a> PassingView<'a> {
    const COMPONENTS: &'static str = "client/components/";

    pub(super) fn read(source: &'a ProjectSource) -> Self {
        Self {
            component: Self::component(&source.path),
            tags: ViewTag::read_all(&source.text),
            accesses: AccessScan::read(&source.text).accesses(),
        }
    }

    pub(super) fn is_component(&self, name: &str) -> bool {
        self.component.as_deref() == Some(name)
    }

    pub(super) fn passes(&self, names: &[String]) -> Vec<PassedProperty<'a>> {
        self.tags
            .iter()
            .flat_map(|tag| Self::tag_passes(tag, names))
            .collect()
    }

    pub(super) fn members_of(&self, property: &str) -> Vec<&'a str> {
        self.accesses
            .iter()
            .filter(|(receiver, _)| *receiver == property)
            .map(|(_, name)| *name)
            .collect()
    }

    fn component(path: &str) -> Option<String> {
        let (folder, _) = path.strip_prefix(Self::COMPONENTS)?.rsplit_once('/')?;
        Some(folder.replace('/', "-"))
    }

    fn tag_passes(tag: &ViewTag<'a>, names: &[String]) -> Vec<PassedProperty<'a>> {
        tag.properties
            .iter()
            .filter(|(_, value)| Self::hands_on(value, names))
            .map(|(property, _)| PassedProperty {
                component: tag.name,
                property,
            })
            .collect()
    }

    fn hands_on(value: &str, names: &[String]) -> bool {
        let scan = AccessScan::read(value);
        let accesses = scan.accesses();
        scan.words()
            .into_iter()
            .filter(|word| names.iter().any(|name| name == word))
            .any(|word| Self::is_whole(word, &accesses))
    }

    fn is_whole(word: &str, accesses: &[(&str, &str)]) -> bool {
        accesses
            .iter()
            .all(|(receiver, name)| *receiver != word && *name != word)
    }
}
