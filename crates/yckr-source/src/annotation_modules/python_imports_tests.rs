use super::python_imports::PythonImports;
use super::{Module, assemble, validate_imports};
use std::path::Path;
use yckr_core::failure::Failure;

fn checked(imports: &str) -> Result<(), String> {
    let source = format!("{imports}\n\n@service\nclass ClockService:\n    pass\n");
    validate_imports(Path::new("server/services/ClockService.py"), &source, "py")
        .map_err(|failure| failure.to_string())
}

#[test]
fn a_python_class_file_imports_the_standard_library() {
    for imports in [
        "import time",
        "import urllib.request",
        "import urllib.request as web, json",
        "from datetime import datetime, timedelta",
        "from datetime import (\n    datetime,\n    timedelta,\n)",
        "from collections.abc import Iterable as Items  # a list",
        "from models import Task, Board",
        "from models import Task as Work",
        "import models",
    ] {
        assert_eq!(checked(imports), Ok(()), "{imports}");
    }
}

#[test]
fn text_that_looks_like_an_import_is_not_an_import() {
    let text = "\"\"\"\nfrom the store import nothing\nimport requests\n\"\"\"";
    assert_eq!(checked(text), Ok(()));
}

#[test]
fn a_refused_python_import_names_its_line_and_its_text() {
    for (imports, line, text) in [
        ("import json\nimport requests", 2, "`import requests`"),
        ("import json, requests", 1, "`import json, requests`"),
        ("import json; import requests", 1, "`import requests`"),
        ("from .other import Other", 1, "`from .other import Other`"),
        ("from datetime import *", 1, "`from datetime import *`"),
        ("from __future__ import annotations", 1, "__future__"),
        ("from typing import (\n    Any,\n    Union,\n)", 1, "Union"),
    ] {
        let message = checked(imports).expect_err(imports);
        assert!(message.contains(&format!("Line {line} ")), "{message}");
        assert!(message.contains(text), "{message}");
        assert!(message.contains("YC2101"), "{message}");
    }
}

#[test]
fn one_name_has_one_meaning_in_the_joined_module() {
    let path = Path::new("server/controllers/TasksController.py");
    for (code, valid) in [
        ("import datetime\nfrom datetime import datetime\n", false),
        (
            "import json as text\nfrom string import capwords as text\n",
            false,
        ),
        (
            "from datetime import datetime\nfrom datetime import datetime\n",
            true,
        ),
        ("import urllib.request\nimport urllib.parse\n", true),
        ("from models import *\nfrom helpers import *\n", true),
        (
            "import datetime\nclass A:\n    def now(self):\n        from datetime import datetime\n",
            true,
        ),
    ] {
        let checked = PythonImports::check_joined(path, code);
        assert_eq!(checked.is_ok(), valid, "{code}");
    }
}

#[test]
fn a_name_that_the_models_pass_on_keeps_its_first_meaning() {
    let path = Path::new("server/controllers/TasksController.py");
    let service = "from models import datetime\n\nclass ClockService:\n    pass\n";
    for (models, valid) in [
        ("from datetime import datetime as datetime\n", true),
        ("from datetime import datetime\n", true),
        ("import datetime\nfrom datetime import datetime\n", false),
        ("import time\nclass datetime:\n    pass\n", true),
        (
            "from datetime import datetime\nclass datetime:\n    pass\n",
            false,
        ),
    ] {
        let checked = PythonImports::check_joined(path, &format!("{models}{service}"));
        assert_eq!(checked.is_ok(), valid, "{models}");
    }
}

#[test]
fn a_controller_and_its_service_keep_their_standard_imports() {
    let root = tempfile::tempdir().expect("project");
    let folder = root.path().join("server/services");
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::create_dir_all(root.path().join("server/controllers")).expect("controllers");
    std::fs::write(
        folder.join("ClockService.py"),
        "import time\n\n@service\nclass ClockService:\n    def now(self) -> float:\n        return time.time()\n",
    )
    .expect("service");
    let entry = Path::new("server/controllers/ClockController.py");
    let source = "@request_route(\"/clock\")\n@needs_all\nclass ClockController:\n    clock_service: ClockService\n";
    std::fs::write(root.path().join(entry), source).expect("controller");
    let output = assemble(root.path(), entry, source, "yon")
        .expect("joined source")
        .expect("one module");
    assert!(output.contains("import time"), "{output}");
}

