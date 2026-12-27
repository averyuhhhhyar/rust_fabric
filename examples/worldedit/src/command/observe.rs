// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keep the actual command inside the server's synchronous dispatch. The
//! observer token never escapes the invocation, even for a nested command.
use super::Context;
use fabric::{
    Result,
    java::{JObject, JString, Java},
};

#[fabric::java_method(
    class = "com.sk89q.worldedit.util.eventbus.CommandDispatch",
    descriptor = "(Lnet/minecraft/commands/CommandSourceStack;Ljava/lang/String;)Lcom/sk89q/worldedit/util/eventbus/CommandDispatch;"
)]
fn begin<'a>(
    java: &mut Java<'_, 'a>,
    source: &JObject<'a>,
    input: &JString<'a>,
) -> Result<JObject<'a>> {
}

#[fabric::java_method(
    class = "com.sk89q.worldedit.util.eventbus.CommandDispatch",
    descriptor = "(Lcom/sk89q/worldedit/util/eventbus/CommandDispatch;Z)V"
)]
fn finish(java: &mut Java, token: &JObject<'_>, handled: bool) -> Result<()> {}

pub(super) fn execute(source: &mut Context, literal: &str, input: &str) -> Result<i32> {
    let direct = !source.redirected();
    source.with_command_java(
        begin,
        |context, observed| {
            // An early callback may have revoked the actor's permission.
            // The command body still checks any overridden world and child.
            if observed
                && let Some(spec) = super::lookup(literal)
                && !spec.permitted(context)?
            {
                return Ok(0);
            }
            super::execute(context, literal, input)
        },
        |java, token, _| finish(java, token, direct),
    )
}
