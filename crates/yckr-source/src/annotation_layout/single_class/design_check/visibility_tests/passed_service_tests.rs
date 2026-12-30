use super::VisibilityProject;

struct PassedCases;

impl PassedCases {
    const COMPOSER: &'static str = "client/services/ComposerService.go";
    const THREAD_FILE: &'static str = "client/services/ThreadFileService.go";
    const PAGE: &'static str = "client/pages/view.html";
    const UPLOADS: &'static str = "client/components/upload/list/view.html";
    const PANEL: &'static str = "client/components/upload/panel/view.html";
    const UPLOADS_VIEW: &'static str = "<button on:click=\"files.retryUpload('a')\">Retry</button>\n<button on:click=\"files.removeUpload('a')\">Remove</button>\n";

    fn service(name: &str) -> String {
        format!(
            "// @Service\ntype {name} struct{{}}\n\nfunc (service *{name}) RetryUpload(id string) {{\n}}\n\nfunc (service *{name}) RemoveUpload(id string) {{\n}}\n\nfunc (service *{name}) Spare() int {{\n\treturn 1\n}}\n"
        )
    }

    fn unused(views: &[(&str, &str)]) -> Vec<String> {
        let service = Self::service("ComposerService");
        let mut files = vec![(Self::COMPOSER, service.as_str())];
        files.extend_from_slice(views);
        VisibilityProject::names_in(&files, Self::COMPOSER)
    }

    fn unused_when_passed(value: &str) -> Vec<String> {
        let page = format!("<upload-list :files=\"{value}\"></upload-list>\n");
        Self::unused(&[(Self::PAGE, &page), (Self::UPLOADS, Self::UPLOADS_VIEW)])
    }
}

#[test]
fn yc1333_one_shared_view_keeps_the_methods_of_two_passed_services_public() {
    let composer = PassedCases::service("ComposerService");
    let thread_file = PassedCases::service("ThreadFileService");
    let page = "<upload-list :files=\"composer\"></upload-list>\n<upload-list\n  class=\"a > b\"\n  :files='threadFile'\n></upload-list>\n";
    let files = [
        (PassedCases::COMPOSER, composer.as_str()),
        (PassedCases::THREAD_FILE, thread_file.as_str()),
        (PassedCases::PAGE, page),
        (PassedCases::UPLOADS, PassedCases::UPLOADS_VIEW),
    ];
    assert_eq!(VisibilityProject::names(&files), ["Spare", "Spare"]);
}

#[test]
fn yc1333_a_service_passed_on_by_a_component_keeps_its_methods_public() {
    let views = [
        (
            PassedCases::PAGE,
            "<upload-panel :source=\"composer\"></upload-panel>\n",
        ),
        (
            PassedCases::PANEL,
            "<upload-list :files=\"source\"></upload-list>\n",
        ),
        (PassedCases::UPLOADS, PassedCases::UPLOADS_VIEW),
    ];
    assert_eq!(PassedCases::unused(&views), ["Spare"]);
}

#[test]
fn yc1333_a_service_chosen_by_a_condition_keeps_its_methods_public() {
    let unused = PassedCases::unused_when_passed("thread.open ? threadFile : composer");
    assert_eq!(unused, ["Spare"]);
}

#[test]
fn yc1333_a_value_that_is_not_the_service_keeps_no_method_public() {
    let every_method = ["RetryUpload", "RemoveUpload", "Spare"];
    for value in ["composer.files", "thread.composer", "other"] {
        let unused = PassedCases::unused_when_passed(value);
        assert_eq!(unused, every_method, "{value}");
    }
}

#[test]
fn yc1333_a_property_counts_only_in_the_component_that_receives_it() {
    let views = [
        (
            PassedCases::PAGE,
            "<upload-panel :files=\"composer\"></upload-panel>\n",
        ),
        (PassedCases::PANEL, "<p>Ready</p>\n"),
        (PassedCases::UPLOADS, PassedCases::UPLOADS_VIEW),
    ];
    assert_eq!(
        PassedCases::unused(&views),
        ["RetryUpload", "RemoveUpload", "Spare"]
    );
}

#[test]
fn yc1333_a_view_never_keeps_a_server_method_public() {
    let service = PassedCases::service("ComposerService");
    let files = [
        ("server/services/ComposerService.go", service.as_str()),
        (
            PassedCases::PAGE,
            "<upload-list :files=\"composer\"></upload-list>\n",
        ),
        (PassedCases::UPLOADS, PassedCases::UPLOADS_VIEW),
    ];
    assert_eq!(
        VisibilityProject::names_in(&files, "server/"),
        ["RetryUpload", "RemoveUpload", "Spare"]
    );
}
