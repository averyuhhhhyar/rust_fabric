//! The erasures of these callbacks hide their invocation policy. Flatten the
//! input in Java so no Rust listener can retain a live context or server.
//! The output arrays belong to one invocation, even on nested requests.
use crate::{Behavior, Event, usage::Layout};

pub(super) fn render(event: &Event, layout: Layout) -> String {
    let id = event.id;
    let owner = &event.owner;
    let name = &event.name;
    let mut params = vec![id.to_string()];
    let mut objects = Vec::new();
    let mut values = Vec::new();
    let scoped = event.behavior == Behavior::ItemFluids;
    let fluid = scoped || event.behavior == Behavior::CombinedFluids;
    let request = event.behavior == Behavior::PermissionRequest;
    if fluid {
        objects.extend(["item", "out"]);
        values.extend(["context.getAmount()", "input.hasComponents() ? 1L : 0L"]);
    } else {
        objects.extend([
            "subjectName",
            if request {
                "permission.key().toString()"
            } else {
                "null"
            },
            "out",
        ]);
        values.extend([
            "uuid.getMostSignificantBits()",
            "uuid.getLeastSignificantBits()",
            "flags",
        ]);
    }
    objects.resize(layout.objects, "null");
    values.resize(layout.scalars, "0L");
    params.extend(objects.into_iter().chain(values).map(String::from));
    let fire = format!("fire({})", params.join(", "));
    if fluid {
        let prefix = if scoped {
            format!(
                "{{ for (var target : ContentItemFluids.targets()) {owner}.combinedItemApiProvider(target)"
            )
        } else {
            format!("{owner}.{name}")
        };
        let guard = if scoped {
            "\n                    if (input.isBlank() || !input.isOf(target)) return null;"
        } else {
            ""
        };
        let end = if scoped { " }" } else { "" };
        return format!(
            r#"case {id} -> {prefix}.register(context -> {{
                    var input = context.getItemVariant();{guard}
                    String item = input.isBlank() ? null :
                            net.minecraft.core.registries.BuiltInRegistries.ITEM.getKey(input.getItem()).toString();
                    var out = new int[1][];
                    return switch ({fire}) {{
                        case 0 -> null;
                        case 1 -> ContentItemFluids.find(context, java.util.Objects.requireNonNull(out[0]));
                        default -> throw new LinkageError("Invalid fluid provider result");
                    }};
                }});{end}"#
        );
    }
    let module = "net.fabricmc.fabric.api.permission.v1";
    let context = format!("{module}.PermissionContext");
    let subject = format!(
        r#"var uuid = context.uuid();
                        var subjectName = context.get({context}.NAME);
                        long flags = context.permissionLevel().id() | (switch (context.type()) {{
                            case PLAYER -> 0L;
                            case ENTITY -> 1L;
                            case SYSTEM -> 2L;
                            case OTHER -> 3L;
                        }} << 8);"#
    );
    if request {
        // A generic Java SAM cannot be instantiated using a lambda.
        let codec = "com.mojang.serialization.Codec";
        return format!(
            r#"case {id} -> {owner}.{name}.register(new {owner}.OnRequest() {{
                    @Override
                    public <T> T handlePermissionRequest({context} context, {module}.PermissionNode<T> permission) {{
                        {subject}
                        Object codec = permission.codec();
                        flags |= (codec == {codec}.BOOL ? 1L :
                                codec == {codec}.INT ? 2L : codec == {codec}.STRING ? 3L : 0L) << 16;
                        var out = new String[1];
                        return switch ({fire}) {{
                            case 0 -> null;
                            case 1 -> permission.cast(Boolean.TRUE);
                            case 2 -> permission.cast(Boolean.FALSE);
                            case 3 -> permission.cast(Integer.valueOf(out[0]));
                            case 4 -> permission.cast(java.util.Objects.requireNonNull(out[0]));
                            default -> throw new LinkageError("Invalid permission result");
                        }};
                    }}
                }});"#
        );
    }
    let ready = "java.util.concurrent.CompletableFuture.completedFuture";
    format!(
        r#"case {id} -> {owner}.{name}.register((context, server) -> {{
                        {subject}
                        var out = new String[1][];
                        int result = {fire};
                        if (result == 0) return {ready}(null);
                        if (result != 1) throw new LinkageError("Invalid offline context result");
                        String[] names = java.util.Objects.requireNonNull(out[0]);
                        return {ready}(mutable -> {{
                            for (String value : names) mutable.set({context}.NAME, value);
                        }});
                }});"#
    )
}
