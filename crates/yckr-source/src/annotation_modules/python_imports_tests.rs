use super::python_imports::PythonImports;
use super::{assemble, validate_imports};
use std::path::Path;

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
