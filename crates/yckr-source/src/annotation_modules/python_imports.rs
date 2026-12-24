use super::python_import::PythonImport;
use super::python_origins::PythonOrigins;
use std::collections::BTreeMap;
use std::path::Path;
use yckr_core::failure::{Failure, diagnostic, source_span};

pub(super) struct PythonImports;

impl PythonImports {
    const CODE: u16 = 2101;
    const MODELS: &'static str = "models";
    const TYPING: &'static str = "typing";
    const TYPING_NAMES: [&'static str; 6] = [
        "Any",
        "Annotated",
        "Protocol",
        "Final",
        "Optional",
        "ClassVar",
    ];
    const EVERY_NAME: &'static str = "*";
    const HELP: &'static str = "A Python class file may import `models` and the modules of the Python standard library, with each name written out. From `typing` it may import Any, Annotated, Protocol, Final, Optional and ClassVar. Import another package in the entry point.";
    const STANDARD_LIBRARY: &'static str = "abc annotationlib argparse array ast asyncio atexit base64 bdb binascii bisect \
        builtins bz2 cProfile calendar cmath cmd code codecs codeop collections colorsys \
        compileall compression concurrent configparser contextlib contextvars copy \
        copyreg csv ctypes curses dataclasses datetime dbm decimal difflib dis doctest \
        email encodings ensurepip enum errno faulthandler fcntl filecmp fileinput \
        fnmatch fractions ftplib functools gc getopt getpass gettext glob graphlib grp \
        gzip hashlib heapq hmac html http imaplib importlib inspect io ipaddress \
        itertools json keyword linecache locale logging lzma mailbox marshal math \
        mimetypes mmap modulefinder msvcrt multiprocessing netrc numbers operator \
        optparse os pathlib pdb pickle pickletools pkgutil platform plistlib poplib \
        posix pprint profile profiling pstats pty pwd py_compile pyclbr pydoc queue \
        quopri random re readline reprlib resource rlcompleter runpy sched secrets \
        select selectors shelve shlex shutil signal site smtplib socket socketserver \
        sqlite3 ssl stat statistics string stringprep struct subprocess symtable sys \
        sysconfig syslog tabnanny tarfile tempfile termios textwrap threading time \
        timeit tkinter token tokenize tomllib trace traceback tracemalloc tty turtle \
        types unicodedata unittest urllib uuid venv warnings wave weakref webbrowser \
        winreg winsound wsgiref xml xmlrpc zipapp zipfile zipimport zlib zoneinfo";

    pub(super) fn check(path: &Path, source: &str, code: &str) -> Result<(), Failure> {
        PythonImport::read_all(code)
            .iter()
            .find(|import| !Self::is_allowed(import))
            .map_or(Ok(()), |import| Err(Self::refusal(path, source, import)))
    }

    pub(super) fn check_joined(path: &Path, code: &str) -> Result<(), Failure> {
        Self::check_bindings(path, PythonOrigins::read(code).resolved())
    }

    pub(super) fn check_bindings(
        path: &Path,
        bindings: Vec<(String, String)>,
    ) -> Result<(), Failure> {
        let mut owners = BTreeMap::new();
        bindings
            .into_iter()
            .find_map(|binding| Self::other_origin(&mut owners, &binding))
            .map_or(Ok(()), |message| Err(Self::failure(path, (0, 0), &message)))
    }

    fn other_origin(
        owners: &mut BTreeMap<String, String>,
        (name, origin): &(String, String),
    ) -> Option<String> {
        let first = owners
            .entry(name.clone())
            .or_insert_with(|| origin.clone())
            .clone();
        (first != *origin).then(|| {
            format!(
                "The Python files of this entry are joined into one module, and the name '{name}' means `{first}` in one file and `{origin}` in another. Import it in the same way in each file."
            )
        })
    }

    fn is_allowed(import: &PythonImport) -> bool {
        import
            .modules()
            .iter()
            .all(|module| Self::is_allowed_module(import, module))
    }

    fn is_allowed_module(import: &PythonImport, module: &str) -> bool {
        match module {
            Self::MODELS => !import.names().is_empty() || !import.is_renamed(),
            Self::TYPING => Self::has_typing_names(import),
            _ => Self::is_standard(module) && !import.names().contains(&Self::EVERY_NAME),
        }
    }

    fn has_typing_names(import: &PythonImport) -> bool {
        import
            .names()
            .iter()
            .all(|name| Self::TYPING_NAMES.contains(name))
            && !import.is_renamed()
    }

    fn is_standard(module: &str) -> bool {
        let first = module.split('.').next().unwrap_or("");
        Self::STANDARD_LIBRARY
            .split_whitespace()
            .any(|name| name == first)
    }

    fn refusal(path: &Path, source: &str, import: &PythonImport) -> Failure {
        let line = source
            .get(..import.start)
            .unwrap_or("")
            .matches('\n')
            .count()
            + 1;
        let end = import.start + import.text.len();
        let message = format!(
            "Line {line} imports what a Python class file cannot import: `{}`.",
            import.text
        );
        Self::failure(path, (import.start, end), &message)
    }

    fn failure(path: &Path, (start, end): (usize, usize), message: &str) -> Failure {
        Failure::one(diagnostic(
            Failure::yckr_code(Self::CODE),
            message,
            Some(String::from(Self::HELP)),
            source_span(&path.to_string_lossy(), start, end),
        ))
    }
}
