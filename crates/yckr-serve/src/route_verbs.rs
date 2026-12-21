use yckr_contracts::HttpMethod;
use yckr_core::plan::Route;
use yckr_core::routing::RouteMethod;

pub struct RouteVerbs;

impl RouteVerbs {
    pub fn allowed(routes: &[&Route]) -> Vec<HttpMethod> {
        let mut verbs: Vec<HttpMethod> = routes
            .iter()
            .filter_map(|route| RouteMethod::parse(&route.verb))
            .flat_map(Self::with_head)
            .collect();
        verbs.push(HttpMethod::Options);
        verbs.sort_by_key(|verb| RouteMethod::name(*verb));
        verbs.dedup();
        verbs
    }

    #[must_use]
    pub fn wanted(method: HttpMethod) -> &'static str {
        RouteMethod::name(Self::answered_as(method))
    }

    #[must_use]
    pub fn wanted_among(method: HttpMethod, routes: &[&Route]) -> &'static str {
        let own = RouteMethod::name(method);
        let declared = routes.iter().any(|route| route.verb == own);
        RouteMethod::name(Self::answered_by(method, declared))
    }

    fn answered_by(method: HttpMethod, declared: bool) -> HttpMethod {
        if declared {
            return method;
        }
        Self::answered_as(method)
    }

    fn with_head(verb: HttpMethod) -> Vec<HttpMethod> {
        if verb == HttpMethod::Get {
            return vec![HttpMethod::Get, HttpMethod::Head];
        }
        vec![verb]
    }

    fn answered_as(method: HttpMethod) -> HttpMethod {
        if method == HttpMethod::Head {
            return HttpMethod::Get;
        }
        method
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(verb: &str) -> Route {
        Route {
            verb: verb.to_owned(),
            ..Route::default()
        }
    }

    #[test]
    fn head_picks_the_head_route_when_there_is_one() {
        let get = route("GET");
        let head = route("HEAD");
        assert_eq!(
            RouteVerbs::wanted_among(HttpMethod::Head, &[&get, &head]),
            "HEAD"
        );
    }

    #[test]
    fn head_falls_back_to_get_without_a_head_route() {
        let get = route("GET");
        assert_eq!(RouteVerbs::wanted_among(HttpMethod::Head, &[&get]), "GET");
    }

    #[test]
    fn other_methods_are_answered_as_themselves() {
        let head = route("HEAD");
        assert_eq!(RouteVerbs::wanted_among(HttpMethod::Post, &[&head]), "POST");
        assert_eq!(RouteVerbs::wanted_among(HttpMethod::Get, &[&head]), "GET");
    }

    #[test]
    fn allow_lists_head_once() {
        let get = route("GET");
        let head = route("HEAD");
        let allowed = RouteVerbs::allowed(&[&get, &head]);
        let heads = allowed
            .iter()
            .filter(|verb| **verb == HttpMethod::Head)
            .count();
        assert_eq!(heads, 1);
        assert_eq!(
            allowed,
            vec![HttpMethod::Get, HttpMethod::Head, HttpMethod::Options]
        );
    }

    #[test]
    fn a_head_route_alone_allows_head_and_options() {
        let head = route("HEAD");
        assert_eq!(
            RouteVerbs::allowed(&[&head]),
            vec![HttpMethod::Head, HttpMethod::Options]
        );
    }
}
