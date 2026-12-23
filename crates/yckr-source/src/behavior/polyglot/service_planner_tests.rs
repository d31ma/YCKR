#![allow(clippy::expect_used)]

use crate::behavior::ServiceRolesExt;
use std::path::Path;

struct ServicePlannerFixture;

impl ServicePlannerFixture {
    const JAVA_SETUP: &'static str = "@TestSetup\nclass BankSetup {\n    static Behaviors.Configuration configure(Behaviors.Execution execution) { return null; }\n}\n";
    const KOTLIN_SETUP: &'static str = "@TestSetup\nclass BankSetup {\n    companion object { fun configure(execution: Behaviors.Execution): Behaviors.Configuration = Behaviors.Configuration() }\n}\n";
    const DART_SETUP: &'static str = "@TestSetup\nclass BankSetup {\n  static BehaviorAdapters configure(BehaviorExecution execution) { return BehaviorAdapters(); }\n}\n";
    const CSHARP_SETUP: &'static str = "[TestSetup]\nclass BankSetup {\n    public static BehaviorAdapters configure(BehaviorExecution execution) { return new BehaviorAdapters(); }\n}\n";
    const RUST_SETUP: &'static str = "#[TestSetup()]\nstruct BankSetup {}\nimpl BankSetup {\n    fn configure(_execution: &BehaviorExecution) -> BehaviorResult<BehaviorConfiguration> { Ok(BehaviorConfiguration::default()) }\n}\n";
    const GO_SETUP: &'static str = "// @TestSetup()\ntype BankSetup struct{}\n\nfunc (BankSetup) Configure(execution *BehaviorExecution) (*BehaviorConfiguration, error) { return NewBehaviorConfiguration(), nil }\n\n";

    fn lower(extension: &str, source: &str) -> String {
        let name = format!("client/tests/BankTest.{extension}");
        let path = Path::new(&name);
        let source = crate::behavior::ServiceRoles::read(path, source)
            .expect("service roles")
            .source;
        crate::behavior::lower(path, &source, "tac")
            .unwrap_or_else(|failure| panic!("{extension}: {failure}"))
            .expect("lowered source")
    }

    fn unit(extension: &str, fake: &str, services: &str) -> String {
        let (setup, test) = match extension {
            "java" => (Self::JAVA_SETUP, "void testReady() {}"),
            "kt" => (Self::KOTLIN_SETUP, "fun testReady() {}"),
            "dart" => (Self::DART_SETUP, "Future<void> testReady() async {}"),
            _ => (Self::CSHARP_SETUP, "void testReady() {}"),
        };
        let marker = if extension == "cs" {
            "[Test(typeof(BankSetup))]"
        } else {
            "@Test(BankSetup)"
        };
        Self::lower(
            extension,
            &format!("{marker}\nclass BankTest {{\n {fake}\n {test}\n}}\n{setup}{services}"),
        )
    }

    fn services(extension: &str) -> String {
        [
            Self::class(extension, "Motion", &[]),
            Self::class(extension, "Car", &["Motion"]),
            Self::class(extension, "Bank", &["Car", "Motion"]),
        ]
        .concat()
    }

    fn circle(extension: &str) -> String {
        [
            Self::class(extension, "A", &["B"]),
            Self::class(extension, "B", &["A"]),
        ]
        .concat()
    }

    fn class(extension: &str, name: &str, needs: &[&str]) -> String {
        let fields: String = needs
            .iter()
            .map(|need| Self::field(extension, need))
            .collect();
        let marker = if extension == "cs" {
            "[Service]"
        } else {
            "@Service"
        };
        format!("{marker}\nclass {name} {{\n{fields}}}\n")
    }

    fn field(extension: &str, need: &str) -> String {
        let name = need.to_ascii_lowercase();
        match extension {
            "java" => format!("    @Needs\n    private final {need} {name};\n"),
            "kt" => format!("    @Needs\n    val {name}: {need}\n"),
            "dart" => format!("    @Needs\n    final {need} {name};\n"),
            _ => format!("    [Needs]\n    private readonly {need} {name};\n"),
        }
    }

