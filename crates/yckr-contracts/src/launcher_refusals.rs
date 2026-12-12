pub struct LauncherRefusals;

impl LauncherRefusals {
    pub const EXIT_CODE: i32 = 2;
    pub const COMBINED_COMMAND: &'static str =
        "`--kw --k` applies to start, serve, dev and preview (and test, doctor)";
    pub const COMBINED_PRODUCTION: &'static str = "`--kw --k` is for local runs only; for production run `yckr --k serve --production --key-file <file>` and `yckr --kw start --backend <url> --key-file <file>`";
    pub const COMBINED_NODE_ENV_PRODUCTION: &'static str = "`--kw --k` is for local runs only, and NODE_ENV=production asks for production; unset NODE_ENV, or for production run `yckr --k serve --production --key-file <file>` and `yckr --kw start --backend <url> --key-file <file>`";
    pub const COMBINED_STATIC: &'static str =
        "`--kw --k preview --static` needs no backend; run `yckr --kw preview --static`";

    #[must_use]
    pub fn backend_already_runs(root: &str, pid: u32) -> String {
        format!(
            "a kyckr backend already runs for {root} (pid {pid}); stop it, or run only `yckr --kw ...`"
        )
    }
}
