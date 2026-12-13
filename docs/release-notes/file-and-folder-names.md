# File and folder names

- The project settings file is `.yckrrc`. The old file `.tachyonrc` is not read. Rename it by hand.
- The download cache is `Library/Caches/Yckr` on macOS, `%LOCALAPPDATA%\Yckr\Cache` on Windows and `$XDG_CACHE_HOME/yckr` (or `~/.cache/yckr`) on Linux. The old `Tachyon` and `tachyon` cache folders are not read and not moved. You may delete them.
- A native app with no name is called `YckrApp`, and its default application id starts with `dev.yckr.`.
- The old manifest member `tachyon` is no longer read. Use `tac.application`.