    fn rust(fake: &str, services: &str) -> String {
        let source = format!(
            "{}#[Test(BankSetup)]\nstruct BankTest {{\n    behaviors: std::cell::RefCell<Option<BehaviorContext>>,\n{fake}}}\nimpl BankTest {{\n    fn testReady(&self) {{}}\n}}\n{services}",
            Self::RUST_SETUP
        );
        Self::lower("rs", &source)
    }

    fn go(services: &str) -> String {
        let source = format!(
            "{}// @Test(BankSetup)\ntype BankTest struct {{\n\tbehaviors *BehaviorContext\n\t// @Fake()\n\tclock *Clock\n}}\n\nfunc (test *BankTest) TestReady() {{}}\n\ntype Clock struct{{}}\n\n{services}",
            Self::GO_SETUP
        );
        Self::lower("go", &source)
    }
}

#[test]
fn needed_services_are_built_once_and_shared_in_one_construct_call() {
    for (extension, expected) in [
        (
            "java",
            "final Motion built1 = new Motion();\nfinal Car built2 = new Car(built1);\nreturn type.cast(new Bank(built2, built1));",
        ),
        (
            "kt",
            "val built1 = Motion()\nval built2 = Car(built1)\nreturn type.java.cast(Bank(built2, built1))",
        ),
        (
            "dart",
            "final built1 = Motion();\nfinal built2 = Car(built1);\nreturn Bank(built2, built1) as T;",
        ),
        (
            "cs",
            "var built1 = new Motion();\nvar built2 = new Car(built1);\nreturn new Bank(built2, built1) as T",
        ),
    ] {
        let services = ServicePlannerFixture::services(extension);
        let source = ServicePlannerFixture::unit(extension, "", &services);
        assert!(source.contains(expected), "{extension}: {source}");
    }
}

#[test]
fn a_matching_fake_wins_over_the_real_service_at_every_depth() {
    for (extension, fake, built) in [
        ("java", "@Fake\n Motion motion;", "= new Motion()"),
        ("kt", "@Fake\n var motion: Motion? = null", "= Motion()"),
        ("dart", "@Fake\n Motion? motion;", "= Motion()"),
        ("cs", "[Fake]\n public Motion motion;", "= new Motion()"),
    ] {
        let services = ServicePlannerFixture::services(extension);
        let source = ServicePlannerFixture::unit(extension, fake, &services);
        assert!(!source.contains(built), "{extension}: {source}");
        assert!(source.contains("built1 = "), "{extension}: {source}");
        assert!(
            source.contains("Test.construct needs an assigned Fake named motion."),
            "{extension}: {source}"
        );
    }
}

#[test]
fn services_that_need_each_other_are_refused_with_the_circle() {
    for extension in ["java", "kt", "dart", "cs"] {
        let services = ServicePlannerFixture::circle(extension);
        let source = ServicePlannerFixture::unit(extension, "", &services);
        for refusal in [
            "Test.construct cannot build A: A needs B, B needs A. Declare one as a Fake.",
            "Test.construct cannot build B: B needs A, A needs B. Declare one as a Fake.",
        ] {
            assert!(source.contains(refusal), "{extension}: {source}");
        }
    }
}

#[test]
fn a_class_whose_constructor_takes_values_is_not_built() {
    let services = "class Motion {\n    Motion(String name) {}\n}\n@Service\nclass Car {\n    @Needs\n    private final Motion motion;\n}\n";
    let source = ServicePlannerFixture::unit("java", "", services);
    assert!(
        source.contains("Test.construct needs a matching typed Fake named motion for Car."),
        "{source}"
    );
    assert!(!source.contains("new Motion("), "{source}");
}

