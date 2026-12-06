use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use windows_permissions::constants::{SeObjectType, SecurityInformation};
use windows_permissions::{LocalBox, SecurityDescriptor, wrappers};

use crate::utils::failed_write::FailedWrite;
use crate::windows_access_list::WindowsAccessList;
use crate::windows_account_id::WindowsAccountId;
use crate::windows_system_program::WindowsSystemProgram;

pub struct WindowsOwnerOnly;

impl WindowsOwnerOnly {
    const READ_CONTROL: u32 = 0x0002_0000;
    const WRITE_DAC: u32 = 0x0004_0000;
    const WRITE_OWNER: u32 = 0x0008_0000;
    const FILE_GENERIC_READ: u32 = 0x0012_0089;
    const FILE_GENERIC_WRITE: u32 = 0x0012_0116;
    const OWNER_ACCESS: u32 = Self::READ_CONTROL
        | Self::WRITE_DAC
        | Self::WRITE_OWNER
        | Self::FILE_GENERIC_READ
        | Self::FILE_GENERIC_WRITE;
    const FOLDER_ACCESS: u32 = Self::READ_CONTROL | Self::WRITE_DAC | Self::WRITE_OWNER;
    const PARENT_ACCESS: u32 = Self::READ_CONTROL;
    const NO_SHARING: u32 = 0;
    const FULL_SHARING: u32 = 0x0000_0007;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const REPARSE_POINT_ATTRIBUTE: u32 = 0x0000_0400;
    const FILE_INHERIT: &'static str = "";
    const FOLDER_INHERIT: &'static str = "OICI";

    pub fn make_folder(path: &Path) -> io::Result<()> {
        Self::require_absolute(path)?;
        let parent = Self::parent_of(path)?;
        let top = Self::parent_of(parent)?;
        Self::require_private_parent(Self::parent_of(top)?)?;
        Self::ensure_private_parent(top)?;
        Self::ensure_private_parent(parent)?;
        Self::create_folder(path)?;
        let mut folder = Self::open_folder(path, Self::FOLDER_ACCESS)?;
        Self::require_plain_folder(path, &folder)?;
        Self::lock(path, &mut folder, Self::FOLDER_INHERIT)?;
        WindowsAccessList::require_owner_only(path, &folder)
    }

    pub fn require_private_folder(path: &Path) -> io::Result<()> {
        Self::require_absolute(path)?;
        let parent = Self::parent_of(path)?;
        let top = Self::parent_of(parent)?;
        Self::require_private_parent(Self::parent_of(top)?)?;
        Self::require_private_parent(top)?;
        Self::require_private_parent(parent)?;
        let folder = Self::open_folder(path, Self::PARENT_ACCESS)?;
        Self::require_plain_folder(path, &folder)?;
        WindowsAccessList::require_owner_only(path, &folder)
    }

    pub fn create_file(path: &Path) -> io::Result<File> {
        Self::require_private_folder(Self::parent_of(path)?)?;
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .access_mode(Self::OWNER_ACCESS)
            .share_mode(Self::NO_SHARING)
            .open(path)?;
        Self::secured_or_removed(path, file)
    }

    pub fn open_for_security(path: &Path) -> io::Result<File> {
        Self::open_folder(path, Self::PARENT_ACCESS)
    }

