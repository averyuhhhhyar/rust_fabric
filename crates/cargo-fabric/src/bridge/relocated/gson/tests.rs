use crate::{
    bridge::{jar, javac, relocated},
    tools::{Tools, run},
};
use anyhow::Result;
use serde_json::json;
use std::{env, fs};

fn settings() -> serde_json::Value {
    json!({
        "java-sources":"bridge",
        "java-provided":["gson"],
        "java-relocated":[{
            "library":"kyori-text-api-3.0.4",
            "gson":"custom-style",
            "packages":{"net.kyori.text":"example.text","net.kyori.minecraft":"example.key"}
        }]
    })
}

#[test]
fn requires_source_and_minecraft_gson() -> Result<()> {
    let mut options = settings();
    assert!(relocated::selection(&options)?.unwrap().gson.is_some());
    options["java-provided"] = json!(["guava"]);
    assert!(relocated::selection(&options).is_err());
    let mut options = settings();
    options["java-classes"] = json!("compiled");
    options.as_object_mut().unwrap().remove("java-sources");
    assert!(relocated::selection(&options).is_err());
    assert!(relocated::check_replacement(&settings(), &jar::Files::new()).is_err());
    Ok(())
}

#[test]
#[ignore = "requires managed JDK 25, Minecraft Gson and both pinned Kyori libraries"]
fn checked_custom_style() -> Result<()> {
    let options = settings();
    let tools = Tools::new(false)?;
    let mut inputs = jar::Files::new();
    relocated::package(&tools, &options, &mut inputs)?;
    assert_eq!(inputs.len(), 91);
    assert!(
        !inputs
            .keys()
            .any(|n| n.contains("StyleSerializer") || n.starts_with("com/google/gson/"))
    );
    let mut cached = jar::Files::new();
    relocated::package(&Tools::new(true)?, &options, &mut cached)?;
    assert_eq!(inputs, cached);
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let jar = javac::stage_classes(root, &inputs)?;
    let provided = tools.java_provided(&options, true, false, std::slice::from_ref(&jar))?;
    let shadow = "com/google/gson/Gson.class".to_string();
    assert!(provided.check_output(std::iter::once(&shadow)).is_err());
    let mut cp = provided.paths;
    cp.push(jar);
    let source = root.join("StyleSerializer.java");
    fs::write(&source, include_str!("StyleSerializer.java"))?;
    run(tools
        .java("javac")?
        .args(["--release", "25", "-proc:none", "-cp"])
        .arg(env::join_paths(&cp)?)
        .arg("-d")
        .arg(root)
        .arg(&source))?;
    let name = "example/text/serializer/gson/StyleSerializer.class";
    let bytes = fs::read(root.join(name))?;
    let classes = jar::Files::from([(name.to_owned(), bytes.clone().into())]);
    relocated::check_replacement(&options, &classes)?;
    for target in ["INSTANCE", "JsonDeserializer", "deserialize", "serialize"] {
        let mut wrong = bytes.clone();
        let pos = wrong
            .windows(target.len())
            .enumerate()
            .find_map(|(index, bytes)| {
                (bytes == target.as_bytes()
                    && (target == "JsonDeserializer" || wrong[index - 1] as usize == target.len()))
                .then_some(index)
            })
            .unwrap();
        wrong[pos] = b'X';
        let wrong = jar::Files::from([(name.to_owned(), wrong.into())]);
        assert!(
            relocated::check_replacement(&options, &wrong).is_err(),
            "{target}"
        );
    }
    cp.push(root.to_owned());
    run(tools
        .java("java")?
        .args(["-Xverify:all", "-cp"])
        .arg(env::join_paths(&cp)?)
        .arg("example.text.serializer.gson.StyleSerializer"))
}
