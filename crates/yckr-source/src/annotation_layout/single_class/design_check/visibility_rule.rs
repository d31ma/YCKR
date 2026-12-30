use super::super::duplication::ProjectSource;
use super::class_file::ClassFile;
use super::class_member::ClassMember;
use super::delegate_reach::DelegateReach;
use super::design_problem::DesignProblem;
use super::design_rule::DesignRule;
use super::member_reader::MemberReader;
use super::member_uses::MemberUses;
use super::passed_services::PassedServices;
use super::private_form::PrivateForm;
use super::source_reach::SourceReach;
use super::unused_member::UnusedMember;

pub(super) struct VisibilityRule;

impl VisibilityRule {
    const FOLDERS: [&'static str; 4] = ["services", "delegates", "controllers", "utils"];
    const CLIENT: &'static str = "client/";
    const VIEW_FOLDER: &'static str = "services";
    const KINDS: [&'static str; 2] = ["method", "field"];

    pub(super) fn problems(classes: &[ClassFile], sources: &[ProjectSource]) -> Vec<DesignProblem> {
        Self::unused(classes, sources)
            .iter()
            .map(|(class, member)| Self::problem(class, member))
            .collect()
    }

    pub(super) fn unused_members(
        classes: &[ClassFile],
        sources: &[ProjectSource],
    ) -> Vec<UnusedMember> {
        Self::unused(classes, sources)
            .iter()
            .map(|(class, member)| Self::described(class, member))
            .collect()
    }

    fn unused<'c, 'a>(
        classes: &'c [ClassFile<'a>],
        sources: &[ProjectSource],
    ) -> Vec<(&'c ClassFile<'a>, ClassMember)> {
        let reaches = SourceReach::read_all(sources);
        let delegates = DelegateReach::read(sources);
        let passed = PassedServices::read(sources);
        classes
            .iter()
            .filter(|class| Self::FOLDERS.contains(&class.folder))
            .flat_map(|class| Self::class_unused(class, (&reaches, &delegates, &passed)))
            .collect()
    }

    fn class_unused<'c, 'a>(
        class: &'c ClassFile<'a>,
        (reaches, delegates, passed): (&[SourceReach], &DelegateReach, &PassedServices),
    ) -> Vec<(&'c ClassFile<'a>, ClassMember)> {
        let uses = MemberUses::read(class, reaches, &delegates.delegates_of(class.path), passed);
        MemberReader::public_members(class)
            .into_iter()
            .filter(|member| !uses.contains(&member.name))
            .map(|member| (class, member))
            .collect()
    }

    fn described(class: &ClassFile, member: &ClassMember) -> UnusedMember {
        UnusedMember {
            path: class.path.to_owned(),
            name: member.name.clone(),
            start: class.words.start(member.at),
            field: member.field,
        }
    }

    fn view_name_help(class: &ClassFile) -> String {
        if class.folder != Self::VIEW_FOLDER || !class.path.starts_with(Self::CLIENT) {
            return String::new();
        }
        format!(
            " If a view should read it, check the name in the view: a view reads {} only as `{}` or through a property that receives it, and another name reads nothing.",
            class.name,
            yckr_core::instance_name::instance_name(class.name)
        )
    }

    fn problem(class: &ClassFile, member: &ClassMember) -> DesignProblem {
        let kind = Self::KINDS[usize::from(member.field)];
        let message = format!(
            "The {kind} `{}` in {} is public, but nothing outside {} uses it.",
            member.name, class.name, class.name
        );
        let help = format!(
            "Make it private: {}.{} A member stays public only when the view reads it, another class calls it, or yckr calls it because of an annotation. `yckr --kw migrate fix --write` makes simple cases private for you.",
            PrivateForm::of(class.extension),
            Self::view_name_help(class)
        );
        class.problem(DesignRule::Visibility, member.at, message, help)
    }
}