#[test]
fn rust_services_are_shared_through_one_counted_reference() {
    let services = "#[Service()]\nstruct Motion {}\n#[Service()]\nstruct Car {\n    #[Needs]\n    motion: std::sync::Arc<Motion>,\n}\n#[Service()]\nstruct Bank {\n    #[Needs]\n    car: std::sync::Arc<Car>,\n    #[Needs]\n    motion: std::sync::Arc<Motion>,\n}\n";
    let source = ServicePlannerFixture::rust("", services);
    assert!(
        source.contains("let built1 = std::sync::Arc::new(Motion {}); let built2 = std::sync::Arc::new(Car::new(built1.clone())); Bank::new(built2.clone(), built1.clone())"),
        "{source}"
    );
    let fake = "    #[Fake]\n    motion: std::cell::RefCell<Option<std::sync::Arc<Motion>>>,\n";
    let source = ServicePlannerFixture::rust(fake, services);
    assert!(!source.contains("Arc::new(Motion {})"), "{source}");
    assert!(
        source.contains(
            "let built1 = std::sync::Arc::new(Car::new(self.motion.borrow().clone().expect("
        ),
        "{source}"
    );
}

#[test]
fn go_services_fill_only_empty_fields_and_share_one_value() {
    let services = "type Motion struct{}\n\ntype Car struct {\n\t// @Needs\n\tmotion *Motion\n\t// @Needs\n\tclock *Clock\n}\n\ntype Bank struct {\n\t// @Needs\n\tcar *Car\n\t// @Needs\n\tmotion *Motion\n}\n";
    let source = ServicePlannerFixture::go(services);
    for expected in [
        "built1 := &Motion{}",
        "built2 := &Car{}\n\t\tbuilt2.clock = __tachyon_receiver.clock",
        "if built2.motion == nil {\n\t\t\tbuilt2.motion = built1\n\t\t}",
        "if service.car == nil {\n\t\t\tservice.car = built2\n\t\t}",
        "if service.motion == nil {\n\t\t\tservice.motion = built1\n\t\t}",
    ] {
        assert!(source.contains(expected), "{expected}: {source}");
    }
}

#[test]
fn go_services_that_need_each_other_are_refused_with_the_circle() {
    let services =
        "type A struct {\n\t// @Needs\n\tb *B\n}\n\ntype B struct {\n\t// @Needs\n\ta *A\n}\n";
    let source = ServicePlannerFixture::go(services);
    assert!(
        source.contains("if service.b == nil {\n\t\t\tpanic(\"Test.construct cannot build A: A needs B, B needs A. Declare one as a Fake.\")\n\t\t}"),
        "{source}"
    );
}

#[test]
fn ruby_tests_name_the_real_provider_of_each_needed_field() {
    let source = "#[Test(BankSetup)]\nclass BankTest\n  def test_ready\n  end\nend\n\n#[TestSetup]\nclass BankSetup\n  def self.configure(execution)\n    {}\n  end\nend\n\nclass MotionService\nend\n\nclass CarService\n  #[Needs]\n  attr_reader :motion_service\n\n  # @return [MotionService]\n  #[Needs]\n  attr_reader :engine\n\n  #[Needs]\n  attr_reader :clock\nend\n";
    let source = ServicePlannerFixture::lower("rb", source);
    assert!(
        source.contains(
            "\"CarService\":{\"engine\":\"MotionService\",\"motion_service\":\"MotionService\"}"
        ),
        "{source}"
    );
}

#[test]
fn a_go_test_without_a_fake_builds_the_real_services() {
    let services = "type Motion struct{}\n\ntype Car struct {\n\t// @Needs\n\tmotion *Motion\n}\n";
    let source = ServicePlannerFixture::lower(
        "go",
        &format!(
            "{}// @Test(BankSetup)\ntype BankTest struct {{\n\tbehaviors *BehaviorContext\n}}\n\nfunc (test *BankTest) TestReady() {{}}\n\n{services}",
            ServicePlannerFixture::GO_SETUP
        ),
    );
    assert!(
        source.contains("if service.motion == nil {\n\t\t\tservice.motion = built1\n\t\t}"),
        "{source}"
    );
}
