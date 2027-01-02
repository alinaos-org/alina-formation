//! Where repositories sit, what a goal may do in them, and what is said.
use super::*;

fn member(at: &str, role: Role) -> Member {
    Member {
        at: at.into(),
        role,
        identity: String::new(),
        base: "b".repeat(40),
        branch: None,
        tree: "c".repeat(40),
        closed: vec![],
    }
}

fn placed(all: &[(&str, &str)]) -> Vec<String> {
    let all: Vec<_> = all
        .iter()
        .map(|(root, name)| (PathBuf::from(root), (*name).to_owned()))
        .collect();
    arrange(&all).unwrap()
}

#[test]
fn repositories_sit_side_by_side_and_keep_their_names_apart() {
    assert_eq!(placed(&[("/w/api", "api")]), [""]);
    assert_eq!(
        placed(&[("/w/api", "api"), ("/w/web", "web")]),
        ["api", "web"]
    );
    assert_eq!(
        placed(&[("/w/api", "api"), ("/x/API", "API")]),
        ["api", "API-2"]
    );
}

#[test]
fn a_repository_inside_another_stays_where_it_is() {
    assert_eq!(
        placed(&[("/w/app", "app"), ("/w/app/plugins/one", "one")]),
        ["", "plugins/one"]
    );
    let three = [
        ("/w/app", "app"),
        ("/w/app/plugins/one", "one"),
        ("/w/web", "web"),
    ];
    assert_eq!(placed(&three), ["app", "app/plugins/one", "web"]);
    // The first repository may be the one inside.
    assert_eq!(
        placed(&[("/w/app/lib", "lib"), ("/w/app", "app")]),
        ["lib", ""]
    );
}

#[test]
fn a_folders_name_is_made_plain() {
    assert_eq!(folder_name(Path::new("/w/My App!")), "My-App");
    assert_eq!(folder_name(Path::new("/w/.dots")), "dots");
    assert_eq!(folder_name(Path::new("/w/日本")), "repository");
}

#[test]
fn a_path_belongs_to_the_closest_repository() {
    assert_eq!(below("api", "api/src"), Some("src"));
    assert_eq!(below("api", "apiary/src"), None);
    assert_eq!(below("", "src"), Some("src"));
    assert_eq!(below("api", "api"), Some(""));
}

#[test]
fn only_open_repositories_may_change() {
    let mut api = member("api", Role::Change);
    api.closed = vec!["secrets".into()];
    let all = [
        api,
        member("web", Role::Read),
        member("api/vendor/lib", Role::Pinned),
    ];
    assert_eq!(barred(&all, "api/src/x.rs"), None);
    assert!(barred(&all, "api/secrets/key").unwrap().contains("closed"));
    assert!(
        barred(&all, "api/.gitmodules")
            .unwrap()
            .contains("come from")
    );
    assert!(barred(&all, "web/x.ts").unwrap().contains("reads"));
    assert!(
        barred(&all, "api/vendor/lib/x")
            .unwrap()
            .contains("submodule")
    );
    assert!(barred(&all, "README.md").unwrap().contains("none of this"));
    // One plain repository has no rules of this kind.
    assert_eq!(barred(&[], "README.md"), None);
}

#[test]
fn a_policy_carries_the_limits_of_its_copy_once() {
    let all = [
        member("api", Role::Change),
        member("web", Role::Change),
        member("docs", Role::Read),
    ];
    let one = bound(&all, &Policy::default()).unwrap();
    assert_eq!(one.allow, ["api", "web"]);
    assert_eq!(one.deny, ["docs"]);
    assert_eq!(bound(&all, &one).unwrap(), one);
    let narrow = Policy {
        allow: vec!["web/src".into()],
        ..Policy::default()
    };
    assert_eq!(bound(&all, &narrow).unwrap().allow, ["web/src"]);
    let lost = Policy {
        allow: vec!["src".into()],
        ..Policy::default()
    };
    assert!(
        bound(&all, &lost)
            .unwrap_err()
            .to_string()
            .contains("api, web")
    );
    assert_eq!(bound(&[], &lost).unwrap(), lost);
    // A project of one repository keeps its top open.
    let single = [member("", Role::Change), member("lib", Role::Pinned)];
    let open = bound(&single, &Policy::default()).unwrap();
    assert!(open.allow.is_empty() && open.deny == ["lib", ".gitmodules"]);
}

#[test]
fn a_model_hears_what_each_folder_is() {
    assert_eq!(told(&[]), "");
    let text = told(&[
        member("api", Role::Change),
        member("web", Role::Change),
        member("docs", Role::Read),
        member("api/lib", Role::Pinned),
    ]);
    for part in [
        "api, web",
        "read and tested",
        "docs",
        "submodules",
        "api/lib",
    ] {
        assert!(text.contains(part), "{text}");
    }
}

#[test]
fn what_was_cut_off_is_said_in_full() {
    let cut = Unfinished {
        branch: "formation/x".into(),
        with: vec!["api".into()],
        without: vec!["web".into(), "docs".into()],
    };
    assert_eq!(
        cut.said(),
        "Adding branch formation/x was interrupted. It is in the repository api and not in the repositories web and docs. Add it again to finish, or take it back."
    );
}

#[test]
fn a_large_repository_does_not_hide_the_others() {
    let all = [member("api", Role::Change), member("web", Role::Change)];
    let mut names: Vec<String> = (0..50).map(|i| format!("api/{i:02}")).collect();
    names.extend((0..3).map(|i| format!("web/{i}")));
    let kept = share(&all, names.clone(), 10);
    assert_eq!(kept.len(), 10);
    assert_eq!(kept.iter().filter(|n| n.starts_with("web/")).count(), 3);
    assert_eq!(share(&all, names.clone(), 100).len(), 53);
    assert_eq!(share(&[], names, 10).last().unwrap(), "api/09");
}
