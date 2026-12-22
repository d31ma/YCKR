use crate::native_companion::NativeCompanion;
use crate::page_file_name::PageFileName;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompanionKind {
    Style,
    ClientModule,
    TypeScriptModule,
    Native(NativeCompanion),
}

impl CompanionKind {
    const EXTENSIONS: [(&'static str, Self); 7] = [
        ("css", Self::Style),
        ("js", Self::ClientModule),
        ("ts", Self::TypeScriptModule),
        ("rs", Self::Native(NativeCompanion::Rust)),
        ("swift", Self::Native(NativeCompanion::Swift)),
        ("kt", Self::Native(NativeCompanion::Kotlin)),
        ("cs", Self::Native(NativeCompanion::CSharp)),
    ];

    pub fn from_file_name(name: &str) -> Option<Self> {
        PageFileName::extension(name).and_then(Self::from_extension)
    }

    fn from_extension(extension: &str) -> Option<Self> {
        Self::EXTENSIONS
            .iter()
            .find(|(known, _)| *known == extension)
            .map(|(_, kind)| *kind)
    }
}
