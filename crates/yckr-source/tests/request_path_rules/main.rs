#![allow(clippy::expect_used)]

mod language_program;
mod language_tools;
mod path_table;

use language_program::LanguageProgram;
use language_tools::LanguageTools;
use path_table::PathTable;
use yckr_core::java_builtins::JavaBuiltins;
use yckr_core::kotlin_builtins::KotlinBuiltins;
use yckr_core::tool_skip::ToolSkip;
use yckr_source::shared_runtimes::SharedRuntimes;

struct Sources;

impl Sources {
    const DART: &str = include_str!("../../src/behavior/polyglot/dart_runtime.dart");
    const KOTLIN: &str = include_str!("../../src/behavior/polyglot/kotlin_runtime.kt");
    const PHP: &str = include_str!("../../src/behavior/polyglot/php_runtime.php");
    const PYTHON: &str = include_str!("../../src/behavior/polyglot/python_runtime.py");
    const RUST: &str = include_str!("../../src/behavior/polyglot/rust_runtime.rs");
    const RUST_STORAGE: &str = include_str!("../../src/behavior/polyglot/rust_storage.rs");
    const CPP: &[&str] = &[
        include_str!("../../src/tac_cpp/yckr/includes.hpp"),
        "#include <fstream>\n#include <iostream>",
        include_str!("../../src/tac_cpp/yckr/json.hpp"),
        include_str!("../../src/tac_cpp/yckr/task.hpp"),
        include_str!("../../src/tac_cpp/yckr/checks.hpp"),
        include_str!("../../src/tac_cpp/yckr/convert.hpp"),
        include_str!("../../src/tac_cpp/yckr/memory_entities.hpp"),
        include_str!("../../src/tac_cpp/yckr/test_host.hpp"),
        include_str!("../../src/tac_cpp/yckr/behaviors.hpp"),
        include_str!("../../src/tac_cpp/yckr/store.hpp"),
        include_str!("../../src/tac_cpp/yckr/settings.hpp"),
        include_str!("../../src/tac_cpp/yckr/http.hpp"),
        include_str!("../fixtures/request_paths/rules.cpp"),
    ];
    const PROJECT: &str = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net$(BundledNETCoreAppTargetFrameworkVersion)</TargetFramework><ImplicitUsings>disable</ImplicitUsings><Nullable>disable</Nullable><EnableDefaultCompileItems>true</EnableDefaultCompileItems></PropertyGroup></Project>";

    fn filled(runtime: &str, texts: &[&str]) -> String {
        let named = texts.iter().fold(runtime.to_owned(), |text, name| {
            text.replace(name, "\"rules\"")
        });
        Self::without_sections(&named)
    }

    fn without_sections(runtime: &str) -> String {
        [
            "CONFIGURATIONS",
            "ENTITIES",
            "EVICTIONS",
            "PROPERTIES",
            "VALUES",
            "SELECTIONS",
            "VALIDATIONS",
            "TYPES",
        ]
        .iter()
        .fold(runtime.to_owned(), |text, name| {
            text.replace(&format!("__TAC_BEHAVIOR_{name}__"), "")
                .replace(&format!("__{name}__"), "")
        })
    }

    fn go() -> String {
        [
            SharedRuntimes::GO_BEHAVIOR,
            &SharedRuntimes::GO_STORAGE.replace("package main\n", ""),
            &SharedRuntimes::GO_BROWSER_HTTP.replace("package main\n", ""),
        ]
        .concat()
    }

    fn php() -> String {
        Self::PHP
            .replace("__BEHAVIOR_CONFIGURATIONS__", "")
            .replace("__BEHAVIOR_CONSTRUCTORS__", "")
    }

    fn native(runtime: &str) -> String {
        let names = [
            "__TAC_BEHAVIOR_MODULE__",
            "__TAC_BEHAVIOR_ENVIRONMENT__",
            "__TAC_BEHAVIOR_REGISTRY__",
        ];
        Self::filled(runtime, &names)
    }
}

#[test]
fn the_missing_language_tools_are_counted_and_named() {
    let missing = LanguageTools::missing();
    println!("{}", LanguageTools::summary(&missing));
    missing.into_iter().for_each(ToolSkip::report);
}

#[test]
fn the_summary_holds_the_count_and_the_name_of_each_missing_tool() {
    assert_eq!(
        LanguageTools::summary(&["lua", "php"]),
        "language tools: 11 found, 2 missing [lua, php]"
    );
    assert_eq!(
        LanguageTools::summary(&[]),
        "language tools: 13 found, 0 missing []"
    );
}

#[test]
fn javascript_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("node", &PathTable::lines()) else {
        return;
    };
    let driver = include_str!("../fixtures/request_paths/rules.cjs");
    program.file("rules.cjs", &[SharedRuntimes::BEHAVIOR_JAVASCRIPT, driver]);
    program.check("node", &["rules.cjs"]);
}

