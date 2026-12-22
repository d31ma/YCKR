#![allow(clippy::expect_used)]

use crate::behavior::ServiceRolesExt;
use std::path::Path;

struct ReachedUtilityProject {
    root: tempfile::TempDir,
}

impl ReachedUtilityProject {
    const FORMAT: &'static str = "import { BoxUtils } from '/shared/utils/BoxUtils.js';\nclass FormatUtils { static shout(text) { return BoxUtils.wrap(text) + '!'; } }\n";
    const BOX: &'static str = "class BoxUtils { static wrap(text) { return '[' + text + ']'; } }\n";
    const DART_FORMAT: &'static str =
        "class FormatUtils {\n  static String shout(String text) => BoxUtils.wrap(text);\n}\n";
    const DART_BOX: &'static str =
        "class BoxUtils {\n  static String wrap(String text) => '[' + text + ']';\n}\n";

    fn new(files: &[(&str, &str)]) -> Self {
        let root = tempfile::tempdir().expect("project");
        for (name, source) in files {
            let path = root.path().join(name);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            std::fs::write(path, source).expect("source");
        }
        Self { root }
    }

    fn script() -> Self {
        Self::new(&[
            ("client/shared/utils/FormatUtils.js", Self::FORMAT),
            ("client/shared/utils/BoxUtils.js", Self::BOX),
        ])
    }

    fn dart() -> Self {
        Self::new(&[
            ("client/shared/utils/FormatUtils.dart", Self::DART_FORMAT),
            ("client/shared/utils/BoxUtils.dart", Self::DART_BOX),
        ])
    }

    fn composed(&self, entry: &str, service: &str) -> String {
        let path = self.root.path().join(entry);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(&path, service).expect("service");
        let entry = Path::new(entry);
        let roles = crate::behavior::ServiceRoles::read(entry, service).expect("roles");
        super::assemble(self.root.path(), entry, &roles.source, "tac")
            .expect("assembled")
            .unwrap_or_else(|| roles.source.clone())
    }
}

#[test]
fn a_script_service_that_imports_nothing_holds_no_utility() {
    let source = ReachedUtilityProject::script().composed(
        "client/services/BetaService.js",
        "@Service\nexport default class BetaService { count = 2; }\n",
    );
    assert!(!source.contains("class FormatUtils"), "{source}");
    assert!(!source.contains("class BoxUtils"), "{source}");
}

#[test]
fn a_script_service_keeps_imported_utilities_as_modules_through_other_utilities() {
    let source = ReachedUtilityProject::script().composed(
        "client/services/AlphaService.js",
        "import { FormatUtils } from '/shared/utils/FormatUtils.js';\n@Service\nexport default class AlphaService { text = FormatUtils.shout('hi'); }\n",
    );
    assert!(source.contains("/shared/utils/FormatUtils.js"), "{source}");
    assert!(!source.contains("class FormatUtils"), "{source}");
    assert!(!source.contains("class BoxUtils"), "{source}");
}

#[test]
fn two_script_services_that_import_one_utility_both_keep_the_import() {
    let project = ReachedUtilityProject::script();
    let service = |name: &str| {
        format!(
            "import {{ BoxUtils }} from '/shared/utils/BoxUtils.js';\n@Service\nexport default class {name} {{ text = BoxUtils.wrap('a'); }}\n"
        )
    };
    for name in ["FirstService", "SecondService"] {
        let entry = format!("client/services/{name}.js");
        let source = project.composed(&entry, &service(name));
        assert!(source.contains("/shared/utils/BoxUtils.js"), "{source}");
        assert!(!source.contains("class BoxUtils"), "{source}");
        assert!(!source.contains("class FormatUtils"), "{source}");
    }
}

#[test]
fn a_script_service_that_names_a_utility_without_an_import_still_gets_it() {
    let source = ReachedUtilityProject::script().composed(
        "client/services/GammaService.js",
        "@Service\nexport default class GammaService { text = BoxUtils.wrap('a'); }\n",
    );
    assert!(source.contains("class BoxUtils"), "{source}");
    assert!(!source.contains("class FormatUtils"), "{source}");
}

#[test]
fn a_utility_named_only_in_a_comment_or_string_is_not_pulled_in() {
    let source = ReachedUtilityProject::script().composed(
        "client/services/DeltaService.js",
        "@Service\nexport default class DeltaService {\n  // FormatUtils.shout\n  label = 'BoxUtils';\n}\n",
    );
    assert!(!source.contains("class FormatUtils"), "{source}");
    assert!(!source.contains("class BoxUtils"), "{source}");
}

#[test]
fn a_script_utility_with_import_meta_is_imported_only_where_reached() {
    let project = ReachedUtilityProject::new(&[(
        "client/shared/utils/PlaceUtils.js",
        "class PlaceUtils { static here() { return import.meta.url; } }\n",
    )]);
    let source = project.composed(
        "client/services/BetaService.js",
        "@Service\nexport default class BetaService { count = 2; }\n",
    );
    assert!(!source.contains("PlaceUtils"), "{source}");
}

#[test]
fn a_dart_service_gets_the_utilities_it_names_and_what_they_name() {
    let source = ReachedUtilityProject::dart().composed(
        "client/services/AlphaService.dart",
        "@Service()\nclass AlphaService {\n  String text() => FormatUtils.shout('hi');\n}\n",
    );
    assert!(source.contains("class FormatUtils"), "{source}");
    assert!(source.contains("class BoxUtils"), "{source}");
}

#[test]
fn a_dart_service_that_names_no_utility_holds_none() {
    let source = ReachedUtilityProject::dart().composed(
        "client/services/BetaService.dart",
        "@Service()\nclass BetaService {\n  int count() => 2;\n}\n",
    );
    assert!(!source.contains("class FormatUtils"), "{source}");
    assert!(!source.contains("class BoxUtils"), "{source}");
}