struct ModelNameProject {
    root: tempfile::TempDir,
}

impl ModelNameProject {
    const MODEL: (&'static str, &'static str) = (
        "Counter",
        "from dataclasses import dataclass\n\n\n@dataclass\nclass Counter:\n    title: str\n",
    );
    const DATE_MODEL: (&'static str, &'static str) = (
        "TaskInput",
        "from dataclasses import dataclass\nfrom datetime import datetime as datetime\n\n\n@dataclass\nclass TaskInput:\n    title: str\n",
    );

    fn written(realm: &str, (name, model): (&str, &str), service: &str) -> Self {
        let root = tempfile::tempdir().expect("project");
        let project = Self { root };
        project.write(&format!("{realm}/models/{name}.py"), model);
        let service = format!("{service}\n\n\n@service\nclass ClockService:\n    size: int = 1\n");
        project.write(&format!("{realm}/services/ClockService.py"), &service);
        project
    }

    fn write(&self, name: &str, source: &str) {
        let path = self.root.path().join(name);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, source).expect("source");
    }

    fn controller(&self, imports: &str) -> Result<Option<String>, Failure> {
        let entry = "server/controllers/ClockController.py";
        let source = format!(
            "{imports}\n\n\n@request_route(\"/clock\")\n@public\n@needs_all\nclass ClockController:\n    clock_service: ClockService\n\n    @get_route\n    def get_clock(self) -> dict:\n        return {{}}\n"
        );
        self.write(entry, &source);
        assemble(self.root.path(), Path::new(entry), &source, "yon")
    }

    fn native_service(&self, imports: &str) -> Result<Vec<(std::path::PathBuf, String)>, Failure> {
        let entry = "client/services/TaskService.py";
        let source = format!("{imports}\n\n\n@service\nclass TaskService:\n    size: int = 1\n");
        self.write(entry, &source);
        Module::captured_units(self.root.path(), Path::new(entry))
    }
}

#[test]
fn a_model_class_clashes_with_a_library_name_of_another_file() {
    let project = ModelNameProject::written(
        "server",
        ModelNameProject::MODEL,
        "from models import Counter",
    );
    let message = project
        .controller("from collections import Counter")
        .expect_err("two meanings")
        .to_string();
    assert!(message.contains("YC2101"), "{message}");
    assert!(message.contains("`models.Counter`"), "{message}");
    assert!(message.contains("`collections.Counter`"), "{message}");
}

#[test]
fn a_library_name_that_the_model_files_pass_on_is_compared_by_its_first_import() {
    for (model, imports, valid) in [
        (
            ModelNameProject::DATE_MODEL,
            "from datetime import datetime",
            true,
        ),
        (ModelNameProject::DATE_MODEL, "import datetime", false),
        (
            (
                "Clock",
                "\"\"\"\nclass datetime:\n\"\"\"\nfrom datetime import datetime\n",
            ),
            "from datetime import datetime",
            true,
        ),
        (
            (
                "datetime",
                "from dataclasses import dataclass\nfrom datetime import datetime\n\n\n@dataclass\nclass datetime:\n    year: int\n",
            ),
            "from datetime import datetime",
            false,
        ),
        (
            ModelNameProject::MODEL,
            "from datetime import datetime",
            false,
        ),
        (ModelNameProject::MODEL, "import json", true),
    ] {
        let project = ModelNameProject::written("server", model, "from models import datetime");
        let checked = project.controller(imports);
        let clash = checked
            .as_ref()
            .is_err_and(|failure| failure.to_string().contains("in another. Import it"));
        assert_eq!(
            [checked.is_ok(), clash],
            [valid, !valid],
            "{model:?}{imports}: {checked:?}"
        );
    }
}

#[test]
fn a_native_python_service_compares_the_names_of_the_model_files() {
    let clash = ModelNameProject::written(
        "client",
        ModelNameProject::MODEL,
        "from models import Counter",
    );
    let message = clash
        .native_service("from collections import Counter")
        .expect_err("two meanings")
        .to_string();
    assert!(message.contains("YC2101"), "{message}");
    let passed_on = ModelNameProject::written(
        "client",
        ModelNameProject::DATE_MODEL,
        "from models import datetime",
    );
    let units = passed_on.native_service("from datetime import datetime");
    assert!(units.is_ok(), "{units:?}");
}
