pub struct LauncherFlags;

impl LauncherFlags {
    pub const FRONTEND: &'static str = "--kw";
    pub const BACKEND: &'static str = "--k";
    pub const CONTROL: &'static str = "--control";
    pub const CONTROL_PIPES: &'static str = "stdio";
    pub const PORT: &'static str = "--port";
    pub const PRODUCTION: &'static str = "--production";
    pub const STATIC: &'static str = "--static";
    pub const QUIET: &'static str = "--quiet";
    pub const START_LIMIT: &'static str = "--start-limit";
    pub const BACKEND_ADDRESS: &'static str = "--backend";
    pub const KEY_FILE: &'static str = "--key-file";
}
