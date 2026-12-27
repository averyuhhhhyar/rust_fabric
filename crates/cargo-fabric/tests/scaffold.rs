use std::{fs, process::Command};

#[test]
fn creating_a_mod_from_a_hook_cannot_reinitialize_the_parent_repository() {
    let workspace = tempfile::tempdir().unwrap();
    let target = workspace.path().join("example-mod");
    let unrelated = workspace.path().join("caller");
    let git = unrelated.join(".git");
    let caller = git.join("worktrees/linked");
    fs::create_dir_all(&caller).unwrap();
    fs::write(caller.join("commondir"), "../..\n").unwrap();
    let config = "[core]\n\tbare = false\n";
    fs::write(git.join("config"), config).unwrap();

    // Recreate the repository-specific environment that a Git hook passes
    // to cargo. Never change the environment of other tests in the process.
    let result = Command::new(env!("CARGO_BIN_EXE_cargo-fabric"))
        .args(["fabric", "new"])
        .arg(&target)
        .env("GIT_DIR", &caller)
        .env("GIT_COMMON_DIR", &git)
        .env("GIT_WORK_TREE", &unrelated)
        .env("GIT_INDEX_FILE", caller.join("index"))
        .env("GIT_OBJECT_DIRECTORY", git.join("objects"))
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read_to_string(git.join("config")).unwrap(), config);
    assert!(!git.join("objects").exists());
    assert!(!caller.join("HEAD").exists());
    assert!(target.join(".git/HEAD").is_file());
    assert!(target.join(".git/objects").is_dir());
}

#[test]
fn new_init_and_skill_preserve_each_skill_file_independently() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join(".git")).unwrap();
    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_cargo-fabric"))
            .current_dir(root)
            .args(["fabric", "--offline"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    let dir = root.join("my-mod/.agents/skills/cargo-fabric");
    let guide = dir.join("SKILL.md");
    let ui = dir.join("agents/openai.yaml");
    let expected_guide = include_str!("../templates/SKILL.md.in");
    let expected_ui = include_str!("../templates/openai.yaml.in");

    run(&["new", "my-mod"]);
    assert_eq!(fs::read_to_string(&guide).unwrap(), expected_guide);
    assert_eq!(fs::read_to_string(&ui).unwrap(), expected_ui);

    fs::write(&ui, "custom metadata").unwrap();
    fs::remove_file(&guide).unwrap();
    run(&["init", "my-mod"]);
    assert_eq!(fs::read_to_string(&guide).unwrap(), expected_guide);
    assert_eq!(fs::read_to_string(&ui).unwrap(), "custom metadata");

    fs::write(&guide, "custom guide").unwrap();
    run(&["skill", "my-mod"]);
    assert_eq!(fs::read_to_string(&guide).unwrap(), "custom guide");
    assert_eq!(fs::read_to_string(&ui).unwrap(), "custom metadata");

    run(&["skill", "my-mod", "--force"]);
    assert_eq!(fs::read_to_string(guide).unwrap(), expected_guide);
    assert_eq!(fs::read_to_string(ui).unwrap(), expected_ui);
}
