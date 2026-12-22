use super::{Declaration, Input};
use crate::Failure;
use yckr_core::outgoing_hosts_rule::OutgoingHostsRule;
use yckr_core::plan::Route;

pub(super) struct OutgoingHostsMarker;

impl OutgoingHostsMarker {
    const NAME: &'static str = "changesoutgoinghosts";
    const GROUP: &'static str = "@ChangesOutgoingHosts takes the name of a group from outgoing.runtime in server/application.json, written in quotes, with only lowercase letters and digits, for example @ChangesOutgoingHosts(\"buckets\")";
    const PLACE: &'static str = "@ChangesOutgoingHosts belongs on a @PostRoute, @PutRoute, @PatchRoute or @DeleteRoute method, because it changes the list of outgoing hosts. Remove @ChangesOutgoingHosts or change the route annotation";
    const RETURNS: &'static str = "A @ChangesOutgoingHosts method returns the full new list of hosts of the group: a list of models with host, port and, if needed, networks. Change the return type to a list";
    const GO_RETURNS: &'static str =
        ". In Go it may also return the list and an error, for example ([]Model, error)";

    pub(super) fn is_name(name: &str) -> bool {
        name == Self::NAME
    }

    pub(super) fn read(
        input: &Input<'_>,
        declaration: &Declaration,
    ) -> Result<Option<String>, Failure> {
        declaration
            .annotations
            .iter()
            .find(|annotation| Self::is_name(&annotation.name))
            .map(|annotation| {
                OutgoingHostsRule::group_name(&annotation.arguments)
                    .ok_or_else(|| input.failure(annotation.span.start, Self::GROUP))
            })
            .transpose()
    }

    pub(super) fn check(
        input: &Input<'_>,
        start: usize,
        written: &str,
        group: Option<&str>,
        returns: &str,
    ) -> Result<(), Failure> {
        group.map_or(Ok(()), |_| {
            Self::check_marked(input, start, written, returns)
        })
    }

    pub(super) fn check_access(input: &Input<'_>, route: &Route) -> Result<(), Failure> {
        route
            .changes_outgoing_hosts
            .as_ref()
            .map_or(Ok(()), |_| Self::check_roles(input, route))
    }

    fn check_marked(
        input: &Input<'_>,
        start: usize,
        written: &str,
        returns: &str,
    ) -> Result<(), Failure> {
        Self::refuse_unless(
            OutgoingHostsRule::VERBS.contains(&written),
            input,
            start,
            Self::PLACE,
        )?;
        Self::refuse_unless(
            OutgoingHostsRule::returns_list_in(input.extension, returns),
            input,
            start,
            &Self::returns_message(input.extension),
        )
    }

    fn returns_message(extension: &str) -> String {
        let go_form = OutgoingHostsRule::is_go(extension)
            .then_some(Self::GO_RETURNS)
            .unwrap_or_default();
        format!("{}{go_form}", Self::RETURNS)
    }

    fn check_roles(input: &Input<'_>, route: &Route) -> Result<(), Failure> {
        let message = format!(
            "@ChangesOutgoingHosts needs @Allow with a role on the method '{}' or on its controller class: only callers with that role may change the outgoing hosts. @Public and @SignedIn are not enough",
            route.method
        );
        Self::refuse_unless(
            OutgoingHostsRule::may_change(&route.access),
            input,
            0,
            &message,
        )
    }

    fn refuse_unless(
        allowed: bool,
        input: &Input<'_>,
        at: usize,
        message: &str,
    ) -> Result<(), Failure> {
        allowed
            .then_some(())
            .ok_or_else(|| input.failure(at, message))
    }
}
