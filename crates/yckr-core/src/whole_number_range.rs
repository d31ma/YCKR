use crate::type_text::TypeText;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WholeNumberRange {
    least: i128,
    most: i128,
}

impl WholeNumberRange {
    const PLAIN_NAME: &'static str = "a whole number";
    const CONSTANT_PREFIX: &'static str = "const ";
    const TYPE_BREAKS: [char; 15] = [
        '<', '>', '[', ']', '(', ')', '*', '&', '?', ':', ',', '\'', '|', '.', '=',
    ];
    const PAST_UNSIGNED: f64 = 18_446_744_073_709_551_616.0;
    const PAST_SIGNED: f64 = -9_223_372_036_854_775_808.0;
    const FSHARP: &'static str = "fs";

    const WIDTHS: [Self; 9] = [
        Self::signed(8),
        Self::signed(16),
        Self::signed(32),
        Self::signed(64),
        Self::unsigned(8),
        Self::unsigned(16),
        Self::unsigned(32),
        Self::unsigned(64),
        Self::exact_in_a_float(),
    ];
    const GO: [&'static [&'static str]; 9] = [
        &["int8"],
        &["int16"],
        &["int32"],
        &["int64", "int"],
        &["uint8"],
        &["uint16"],
        &["uint32"],
        &["uint64", "uint"],
        &[],
    ];
    const RUST: [&'static [&'static str]; 9] = [
        &["i8"],
        &["i16"],
        &["i32"],
        &["i64", "isize"],
        &["u8"],
        &["u16"],
        &["u32"],
        &["u64", "u128", "usize"],
        &[],
    ];
    const DOTNET: [&'static [&'static str]; 9] = [
        &["sbyte", "SByte"],
        &["short", "int16", "Int16"],
        &["int", "int32", "Int32"],
        &["long", "int64", "Int64"],
        &["byte", "Byte"],
        &["ushort", "uint16", "UInt16"],
        &["uint", "uint32", "UInt32"],
        &["ulong", "uint64", "UInt64"],
        &[],
    ];
    const JVM: [&'static [&'static str]; 9] = [
        &["byte", "Byte"],
        &["short", "Short"],
        &["int", "Int", "Integer"],
        &["long", "Long"],
        &[],
        &[],
        &[],
        &[],
        &[],
    ];
    const CPP: [&'static [&'static str]; 9] = [
        &["int8_t"],
        &["int16_t", "short"],
        &["int32_t", "int"],
        &["int64_t", "long", "long long"],
        &["uint8_t"],
        &["uint16_t", "unsigned short"],
        &["uint32_t", "unsigned", "unsigned int"],
        &["uint64_t", "unsigned long", "unsigned long long", "size_t"],
        &[],
    ];
    const ONE_INT: [&'static [&'static str]; 9] =
        [&[], &[], &[], &["int"], &[], &[], &[], &[], &[]];
    const LUA: [&'static [&'static str]; 9] = [
        &[],
        &[],
        &[],
        &["integer", "Integer"],
        &[],
        &[],
        &[],
        &[],
        &[],
    ];
    const JAVASCRIPT: [&'static [&'static str]; 9] = [
        &[],
        &[],
        &[],
        &[],
        &[],
        &[],
        &[],
        &[],
        &["integer", "bigint"],
    ];
    const NO_WIDTHS: [&'static [&'static str]; 9] = [&[]; 9];

    const fn signed(bits: u32) -> Self {
        let most = (1_i128 << (bits - 1)) - 1;
        Self {
            least: -most - 1,
            most,
        }
    }

    const fn unsigned(bits: u32) -> Self {
        Self {
            least: 0,
            most: (1_i128 << bits) - 1,
        }
    }

    const fn exact_in_a_float() -> Self {
        let most = (1_i128 << f64::MANTISSA_DIGITS) - 1;
        Self { least: -most, most }
    }

    pub const fn signed_64_bits() -> Self {
        Self::signed(64)
    }

    pub fn of(extension: &str, type_text: &str) -> Option<Self> {
        let name = Self::innermost_name(extension, type_text);
        Self::names(extension)
            .iter()
            .position(|names| names.contains(&name))
            .map(|width| Self::WIDTHS[width])
    }

    fn names(extension: &str) -> [&'static [&'static str]; 9] {
        match extension {
            "go" => Self::GO,
            "rs" => Self::RUST,
            "cs" | "fs" => Self::DOTNET,
            "java" | "groovy" | "kt" => Self::JVM,
            "cpp" | "hpp" => Self::CPP,
            "php" | "dart" => Self::ONE_INT,
            "lua" => Self::LUA,
            "ts" | "js" => Self::JAVASCRIPT,
            _ => Self::NO_WIDTHS,
        }
    }

    pub(crate) fn innermost_name<'a>(extension: &str, type_text: &'a str) -> &'a str {
        let last = type_text
            .split(Self::TYPE_BREAKS)
            .map(str::trim)
            .rfind(|part| Self::names_a_type(part))
            .unwrap_or_default()
            .trim_start_matches(Self::CONSTANT_PREFIX);
        Self::without_fsharp_wrapper(extension, last)
    }

    fn names_a_type(part: &str) -> bool {
        ![part.is_empty(), TypeText::NULL_WORDS.contains(&part)].contains(&true)
    }

    fn without_fsharp_wrapper<'a>(extension: &str, name: &'a str) -> &'a str {
        if extension == Self::FSHARP {
            return name.split_whitespace().next().unwrap_or_default();
        }
        name
    }

    pub fn expected(self, value: &Value) -> Option<String> {
        let inside = Self::whole_number(value).map_or_else(
            || !Self::is_past_64_bits(value),
            |number| (self.least..=self.most).contains(&number),
        );
        (!inside).then(|| self.description())
    }

    fn whole_number(value: &Value) -> Option<i128> {
        let unsigned = value.as_u64().map(i128::from);
        unsigned.or_else(|| value.as_i64().map(i128::from))
    }

    fn is_past_64_bits(value: &Value) -> bool {
        value.as_f64().is_some_and(Self::is_whole_past_64_bits)
    }

    fn is_whole_past_64_bits(number: f64) -> bool {
        let past = !(Self::PAST_SIGNED..Self::PAST_UNSIGNED).contains(&number);
        [past, number == Self::PAST_SIGNED].contains(&true)
    }

    pub fn read(self, text: &str) -> Result<Value, String> {
        let number = text
            .parse::<i128>()
            .map_err(|_| String::from(Self::PLAIN_NAME))?;
        self.value(number).ok_or_else(|| self.description())
    }

    fn value(self, number: i128) -> Option<Value> {
        let fits = (self.least..=self.most).contains(&number);
        fits.then(|| Self::json(number)).flatten()
    }

    fn json(number: i128) -> Option<Value> {
        i64::try_from(number)
            .map(Value::from)
            .or_else(|_| u64::try_from(number).map(Value::from))
            .ok()
    }

    fn description(self) -> String {
        format!("{} from {} to {}", Self::PLAIN_NAME, self.least, self.most)
    }
}

