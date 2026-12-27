//! A Fabric SAM supplies the element type erased from java.util.List.
//! Keep the JVM descriptor for inspection. Only the Rust view of a result
//! substitutes the element, checked on every read with a JNI reference cast.
use crate::{Class, Projection, parse::Member};
use anyhow::{Context, Result, ensure};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};

struct List {
    view: &'static str,
    source: &'static str,
    element: &'static str,
    binary: &'static str,
    mutable: bool,
}

const LISTS: &[List] = &[
    List {
        view: "ChannelList",
        source: "List<Identifier>",
        element: "Identifier",
        binary: "net.minecraft.resources.Identifier",
        mutable: false,
    },
    List {
        view: "TooltipLines",
        source: "List<Component>",
        element: "Component",
        binary: "net.minecraft.network.chat.Component",
        mutable: true,
    },
    List {
        view: "BlockTransforms",
        source: "List<BlockTransformer.BlockTransformData>",
        element: "BlockTransformData",
        binary: "net.minecraft.core.component.BlockTransformer$BlockTransformData",
        mutable: true,
    },
    List {
        view: "LootDrops",
        source: "List<ItemStack>",
        element: "ItemStack",
        binary: "net.minecraft.world.item.ItemStack",
        mutable: true,
    },
];

pub(super) fn view(source: &str) -> Option<&'static str> {
    LISTS
        .iter()
        .find(|list| list.source == source)
        .map(|list| list.view)
}

// The channel notifications are observations. Only callbacks whose API
// explicitly allows list edits expose mutations.
pub(super) fn valid(name: &str, spec: &Class) -> bool {
    LISTS.iter().any(|list| {
        list.view == name
            && spec.members == ["size", "isEmpty", "get"]
            && if list.mutable {
                spec.writes == ["add", "remove", "clear"]
            } else {
                spec.writes.is_empty()
            }
    })
}

pub(super) fn members(api: &Projection, name: &str) -> Result<Vec<Member>> {
    let Some(list) = LISTS.iter().find(|list| list.view == name) else {
        return Ok(Vec::new());
    };
    let spec = &api.classes[name];
    ensure!(
        valid(name, spec)
            && api
                .classes
                .get(list.element)
                .is_some_and(|e| !e.by_value && !e.callback_only && e.java == list.binary),
        "unverified callback list element for {name}"
    );
    let entry = |method: &str, descriptor: &str, result: &str, args: Vec<String>| Member {
        name: method.into(),
        descriptor: descriptor.into(),
        java_type: result.into(),
        owner: "java/util/List".into(),
        is_method: true,
        nullable: false,
        write: spec.writes.iter().any(|key| key == method),
        parameters: args,
    };
    let mut entries = vec![
        entry("size", "()I", "int", vec![]),
        entry("isEmpty", "()Z", "boolean", vec![]),
        entry(
            "get",
            "(I)Ljava/lang/Object;",
            list.element,
            vec!["int".into()],
        ),
    ];
    if list.mutable {
        entries.extend([
            entry(
                "add",
                "(Ljava/lang/Object;)Z",
                "boolean",
                vec![list.element.into()],
            ),
            entry(
                "remove",
                "(I)Ljava/lang/Object;",
                list.element,
                vec!["int".into()],
            ),
            entry("clear", "()V", "void", vec![]),
        ]);
    }
    Ok(entries)
}

pub(super) fn result_descriptor(m: &Member) -> Result<Option<String>> {
    if m.owner != "java/util/List" || !m.descriptor.ends_with(")Ljava/lang/Object;") {
        return Ok(None);
    }
    let list = LISTS
        .iter()
        .find(|list| list.element == m.java_type)
        .context("unknown projected list element")?;
    Ok(Some(format!("L{};", list.binary.replace('.', "/"))))
}

/// Use jni-rs's List bindings. get and remove return Object at the JVM
/// boundary. A mod passing a raw list with null or foreign elements must
/// produce a checked error instead of constructing an invalid Rust view.
pub(super) fn invoke(member: &Member) -> TokenStream {
    let call = match member.name.as_str() {
        "size" => quote!(let value=list.size(&env)?;),
        "isEmpty" => quote!(let value=list.is_empty(&env)?;),
        "add" => quote!(let value=list.add(&env,arg0.as_ref())?;),
        "clear" => quote!(),
        "get" | "remove" => {
            let method = format_ident!("{}", member.name);
            let element = format_ident!("{}", member.java_type);
            quote! {
                let object=list.#method(&mut env,arg0)?;
                if object.is_null(){return Err(jni::errors::Error::WrongObjectType);}
                let value=env.cast_local::<raw::#element>(object)?;
            }
        }
        _ => unreachable!("only validated list methods have bindings"),
    };
    quote! {
        let list=env.as_cast::<jni::objects::JList>(raw)?;
        #call
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Mode, Selection};

    #[test]
    fn selection_follows_the_checked_element_instead_of_object() -> Result<()> {
        for list in LISTS {
            let select = |method: &str| {
                let key = format!("method.{}.{method}", list.view);
                Selection::new(Mode::Selected, [key].into()).plan()
            };
            let size = select("size")?;
            assert!(size.has_type(list.view));
            assert!(!size.has_type(list.element));
            let get = select("get")?;
            assert!(get.has_type(list.element));
            assert!(!get.includes("table.items"));
            let methods = crate::catalog().generated.remove(list.view).unwrap();
            let read = methods.iter().find(|m| m.name == "get").unwrap();
            assert_eq!(read.descriptor, "(I)Ljava/lang/Object;");
            assert_eq!(read.java_type, list.element);
            assert!(!read.write);
            for action in ["add", "remove", "clear"] {
                let plan = select(action);
                if list.mutable {
                    assert!(methods.iter().any(|m| m.name == action && m.write));
                    assert_eq!(plan?.has_type(list.element), action != "clear");
                } else {
                    assert!(plan.is_err());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn reject_erased_and_changed_contracts() {
        for source in [
            "List",
            "List<Object>",
            "List<? extends ItemStack>",
            "List<Other>",
        ] {
            assert_eq!(view(source), None);
        }
        let mut api = crate::projection();
        api.classes.get_mut("ItemStack").unwrap().java = "java.lang.Object".into();
        assert!(members(&api, "LootDrops").is_err());
        let channels = api.classes.get_mut("ChannelList").unwrap();
        channels.writes.push("add".into());
        assert!(!valid("ChannelList", channels));
    }
}
