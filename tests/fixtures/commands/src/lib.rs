use fabric::{
    ModInitializer, Result,
    server::commands::{self, Command, Context},
};

#[fabric::init(id = "rust-fabric-commands")]
pub struct CommandFixture;

impl ModInitializer for CommandFixture {
    fn on_initialize() {
        commands::register(Command::new("/rf_bulk", bulk).permission("rustfabric:commands.bulk"))
            .unwrap();
    }
}

fn bulk(source: &mut Context<'_, '_>, name: &str, args: &str) -> Result<i32> {
    assert_eq!(name, "/rf_bulk");
    assert!(source.player_id()?.is_none());
    assert!(source.has_permission("rustfabric:commands.bulk")?);
    assert!(!source.dimension()?.is_empty());
    match args {
        "" => {
            println!("rf:server-commands-empty");
            return Ok(1);
        }
        "  space  β" => {
            println!("rf:server-commands-spaces");
            return Ok(1);
        }
        _ => assert_eq!(args, "alpha β  γ"),
    }
    #[cfg(feature = "blocks")]
    exercise_blocks(source)?;
    source.reply("server commands passed", 0x55ff55)?;
    println!("rf:server-commands-ok");
    Ok(1)
}

#[cfg(feature = "blocks")]
fn exercise_blocks(source: &mut Context<'_, '_>) -> Result<()> {
    use fabric::server::blocks::{BlockPos, Edits, Volume};
    let pos = source.position()?;
    let start = BlockPos::new(
        pos.x.floor() as i32,
        pos.y.floor() as i32,
        pos.z.floor() as i32,
    );
    let end = BlockPos::new(start.x + 1, start.y, start.z);
    let region = Volume {
        min: start,
        max: end,
    };
    let old = source.snapshot(region)?;
    let stone = source.block_state("stone")?.unwrap();
    let oak = source.block_state("oak_log[axis=x]")?.unwrap();
    assert_eq!(source.block_name(oak)?, "minecraft:oak_log[axis=x]");
    assert!(source.block_state("invalid:no_such_state")?.is_none());
    let mut edits = Edits::default();
    edits.push(start, stone);
    edits.push(end, oak);
    assert_eq!(source.apply(&edits)?, old);
    assert_eq!(source.snapshot(region)?, [stone.raw(), oak.raw()]);
    assert_eq!(source.apply(&edits)?, [-1, -1]);
    Ok(())
}