#[cfg(test)]
mod tests {
    use super::WholeNumberRange;
    use serde_json::json;

    #[test]
    fn a_range_follows_the_type_name_of_each_language() {
        for (extension, type_text, least, most) in [
            ("go", "uint64", 0, i128::from(u64::MAX)),
            ("go", "*uint8", 0, 255),
            ("go", "[]uint16", 0, 65_535),
            ("go", "int", i128::from(i64::MIN), i128::from(i64::MAX)),
            ("rs", "Option<u32>", 0, i128::from(u32::MAX)),
            ("rs", "Vec<i8>", -128, 127),
            ("cs", "uint?", 0, i128::from(u32::MAX)),
            ("cs", "List<byte>", 0, 255),
            ("fs", "uint16 option", 0, 65_535),
            ("java", "byte", -128, 127),
            ("java", "java.lang.Short", -32_768, 32_767),
            ("php", "?int", i128::from(i64::MIN), i128::from(i64::MAX)),
            (
                "php",
                "int|null",
                i128::from(i64::MIN),
                i128::from(i64::MAX),
            ),
            (
                "dart",
                "List<int>",
                i128::from(i64::MIN),
                i128::from(i64::MAX),
            ),
            (
                "lua",
                "Integer, nil",
                i128::from(i64::MIN),
                i128::from(i64::MAX),
            ),
            (
                "ts",
                "bigint | null",
                -9_007_199_254_740_991,
                9_007_199_254_740_991,
            ),
            (
                "js",
                "integer=",
                -9_007_199_254_740_991,
                9_007_199_254_740_991,
            ),
            ("kt", "List<Short>?", -32_768, 32_767),
            ("cpp", "std::optional<std::uint8_t>", 0, 255),
            ("cpp", "const unsigned int&", 0, i128::from(u32::MAX)),
        ] {
            assert_eq!(
                WholeNumberRange::of(extension, type_text),
                Some(WholeNumberRange { least, most }),
                "{extension} {type_text}"
            );
        }
    }

    #[test]
    fn a_type_without_a_width_has_no_range() {
        for (extension, type_text) in [
            ("ts", "number"),
            ("rb", "Integer"),
            ("py", "int"),
            ("java", "BigInteger"),
            ("go", "string"),
            ("go", ""),
        ] {
            assert_eq!(WholeNumberRange::of(extension, type_text), None);
        }
    }

    #[test]
    fn a_text_is_read_only_inside_its_range() {
        let range = WholeNumberRange::unsigned(8);
        assert_eq!(range.read("0"), Ok(json!(0)));
        assert_eq!(range.read("-0"), Ok(json!(0)));
        assert_eq!(range.read("255"), Ok(json!(255)));
        let refused = Err(String::from("a whole number from 0 to 255"));
        assert_eq!(range.read("-1"), refused);
        assert_eq!(range.read("256"), refused);
        for text in ["1.5", "-1.5", "five", ""] {
            assert_eq!(range.read(text), Err(String::from("a whole number")));
        }
    }

    #[test]
    fn the_widest_unsigned_number_keeps_every_digit() {
        let widest = u64::MAX.to_string();
        assert_eq!(
            WholeNumberRange::unsigned(64).read(&widest),
            Ok(json!(u64::MAX))
        );
    }
}
