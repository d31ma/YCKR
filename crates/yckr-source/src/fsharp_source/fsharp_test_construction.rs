use super::{FieldNeeds, FsharpView};
use crate::Failure;
use crate::behavior::HttpClientSourceExt;
use std::fmt::Write as _;
use yckr_core::http_client_source::HttpClientSource;

mod fsharp_plain_types;
mod fsharp_test_services;

use fsharp_plain_types::FsharpPlainTypes;
use fsharp_test_services::FsharpTestServices;

pub struct FsharpTestConstruction<'a> {
    unit: &'a str,
    fakes: Vec<(String, String)>,
    clients: Vec<String>,
    plain: Vec<String>,
}

impl<'a> FsharpTestConstruction<'a> {
    const NEEDS: &'static str = "Needs";
    const FAKE: &'static str = "Fake";
    const NO_TYPE: &'static str = "Test.construct needs a class with a declared Needs property.";
    const INDENT: &'static str = "        ";

    pub fn members(unit: &'a str, contents: &str, view: &FsharpView) -> Result<String, Failure> {
        let owners = FieldNeeds::settable_owners(contents, Self::NEEDS);
        let fakes = Self::fakes(unit, contents);
        let plain = FsharpPlainTypes::names(contents);
        let written =
            (!owners.is_empty()).then(|| Self::with_clients((unit, fakes, plain), view, &owners));
        written.transpose().map(Option::unwrap_or_default)
    }

