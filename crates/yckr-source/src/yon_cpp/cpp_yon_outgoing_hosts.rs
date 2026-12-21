use super::CppYonRoute;
use crate::Failure;
use crate::tac_cpp::CppAttribute;
use yckr_core::outgoing_hosts_rule::OutgoingHostsRule;
use yckr_core::route_access::RouteAccess;

pub struct CppYonOutgoingHosts;

impl CppYonOutgoingHosts {
    const MARKER: &'static str = "ChangesOutgoingHosts";
    const GROUP: &'static str = "[[ChangesOutgoingHosts]] takes the name of a group from outgoing.runtime in server/application.json, written in quotes, with only lowercase letters and digits, for example [[ChangesOutgoingHosts(\"buckets\")]]";
    const RETURNS: &'static str = "A C++ [[ChangesOutgoingHosts]] method returns the full new list of hosts of the group: a std::vector of models with host, port and, if needed, networks";
    const ROLES: &'static str = "[[ChangesOutgoingHosts]] needs [[Allow]] with a role on the method or on its controller class: only callers with that role may change the outgoing hosts. [[Public]] and [[SignedIn]] are not enough";

    pub fn read(route: &CppYonRoute<'_>, access: &RouteAccess) -> Result<Option<String>, Failure> {
        route
            .member()
            .markers
            .iter()
            .find(|marker| marker.name == Self::MARKER)
            .map(|marker| Self::group(route, access, marker))
            .transpose()
    }

    fn group(
        route: &CppYonRoute<'_>,
        access: &RouteAccess,
        marker: &CppAttribute,
    ) -> Result<String, Failure> {
        Self::refuse_unless(OutgoingHostsRule::may_change(access), route, Self::ROLES)?;
        let returns = route.member().plain_type();
        Self::refuse_unless(
            OutgoingHostsRule::returns_list(&returns),
            route,
            Self::RETURNS,
        )?;
        OutgoingHostsRule::group_name(&marker.arguments).ok_or_else(|| route.failure(Self::GROUP))
    }

    fn refuse_unless(allowed: bool, route: &CppYonRoute<'_>, message: &str) -> Result<(), Failure> {
        allowed.then_some(()).ok_or_else(|| route.failure(message))
    }
}
