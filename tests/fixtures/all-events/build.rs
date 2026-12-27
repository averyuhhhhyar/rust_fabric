//! Compile a real, neutral subscriber for every validated Fabric event. Keeping
//! this in a fixture lets a new catalog entry join the GameTest automatically.
use fabric_codegen::{Behavior, events};
use std::{env, fmt::Write, fs, path::PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    let events = events();
    let mut source = String::new();
    for (client, function, path) in [
        (false, "common", "fabric::event"),
        (true, "client", "fabric::client::event"),
    ] {
        writeln!(source, "fn {function}() {{").unwrap();
        for event in events.iter().filter(|event| event.client == client) {
            let family = event.family();
            let name = &event.name;
            let mut names = vec!["_"; event.args.len()];
            let reply = match event.behavior {
                Behavior::Notify | Behavior::Ordered => "()",
                Behavior::FirstTriState => "fabric::event::TriState::Default",
                Behavior::StopOnFalse | Behavior::AllTrue => "true",
                Behavior::ModelGeometry | Behavior::ModelOcclusion => {
                    writeln!(
                        source,
                        r#"{path}::{family}::{name}.register({{
                        let seen=std::sync::Once::new();
                        move |_, current| {{
                            seen.call_once(|| println!("RUST_FABRIC_OBSERVED {family}.{name}"));
                            Ok(current)
                        }}
                    }}).unwrap();"#
                    )
                    .unwrap();
                    continue;
                }
                Behavior::StopOnTrue | Behavior::Consume => "false",
                Behavior::FirstNonPass => "fabric::minecraft::InteractionResult::Pass",
                Behavior::ItemFluids => {
                    writeln!(
                        source,
                        r#"{path}::{family}::{name}.register(
                        fabric::content::ItemKey::parse("minecraft:amethyst_shard").unwrap(),{{
                        let seen=std::sync::Once::new();
                        move |_| {{
                            seen.call_once(|| println!("RUST_FABRIC_OBSERVED {family}.{name}"));
                            Ok(None)
                        }}
                    }}).unwrap();"#
                    )
                    .unwrap();
                    continue;
                }
                Behavior::PrepareOffline => {
                    names.truncate(1);
                    "None"
                }
                Behavior::PermissionRequest
                | Behavior::CombinedFluids
                | Behavior::FirstNonNull
                | Behavior::FirstSleepingProblem
                | Behavior::ChainComponent
                | Behavior::ChainText
                | Behavior::FirstAdvancement
                | Behavior::FirstLootTable
                | Behavior::FirstTooltip
                | Behavior::FirstItemStack => "None",
                Behavior::FirstEventResult => "fabric::event::EventResult::Pass",
                Behavior::ChainPosition => {
                    names[3] = "wake";
                    "wake"
                }
                Behavior::ChainDirection => {
                    names[2] = "direction";
                    "direction"
                }
            };
            let args = names.join(", ");
            writeln!(
                source,
                r#"observe!({path}::{family}::{name}, |{args} | {reply}, "{family}.{name}");"#
            )
            .unwrap();
        }
        source.push_str("}\n");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("subscriptions.rs"), source).unwrap();
}
