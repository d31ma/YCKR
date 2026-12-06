use super::app_image_toolchain::AppImageToolchain;
use super::cpp_toolchain::CppToolchain;
use super::gradle_toolchain::GradleToolchain;
use super::home_toolchain::HomeToolchain;
use super::kotlin_toolchain::KotlinToolchain;
use super::swift_toolchain::SwiftToolchain;
use super::webview2_toolchain::Webview2Toolchain;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(super) struct MachineToolchains {
    pub(super) teavm: HomeToolchain,
    pub(super) kotlin: KotlinToolchain,
    pub(super) swift: SwiftToolchain,
    pub(super) emsdk: HomeToolchain,
    pub(super) cpp: CppToolchain,
    pub(super) webview2: Webview2Toolchain,
    pub(super) appimage: AppImageToolchain,
    pub(super) java: HomeToolchain,
    pub(super) groovy: HomeToolchain,
    pub(super) gradle: GradleToolchain,
}