#[test]
fn rust_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("rustc", &PathTable::lines()) else {
        return;
    };
    let driver = include_str!("../fixtures/request_paths/rules.rs");
    program.file("rules.rs", &[Sources::RUST, Sources::RUST_STORAGE, driver]);
    program.run(
        "rustc",
        &["--edition", "2024", "rules.rs", "-o", "rules.exe"],
    );
    program.check_built("rules.exe");
}

#[test]
fn go_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("go", &PathTable::lines()) else {
        return;
    };
    program.file("go.mod", &["module rules\n\ngo 1.27\n"]);
    program.file("runtime.go", &[&Sources::go()]);
    let driver = include_str!("../fixtures/request_paths/rules.go");
    program.file("rules.go", &[driver]);
    program.check("go", &["run", "."]);
}

#[test]
fn java_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("java", &PathTable::lines()) else {
        return;
    };
    let runtime = Sources::without_sections(SharedRuntimes::JAVA_BEHAVIOR);
    let driver = include_str!("../fixtures/request_paths/rules.java");
    program.file("Rules.java", &[driver, &runtime, JavaBuiltins::NONE]);
    program.check("java", &["Rules.java"]);
}

#[test]
fn kotlin_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("kotlinc", &PathTable::lines()) else {
        return;
    };
    let runtime = Sources::without_sections(Sources::KOTLIN);
    let driver = include_str!("../fixtures/request_paths/rules.kt");
    program.file("rules.kt", &[driver, &runtime, KotlinBuiltins::NONE]);
    program.run(
        "kotlinc",
        &["rules.kt", "-include-runtime", "-d", "rules.jar"],
    );
    program.check("java", &["-jar", "rules.jar"]);
}

#[test]
fn swift_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("swiftc", &PathTable::lines()) else {
        return;
    };
    let runtime = Sources::native(SharedRuntimes::SWIFT_BEHAVIOR);
    let driver = include_str!("../fixtures/request_paths/rules.swift");
    let parts = [
        "import Foundation",
        &runtime,
        SharedRuntimes::SWIFT_LOCK,
        SharedRuntimes::SWIFT_PLATFORM,
        driver,
    ];
    program.file("rules.swift", &parts);
    program.run(
        "swiftc",
        &["-parse-as-library", "rules.swift", "-o", "rules.exe"],
    );
    program.check_built("rules.exe");
}

#[test]
fn dart_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("dart", &PathTable::lines()) else {
        return;
    };
    let runtime = Sources::native(Sources::DART);
    let driver = include_str!("../fixtures/request_paths/rules.dart");
    program.file(
        "rules.dart",
        &["import 'dart:io' as behavior_io;", &runtime, driver],
    );
    program.check("dart", &["run", "rules.dart"]);
}

#[test]
fn csharp_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("dotnet", &PathTable::lines()) else {
        return;
    };
    let runtime = Sources::native(SharedRuntimes::CSHARP_BEHAVIOR);
    let driver = include_str!("../fixtures/request_paths/rules.cs");
    let parts = [
        &runtime,
        SharedRuntimes::CSHARP_BROWSER_HTTP,
        SharedRuntimes::CSHARP_BROWSER_HTTP_ADAPTER,
        SharedRuntimes::CSHARP_HTTP_REVALIDATION,
        driver,
    ];
    program.file("Rules.cs", &parts);
    program.file("Rules.csproj", &[Sources::PROJECT]);
    program.check("dotnet", &["run", "--disable-build-servers"]);
}

#[test]
fn python_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("python3", &PathTable::lines()) else {
        return;
    };
    let driver = include_str!("../fixtures/request_paths/rules.py");
    program.file("rules.py", &[Sources::PYTHON, driver]);
    program.check("python3", &["rules.py"]);
}

#[test]
fn ruby_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("ruby", &PathTable::lines()) else {
        return;
    };
    let driver = include_str!("../fixtures/request_paths/rules.rb");
    program.file("rules.rb", &[SharedRuntimes::RUBY_BEHAVIOR, driver]);
    program.check("ruby", &["rules.rb"]);
}

#[test]
fn php_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("php", &PathTable::lines()) else {
        return;
    };
    let driver = include_str!("../fixtures/request_paths/rules.php");
    program.file("rules.php", &["<?php", &Sources::php(), driver]);
    program.check("php", &["rules.php"]);
}

#[test]
fn lua_writes_request_paths_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("lua", &PathTable::lines()) else {
        return;
    };
    let driver = include_str!("../fixtures/request_paths/rules.lua");
    program.file(
        "rules.lua",
        &[
            SharedRuntimes::LUA_JSON,
            SharedRuntimes::LUA_BEHAVIOR,
            driver,
        ],
    );
    program.check("lua", &["rules.lua"]);
}

#[test]
fn cpp_writes_path_values_by_the_shared_table() {
    let Some(program) = LanguageProgram::new("clang++", &PathTable::value_lines()) else {
        return;
    };
    program.file("rules.cpp", Sources::CPP);
    program.run("clang++", &["-std=c++20", "rules.cpp", "-o", "rules.exe"]);
    program.check_built("rules.exe");
}