    fn with_clients(
        (unit, fakes, plain): (&'a str, Vec<(String, String)>, Vec<String>),
        view: &FsharpView,
        owners: &[(String, Vec<(String, String)>)],
    ) -> Result<String, Failure> {
        let construction = Self {
            unit,
            fakes,
            clients: Self::clients(view, owners)?,
            plain,
        };
        Ok(construction.written(owners))
    }

    fn fakes(unit: &str, contents: &str) -> Vec<(String, String)> {
        FieldNeeds::marked_properties(contents, Self::FAKE)
            .into_iter()
            .filter(|(owner, _)| owner == unit)
            .flat_map(|(_, fakes)| fakes)
            .collect()
    }

    fn clients(
        view: &FsharpView,
        owners: &[(String, Vec<(String, String)>)],
    ) -> Result<Vec<String>, Failure> {
        let providers = owners
            .iter()
            .flat_map(|(_, needs)| needs.iter().map(|(_, provider)| provider));
        let mut clients = Vec::new();
        for provider in providers {
            let path = HttpClientSource::class_path(view.path(), view.text(), provider)
                .map_err(|failure| view.failure(&failure))?;
            clients.extend(path.map(|_| provider.clone()));
        }
        Ok(clients)
    }

    fn written(&self, owners: &[(String, Vec<(String, String)>)]) -> String {
        let mut members = format!(
            "\ntype {} with\n    member this.construct<'T>() : 'T =\n",
            self.unit
        );
        for (index, (owner, _)) in owners.iter().enumerate() {
            let keyword = ["elif", "if"][usize::from(index == 0)];
            let _ = writeln!(
                members,
                "{}{keyword} typeof<'T> = typeof<{owner}> then\n{}",
                Self::INDENT,
                self.branch(owners, owner)
            );
        }
        let _ = writeln!(
            members,
            "{}else\n{}    invalidOp {}",
            Self::INDENT,
            Self::INDENT,
            Self::quoted(Self::NO_TYPE)
        );
        members
    }

    fn branch(&self, owners: &[(String, Vec<(String, String)>)], owner: &str) -> String {
        let services = FsharpTestServices::new(owners, &self.plain, &self.fakes);
        services.order(owner).map_or_else(
            |message| format!("{}    invalidOp {}", Self::INDENT, Self::quoted(&message)),
            |order| self.construction(owners, owner, &order),
        )
    }

    fn construction(
        &self,
        owners: &[(String, Vec<(String, String)>)],
        owner: &str,
        order: &[String],
    ) -> String {
        let services = FsharpTestServices::new(owners, &self.plain, &self.fakes);
        let locals: String = order
            .iter()
            .enumerate()
            .map(|(position, service)| {
                let arguments = self.arguments(service, services.needs(service), order);
                Self::local_line(position, service, &arguments)
            })
            .collect();
        format!(
            "{locals}{}    box ({owner}({})) :?> 'T",
            Self::INDENT,
            self.arguments(owner, services.needs(owner), order)
        )
    }

    fn local_line(position: usize, service: &str, arguments: &str) -> String {
        format!(
            "{}    let {} = {service}({arguments})\n",
            Self::INDENT,
            Self::local(position)
        )
    }

    fn local(position: usize) -> String {
        format!("built{}", position + 1)
    }

    fn arguments(&self, owner: &str, needs: &[(String, String)], order: &[String]) -> String {
        let values: Vec<String> = needs
            .iter()
            .map(|(name, provider)| {
                let value = self
                    .built(name, provider, order)
                    .unwrap_or_else(|| self.value(owner, name, provider));
                format!("{name} = {value}")
            })
            .collect();
        values.join(", ")
    }

    fn built(&self, name: &str, provider: &str, order: &[String]) -> Option<String> {
        let faked = self.fakes.iter().any(|(fake, _)| fake == name);
        order
            .iter()
            .position(|service| service == provider)
            .filter(|_| !faked)
            .map(Self::local)
    }

    fn value(&self, owner: &str, name: &str, provider: &str) -> String {
        let matching = self
            .fakes
            .iter()
            .any(|(fake, kind)| [fake == name, kind == provider] == [true, true]);
        if !matching {
            let message =
                format!("Test.construct needs a matching typed Fake named {name} for {owner}.");
            return format!("(invalidOp {} : {provider})", Self::quoted(&message));
        }
        let empty = self.empty_fake(name, provider);
        format!("(if isNull (box this.{name}) then {empty} else this.{name})")
    }

    fn empty_fake(&self, name: &str, provider: &str) -> String {
        let client = self.clients.iter().any(|client| client == provider);
        let message = format!("Test.construct needs an assigned Fake named {name}.");
        let choices = [
            format!("invalidOp {}", Self::quoted(&message)),
            format!("{provider}(this.behaviors)"),
        ];
        choices[usize::from(client)].clone()
    }

    fn quoted(text: &str) -> String {
        serde_json::Value::String(text.to_owned()).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::FsharpTestConstruction;
    use crate::fsharp_source::FsharpView;
    use std::path::Path;

    const SOURCE: &str = "[<HTTPClient({\"path\":\"/api\",\"setup\":\"GreetingSetup\"})>]\ntype GreetingClient =\n    [<GetRequest(\"/greeting\")>]\n    abstract read: unit -> Task<BehaviorJSON>\n\n[<Service>]\ntype CounterService() =\n    [<Needs>]\n    member val GreetingClient : GreetingClient = Unchecked.defaultof<GreetingClient> with get, set\n\n    [<Needs>]\n    member val Clock : Clock = Unchecked.defaultof<Clock> with get, set\n\n[<Test(typeof<HelloTestSetup>)>]\ntype CounterServiceTest() =\n    [<Fake>]\n    member val GreetingClient : GreetingClient = Unchecked.defaultof<GreetingClient> with get, set\n";

    fn members(source: &str) -> String {
        let path = Path::new("client/tests/CounterServiceTest.fs");
        let view = FsharpView::tac(path, source);
        FsharpTestConstruction::members("CounterServiceTest", source, &view)
            .unwrap_or_else(|failure| panic!("{failure}"))
    }

    #[test]
    fn an_empty_client_fake_is_bound_to_the_test_context() {
        let members = members(SOURCE);
        assert!(members.contains("type CounterServiceTest with\n    member this.construct<'T>() : 'T =\n        if typeof<'T> = typeof<CounterService> then\n"), "{members}");
        assert!(members.contains("GreetingClient = (if isNull (box this.GreetingClient) then GreetingClient(this.behaviors) else this.GreetingClient)"), "{members}");
    }

    #[test]
    fn a_need_without_a_matching_fake_is_refused_when_constructed() {
        let members = members(SOURCE);
        assert!(members.contains("Clock = (invalidOp \"Test.construct needs a matching typed Fake named Clock for CounterService.\" : Clock)"), "{members}");
        assert!(
            members.contains(
                "invalidOp \"Test.construct needs a class with a declared Needs property.\""
            ),
            "{members}"
        );
    }

    #[test]
    fn a_type_with_primary_constructor_parameters_gets_no_construct_branch() {
        let controller = "[<RequestRoute(\"/stock\")>]\ntype StockController(stock: StockService) =\n    [<Needs>]\n    member val Clock : Clock = Unchecked.defaultof<Clock> with get, set\n\n";
        let members = members(&format!("{controller}{SOURCE}"));
        assert!(!members.contains("StockController"), "{members}");
        assert!(members.contains("typeof<CounterService>"), "{members}");
    }

    const CAR: &str = "[<Service>]\ntype MotionService() =\n    member this.Move() = 1\n\n[<Service>]\ntype CarService() =\n    [<Needs>]\n    member val MotionService : MotionService = Unchecked.defaultof<MotionService> with get, set\n\n[<Service>]\ntype BankService() =\n    [<Needs>]\n    member val CarService : CarService = Unchecked.defaultof<CarService> with get, set\n\n    [<Needs>]\n    member val MotionService : MotionService = Unchecked.defaultof<MotionService> with get, set\n\n";

    fn unit(body: &str) -> String {
        format!("[<Test(typeof<HelloTestSetup>)>]\ntype CounterServiceTest() =\n{body}\n")
    }

    #[test]
    fn needed_services_are_built_once_and_shared_without_any_fake() {
        let members = members(&format!(
            "{CAR}{}",
            unit("    member this.testOne() : unit = ()")
        ));
        assert!(members.contains("typeof<BankService> then\n            let built1 = MotionService()\n            let built2 = CarService(MotionService = built1)\n            box (BankService(CarService = built2, MotionService = built1)) :?> 'T"), "{members}");
    }

    #[test]
    fn a_matching_fake_wins_over_the_real_service() {
        let fake = "    [<Fake>]\n    member val MotionService : MotionService = Unchecked.defaultof<MotionService> with get, set";
        let members = members(&format!("{CAR}{}", unit(fake)));
        assert!(!members.contains("= MotionService()"), "{members}");
        assert!(members.contains("let built1 = CarService(MotionService = (if isNull (box this.MotionService) then invalidOp"), "{members}");
    }

    #[test]
    fn services_that_need_each_other_are_refused_with_the_circle() {
        let circle = "type A() =\n    [<Needs>]\n    member val B : B = Unchecked.defaultof<B> with get, set\n\nand B() =\n    [<Needs>]\n    member val A : A = Unchecked.defaultof<A> with get, set\n\n";
        let members = members(&format!(
            "{circle}{}",
            unit("    member this.testOne() : unit = ()")
        ));
        assert!(members.contains("typeof<A> then\n            invalidOp \"Test.construct cannot build A: A needs B, B needs A. Declare one as a Fake.\""), "{members}");
    }

    #[test]
    fn a_unit_without_needs_gets_no_construct() {
        let plain = "[<Test(typeof<HelloTestSetup>)>]\ntype CounterServiceTest() =\n    member this.testOne() : unit = ()\n";
        assert_eq!(members(plain), "");
    }
}
