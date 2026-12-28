use yckr_contracts::LauncherFlags;

pub struct LaunchArguments {
    pub version: Option<String>,
    pub path: Option<String>,
    pub start_limit: Option<String>,
    pub quiet: bool,
    pub rest: Vec<String>,
}

struct LaunchKeys {
    product: String,
    version: String,
    path: String,
}

impl LaunchArguments {
    const SEPARATOR: &'static str = "--";

    pub fn for_launcher(args: &[String]) -> &[String] {
        Self::split(args).0
    }

    pub fn parse(args: &[String], flag: &str) -> Result<Self, String> {
        let keys = LaunchKeys {
            product: format!("--{flag}"),
            version: format!("--{flag}-version"),
            path: format!("--{flag}-path"),
        };
        let mut parsed = Self {
            version: None,
            path: None,
            start_limit: None,
            quiet: false,
            rest: Vec::new(),
        };
        let (for_launcher, for_product) = Self::split(args);
        let mut iter = for_launcher.iter();
        while let Some(arg) = iter.next() {
            parsed.take(arg, &keys, &mut iter)?;
        }
        parsed.rest.extend_from_slice(for_product);
        Ok(parsed)
    }

    fn split(args: &[String]) -> (&[String], &[String]) {
        let end = args
            .iter()
            .position(|arg| arg == Self::SEPARATOR)
            .unwrap_or(args.len());
        args.split_at(end)
    }

    fn take<'a>(
        &mut self,
        arg: &str,
        keys: &LaunchKeys,
        iter: &mut impl Iterator<Item = &'a String>,
    ) -> Result<(), String> {
        if let Some(value) = Self::value(arg, &keys.version, iter)? {
            return Self::store(&mut self.version, &keys.version, &value);
        }
        if let Some(value) = Self::value(arg, &keys.path, iter)? {
            return Self::store(&mut self.path, &keys.path, &value);
        }
        let limit = LauncherFlags::START_LIMIT;
        if let Some(value) = Self::value(arg, limit, iter)? {
            return Self::store(&mut self.start_limit, limit, &value);
        }
        self.keep(arg, keys);
        Ok(())
    }

    fn value<'a>(
        arg: &str,
        key: &str,
        iter: &mut impl Iterator<Item = &'a String>,
    ) -> Result<Option<String>, String> {
        if arg == key {
            let value = iter.next().ok_or_else(|| format!("{key} needs a value"))?;
            return Ok(Some(value.to_owned()));
        }
        Ok(arg
            .strip_prefix(key)
            .and_then(|tail| tail.strip_prefix('='))
            .map(str::to_owned))
    }

    fn keep(&mut self, arg: &str, keys: &LaunchKeys) {
        if arg == LauncherFlags::QUIET {
            self.quiet = true;
            return;
        }
        let launcher_only =
            arg == keys.product || arg.starts_with(&keys.version) || arg.starts_with(&keys.path);
        if !launcher_only {
            self.rest.push(arg.to_owned());
        }
    }

    fn store(slot: &mut Option<String>, key: &str, value: &str) -> Result<(), String> {
        if value.is_empty() {
            return Err(format!("{key} needs a value"));
        }
        slot.get_or_insert_with(|| value.to_owned());
        Ok(())
    }
}