    fn require_absolute(path: &Path) -> io::Result<()> {
        if path.is_absolute() {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} is not an absolute path (check LOCALAPPDATA), so yckr does not use it",
                path.display()
            ),
        ))
    }

    fn parent_of(path: &Path) -> io::Result<&Path> {
        path.parent()
            .ok_or_else(|| WindowsSystemProgram::failure("the folder has no parent folder"))
    }

    fn secured_or_removed(path: &Path, file: File) -> io::Result<File> {
        Self::secured(path, file).map_err(|error| FailedWrite::cleaned(path, error))
    }

    fn secured(path: &Path, mut file: File) -> io::Result<File> {
        Self::lock(path, &mut file, Self::FILE_INHERIT)?;
        WindowsAccessList::require_owner_only(path, &file)?;
        Ok(file)
    }

    fn ensure_private_parent(path: &Path) -> io::Result<()> {
        Self::create_folder(path)?;
        Self::require_private_parent(path)
    }

    fn require_private_parent(path: &Path) -> io::Result<()> {
        let folder = Self::open_folder(path, Self::PARENT_ACCESS)?;
        Self::require_plain_folder(path, &folder)?;
        WindowsAccessList::require_private_parent(path, &folder)
    }

    fn require_plain_folder(path: &Path, handle: &File) -> io::Result<()> {
        Self::refuse_reparse_point(path, handle)?;
        Self::refuse_non_folder(path, handle)
    }

    fn refuse_non_folder(path: &Path, handle: &File) -> io::Result<()> {
        if handle.metadata()?.is_dir() {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} is not a folder, so yckr cannot keep its files there; remove it and run again",
                path.display()
            ),
        ))
    }

    fn create_folder(path: &Path) -> io::Result<()> {
        fs::create_dir(path).or_else(Self::existing_is_fine)
    }

    fn existing_is_fine(error: io::Error) -> io::Result<()> {
        if error.kind() == io::ErrorKind::AlreadyExists {
            return Ok(());
        }
        Err(error)
    }

    fn open_folder(path: &Path, access: u32) -> io::Result<File> {
        OpenOptions::new()
            .access_mode(access)
            .share_mode(Self::FULL_SHARING)
            .custom_flags(Self::BACKUP_SEMANTICS | Self::OPEN_REPARSE_POINT)
            .open(path)
    }

    fn refuse_reparse_point(path: &Path, handle: &File) -> io::Result<()> {
        let attributes = handle.metadata()?.file_attributes();
        if attributes & Self::REPARSE_POINT_ATTRIBUTE == 0 {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} is a link or junction (a reparse point), and yckr does not follow it; remove it and run again",
                path.display()
            ),
        ))
    }

    fn lock(path: &Path, handle: &mut File, inherit: &str) -> io::Result<()> {
        let outcome =
            panic::catch_unwind(AssertUnwindSafe(|| Self::set_owner_only(handle, inherit)));
        outcome.unwrap_or_else(|_| Err(Self::not_set(path)))
    }

    fn set_owner_only(handle: &mut File, inherit: &str) -> io::Result<()> {
        let account = WindowsAccountId::current()?;
        let descriptor = Self::owner_only_descriptor(&account, inherit)?;
        Self::apply(handle, &descriptor)
    }

    fn owner_only_descriptor(
        account: &str,
        inherit: &str,
    ) -> io::Result<LocalBox<SecurityDescriptor>> {
        format!("O:{account}D:P(A;{inherit};FA;;;{account})").parse()
    }

    fn apply(handle: &mut File, descriptor: &SecurityDescriptor) -> io::Result<()> {
        wrappers::SetSecurityInfo(
            handle,
            SeObjectType::SE_FILE_OBJECT,
            SecurityInformation::Owner
                | SecurityInformation::Dacl
                | SecurityInformation::ProtectedDacl,
            descriptor.owner(),
            None,
            descriptor.dacl(),
            None,
        )
    }

    fn not_set(path: &Path) -> io::Error {
        WindowsSystemProgram::failure(&format!(
            "the owner and access list of {} could not be set",
            path.display()
        ))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::WindowsOwnerOnly;
    use crate::test_folder::TestFolder;
    use crate::windows_access_list::WindowsAccessList;
    use crate::windows_account_id::WindowsAccountId;
    use std::fs::File;
    use std::path::Path;
    use std::process::Command;
    use windows_permissions::constants::{SeObjectType, SecurityInformation};
    use windows_permissions::wrappers;

    const USERS: &str = "S-1-5-32-545";
    const ADMINISTRATORS_OWNER: &str = "O:BA";
    const ADMINISTRATORS: &str = "BA";
    const OWNER_TAG: &str = "O:";
    const GROUP_TAG: &str = "G:";
    const LIST_TAG: &str = "D:";
    const SAMPLE_USER: &str = "S-1-5-21-1-2-3-1000";
    const EXPECT_ELEVATED: &str = "YCKR_TEST_EXPECT_ELEVATED";
    const EXPECTED: &str = "1";

    fn descriptor_text(handle: &File) -> String {
        let descriptor = wrappers::GetSecurityInfo(
            handle,
            SeObjectType::SE_FILE_OBJECT,
            SecurityInformation::Owner | SecurityInformation::Dacl,
        )
        .expect("descriptor");
        descriptor
            .as_sddl()
            .expect("text")
            .to_string_lossy()
            .into_owned()
    }

    fn folder_text(path: &Path) -> String {
        let folder = WindowsOwnerOnly::open_for_security(path).expect("open folder");
        descriptor_text(&folder)
    }

    fn owner_of(text: &str) -> &str {
        let rest = text
            .strip_prefix(OWNER_TAG)
            .expect("descriptor text starts with the owner");
        let end = [GROUP_TAG, LIST_TAG]
            .iter()
            .filter_map(|tag| rest.find(tag))
            .min()
            .unwrap_or(rest.len());
        &rest[..end]
    }

    fn run_when_owned_by_administrators(text: &str, body: impl FnOnce()) {
        let owner = owner_of(text);
        if owner == ADMINISTRATORS {
            body();
            return;
        }
        let me = WindowsAccountId::current().expect("account id");
        assert_eq!(
            owner, me,
            "new items here are owned by neither Administrators nor this user: {text}"
        );
        assert!(
            !elevation_expected(),
            "{EXPECT_ELEVATED} is set, but new items here are owned by this user, not Administrators: {text}"
        );
        eprintln!(
            "skipped: needs the elevated token; new items here are owned by this user ({me}), not Administrators"
        );
    }

    fn elevation_expected() -> bool {
        std::env::var(EXPECT_ELEVATED).is_ok_and(|value| value == EXPECTED)
    }

    fn only_entry_is_for_me(text: &str, inherit: &str) {
        let me = WindowsAccountId::current().expect("account id");
        assert!(text.starts_with(&format!("O:{me}D:P")), "{text}");
        assert_eq!(text.matches('(').count(), 1, "{text}");
        assert!(
            text.ends_with(&format!("(A;{inherit};FA;;;{me})")),
            "{text}"
        );
    }

    fn grant(path: &Path, rights: &str) {
        let output = Command::new("icacls")
            .arg(path)
            .args(["/grant", &format!("*{USERS}:{rights}")])
            .output()
            .expect("icacls");
        assert!(output.status.success(), "icacls: {output:?}");
    }

    fn junction(link: &Path, target: &Path) {
        std::fs::create_dir_all(target).expect("target");
        let output = Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .expect("mklink");
        assert!(output.status.success(), "mklink: {output:?}");
    }

    #[test]
    fn a_made_folder_is_owned_by_this_user_and_only_this_user_has_access() {
        let base = TestFolder::new("owner-folder").expect("base");
        let path = base.path().join("run");
        WindowsOwnerOnly::make_folder(&path).expect("folder");
        only_entry_is_for_me(&folder_text(&path), "OICI");
    }

    #[test]
    fn a_created_file_is_owned_by_this_user_and_only_this_user_has_access() {
        let base = TestFolder::new("owner-file").expect("base");
        let folder_path = base.path().join("run");
        WindowsOwnerOnly::make_folder(&folder_path).expect("folder");
        let file = WindowsOwnerOnly::create_file(&folder_path.join("record.tmp")).expect("file");
        only_entry_is_for_me(&descriptor_text(&file), "");
    }

    #[test]
    fn an_existing_file_is_never_reused() {
        let base = TestFolder::new("owner-existing").expect("base");
        let folder_path = base.path().join("run");
        WindowsOwnerOnly::make_folder(&folder_path).expect("folder");
        let path = folder_path.join("record.tmp");
        std::fs::write(&path, "old").expect("write");
        let error = WindowsOwnerOnly::create_file(&path).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "old");
    }

    #[test]
    fn a_parent_that_other_users_can_write_in_is_refused() {
        let base = TestFolder::new("owner-parent").expect("base");
        grant(base.path(), "(OI)(CI)(W)");
        let error = WindowsOwnerOnly::make_folder(&base.path().join("run")).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains(USERS), "{error}");
        assert!(!base.path().join("run").exists());
    }

    #[test]
    fn a_folder_above_the_parent_that_other_users_can_write_in_is_refused() {
        let base = TestFolder::new("owner-top").expect("base");
        grant(base.path(), "(OI)(CI)(W)");
        let path = base.path().join("run").join("key");
        let error = WindowsOwnerOnly::make_folder(&path).expect_err("refused");
        assert!(error.to_string().contains(USERS), "{error}");
        assert!(!path.exists());
    }

    #[test]
    fn a_folder_that_gave_the_users_group_access_is_made_owner_only() {
        let base = TestFolder::new("owner-repair").expect("base");
        let path = base.path().join("run");
        std::fs::create_dir(&path).expect("folder");
        grant(&path, "(OI)(CI)(R)");
        WindowsOwnerOnly::make_folder(&path).expect("folder");
        only_entry_is_for_me(&folder_text(&path), "OICI");
    }

    #[test]
    fn a_junction_as_the_parent_folder_is_refused() {
        let base = TestFolder::new("owner-junction-run").expect("base");
        junction(&base.path().join("run"), &base.path().join("elsewhere"));
        let error = WindowsOwnerOnly::make_folder(&base.path().join("run").join("key"))
            .expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("reparse point"), "{error}");
        assert!(!base.path().join("elsewhere").join("key").exists());
    }

    #[test]
    fn a_junction_as_the_folder_itself_is_refused() {
        let base = TestFolder::new("owner-junction-key").expect("base");
        std::fs::create_dir(base.path().join("run")).expect("run");
        let path = base.path().join("run").join("key");
        let target = base.path().join("elsewhere");
        junction(&path, &target);
        let before = folder_text(&target);
        let error = WindowsOwnerOnly::make_folder(&path).expect_err("refused");
        assert!(error.to_string().contains("reparse point"), "{error}");
        assert_eq!(folder_text(&target), before);
    }

    #[test]
    fn the_owner_is_read_before_the_group() {
        assert_eq!(
            owner_of(&format!(
                "O:{SAMPLE_USER}G:S-1-5-21-1-2-3-513D:(A;;FA;;;SY)"
            )),
            SAMPLE_USER
        );
    }

    #[test]
    fn the_owner_is_read_before_the_access_list() {
        assert_eq!(
            owner_of(&format!("O:{SAMPLE_USER}D:P(A;;FA;;;SY)")),
            SAMPLE_USER
        );
    }

    #[test]
    fn the_administrators_owner_is_read_as_its_short_name() {
        assert_eq!(owner_of("O:BAG:SYD:(A;;FA;;;BA)"), ADMINISTRATORS);
    }

    #[test]
    #[ignore = "needs the elevated token, where new folders are owned by Administrators"]
    fn a_folder_owned_by_administrators_is_given_to_this_user() {
        let base = TestFolder::new("owner-elevated-folder").expect("base");
        let path = base.path().join("run");
        std::fs::create_dir(&path).expect("folder");
        run_when_owned_by_administrators(&folder_text(&path), || {
            WindowsOwnerOnly::make_folder(&path).expect("folder");
            only_entry_is_for_me(&folder_text(&path), "OICI");
        });
    }

    #[test]
    #[ignore = "needs the elevated token, where new files are owned by Administrators"]
    fn a_file_owned_by_administrators_with_an_entry_for_this_user_is_refused() {
        let base = TestFolder::new("owner-elevated-file").expect("base");
        let path = base.path().join("backend.key");
        std::fs::write(&path, "text").expect("write");
        let file = File::open(&path).expect("open");
        run_when_owned_by_administrators(&descriptor_text(&file), || {
            let error = WindowsAccessList::require_owner_only(&path, &file).expect_err("refused");
            let me = WindowsAccountId::current().expect("account id");
            assert!(error.to_string().contains(&me), "{error}");
        });
    }

    #[test]
    fn a_junction_above_the_parent_is_refused_before_anything_is_made_through_it() {
        let base = TestFolder::new("owner-junction-top").expect("base");
        let target = base.path().join("elsewhere");
        junction(&base.path().join("yckr"), &target);
        let path = base.path().join("yckr").join("run").join("key");
        let error = WindowsOwnerOnly::make_folder(&path).expect_err("refused");
        assert!(error.to_string().contains("reparse point"), "{error}");
        assert!(!target.join("run").exists());
    }

    #[test]
    fn a_folder_above_yckr_that_other_users_can_write_in_is_refused() {
        let base = TestFolder::new("owner-above").expect("base");
        grant(base.path(), "(OI)(CI)(W)");
        let path = base.path().join("yckr").join("run").join("key");
        let error = WindowsOwnerOnly::make_folder(&path).expect_err("refused");
        assert!(error.to_string().contains(USERS), "{error}");
        assert!(!base.path().join("yckr").exists());
    }

    #[test]
    fn a_file_where_the_folder_should_be_is_refused() {
        let base = TestFolder::new("owner-not-folder").expect("base");
        std::fs::create_dir(base.path().join("run")).expect("run");
        let path = base.path().join("run").join("key");
        std::fs::write(&path, "not a folder").expect("file");
        let error = WindowsOwnerOnly::make_folder(&path).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("is not a folder"), "{error}");
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            "not a folder"
        );
    }

    #[test]
    fn no_file_is_made_in_a_folder_that_other_users_can_read() {
        let base = TestFolder::new("owner-file-chain").expect("base");
        let folder_path = base.path().join("run");
        WindowsOwnerOnly::make_folder(&folder_path).expect("folder");
        grant(&folder_path, "(R)");
        let path = folder_path.join("record.tmp");
        let error = WindowsOwnerOnly::create_file(&path).expect_err("refused");
        assert!(error.to_string().contains(USERS), "{error}");
        assert!(!path.exists());
    }

    #[test]
    fn a_relative_folder_path_is_refused() {
        let error = WindowsOwnerOnly::make_folder(Path::new(r"yckr\run\key")).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(
            error.to_string().contains("not an absolute path"),
            "{error}"
        );
    }

    #[test]
    #[ignore = "needs YCKR_TEST_LOCKED_FOLDER: a folder made by the elevated token, owned by Administrators, where this user has read only; run on the limited token"]
    fn a_folder_this_user_cannot_change_is_refused_and_left_as_it_was() {
        let path = std::path::PathBuf::from(
            std::env::var_os("YCKR_TEST_LOCKED_FOLDER").expect("YCKR_TEST_LOCKED_FOLDER"),
        );
        let before = folder_text(&path);
        assert!(before.starts_with(ADMINISTRATORS_OWNER), "{before}");
        assert!(WindowsOwnerOnly::make_folder(&path).is_err());
        assert_eq!(folder_text(&path), before);
    }
}
