//! Inspect declarations only. Bodies are never emitted or executed.
use super::Behavior;
mod model;
mod screen;
use anyhow::{Context, Result, bail, ensure};
use cafebabe::{FieldAccessFlags as Field, MethodAccessFlags as Method, ParseOptions};
use std::{fs::File, io::Read, path::Path};
use tree_sitter::{Node, Parser, Tree};
use zip::ZipArchive;

pub struct Jars {
    classes: ZipArchive<File>,
    sources: ZipArchive<File>,
    parser: Parser,
}

/// A source declaration paired with its public, erased JVM descriptor.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Member {
    pub name: String,
    pub descriptor: String,
    pub owner: String,
    pub nullable: bool,
    pub java_type: String,
    pub parameters: Vec<String>,
    pub is_method: bool,
    pub write: bool,
}

pub struct Parameter {
    pub descriptor: String,
    pub nullable: bool,
    pub name: String,
    pub view: Option<&'static str>,
}

pub struct Callback {
    pub args: Vec<Parameter>,
    pub behavior: Behavior,
}

impl Jars {
    pub fn new(classes: &Path, sources: &Path) -> Result<Self> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_java::LANGUAGE.into())?;
        Ok(Self {
            classes: ZipArchive::new(File::open(classes)?)?,
            sources: ZipArchive::new(File::open(sources)?)?,
            parser,
        })
    }

    fn class(&mut self, class: &str) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.classes
            .by_name(&format!("{class}.class"))?
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// One inspection covers a selected class or an event family. Nested
    /// callbacks share the owner's source, never their class-file checks.
    pub fn inspect(&mut self) -> Inspection<'_> {
        Inspection {
            jars: self,
            source: None,
        }
    }
}

pub struct Inspection<'a> {
    jars: &'a mut Jars,
    source: Option<Source>,
}

#[derive(Clone, Copy)]
enum Selection {
    View,
    Event,
    Write { is_static: bool },
}

impl Selection {
    fn method(self, flags: Method) -> bool {
        let is_static = matches!(self, Self::Write { is_static: true });
        flags.contains(Method::PUBLIC)
            && !flags.contains(Method::BRIDGE)
            && flags.contains(Method::STATIC) == is_static
    }

    fn field(self, flags: Field) -> bool {
        !matches!(self, Self::Write { .. })
            && flags.contains(Field::PUBLIC)
            && flags.contains(Field::STATIC) == matches!(self, Self::Event)
    }
}

struct Source {
    owner: String,
    text: String,
    tree: Tree,
}

pub(super) const MODEL_METHOD: &str = "createBlockModels";
pub(super) const MODEL_DESCRIPTOR: &str =
    "(Lnet/minecraft/client/renderer/block/BuiltInBlockModels$Builder;)V";

impl Inspection<'_> {
    fn source(&mut self, owner: &str) -> Result<&Source> {
        // Following an inherited member can change the owner. Keep only the
        // last source and drop it when this inspection ends.
        if self.source.as_ref().is_none_or(|s| s.owner != owner) {
            let mut text = String::new();
            self.jars
                .sources
                .by_name(&format!("{owner}.java"))?
                .read_to_string(&mut text)?;
            let tree = self
                .jars
                .parser
                .parse(&text, None)
                .context("Java parser cancelled")?;
            self.source = Some(Source {
                owner: owner.to_owned(),
                text,
                tree,
            });
        }
        Ok(self.source.as_ref().expect("loaded above"))
    }

    pub fn members(&mut self, java: &str, names: &[String], events: bool) -> Result<Vec<Member>> {
        self.matching(
            java,
            names,
            if events {
                Selection::Event
            } else {
                Selection::View
            },
        )
    }

    pub(super) fn external_method(&mut self, write: &super::ExternalMethod) -> Result<Vec<Member>> {
        self.matching(
            &write.java,
            std::slice::from_ref(&write.member),
            Selection::Write {
                is_static: write.is_static,
            },
        )
    }

    fn matching(&mut self, java: &str, names: &[String], kind: Selection) -> Result<Vec<Member>> {
        let mut missing = names.to_vec();
        let mut found = Vec::new();
        let mut queue = std::collections::VecDeque::from([java.replace('.', "/")]);
        let mut visited = std::collections::BTreeSet::new();
        while let Some(class) = queue.pop_front() {
            if !visited.insert(class.clone())
                || self
                    .jars
                    .classes
                    .index_for_name(&format!("{class}.class"))
                    .is_none()
            {
                if visited.len() == 1 {
                    bail!("missing class {java}");
                }
                continue;
            }
            let bytes = self
                .jars
                .class(&class)
                .with_context(|| format!("reading {class}"))?;
            let info = cafebabe::parse_class_with_options(
                &bytes,
                ParseOptions::default().parse_bytecode(false),
            )?;
            ensure!(*info.this_class == class, "class file mismatch for {class}");
            if missing.is_empty() {
                break;
            }
            let outer = class.split('$').next().unwrap();
            let source = self.source(outer)?;
            let decls = declarations(kind, &source.tree, &source.text, &class, &missing)?;
            for mut decl in decls {
                let matches: Vec<String> = if decl.is_method {
                    info.methods
                        .iter()
                        .filter(|m| {
                            m.name == decl.name
                                && kind.method(m.access_flags)
                                && m.descriptor.parameters.len() == decl.parameters.len()
                                && m.descriptor
                                    .parameters
                                    .iter()
                                    .zip(&decl.parameters)
                                    .all(|(d, t)| type_matches(&d.to_string(), t))
                        })
                        .map(|m| m.descriptor.to_string())
                        .collect()
                } else {
                    info.fields
                        .iter()
                        .filter(|f| f.name == decl.name && kind.field(f.access_flags))
                        .map(|f| f.descriptor.to_string())
                        .collect()
                };
                if matches.is_empty() {
                    continue;
                }
                let [sig] = matches.as_slice() else {
                    bail!("ambiguous overload {class}.{}: {matches:?}", decl.name)
                };
                let ret = sig.split(')').next_back().unwrap_or(sig);
                ensure!(
                    type_matches(ret, &decl.java_type),
                    "{class}.{} source {} disagrees with {sig}",
                    decl.name,
                    decl.java_type
                );
                decl.descriptor.clone_from(sig);
                missing.retain(|n| n != &decl.name);
                found.push(decl);
            }
            if missing.is_empty() {
                break;
            }
            // Concrete superclasses take priority over default interface methods.
            if let Some(parent) = &info.super_class {
                queue.push_front(parent.to_string());
            }
            queue.extend(info.interfaces.iter().map(ToString::to_string));
        }
        ensure!(
            missing.is_empty(),
            "missing public member(s) of {java}: {missing:?}"
        );
        let getters: Vec<_> = found
            .iter()
            .filter(|m| m.is_method && m.parameters.is_empty())
            .map(|m| m.name.clone())
            .collect();
        found.retain(|m| m.is_method || !getters.contains(&m.name));
        Ok(found)
    }

    /// Both the declaration order and the compiled constants must agree.
    /// Fabric passes enum ordinals as primitives without any Java allocation.
    pub fn constants(&mut self, java: &str) -> Result<Vec<String>> {
        let path = java.replace('.', "/");
        let bytes = self.jars.class(&path)?;
        let info = cafebabe::parse_class(&bytes)?;
        let compiled = info
            .fields
            .iter()
            .filter(|f| f.access_flags.contains(Field::ENUM))
            .map(|f| f.name.to_string())
            .collect::<Vec<_>>();
        let Source {
            text: src, tree, ..
        } = self.source(path.split('$').next().unwrap())?;
        let body = class_body(tree.root_node(), src, &path)?;
        let declared = body
            .named_children(&mut body.walk())
            .filter(|node| node.kind() == "enum_constant")
            .filter_map(|node| node.child_by_field_name("name"))
            .map(|node| &src[node.byte_range()])
            .collect::<Vec<_>>();
        ensure!(
            !compiled.is_empty() && declared == compiled,
            "enum constant mismatch for {java}"
        );
        Ok(compiled)
    }

    fn callback_signature(&mut self, path: &str, owner: &str) -> Result<(String, Vec<Parameter>)> {
        let bytes = self.jars.class(path)?;
        let info = cafebabe::parse_class(&bytes)?;
        let methods: Vec<_> = info
            .methods
            .iter()
            .filter(|m| m.access_flags.contains(Method::ABSTRACT))
            .collect();
        let [method] = methods.as_slice() else {
            bail!("{} must have exactly one callback method", path)
        };
        if path == "net/fabricmc/fabric/api/client/rendering/v1/BuiltInBlockModelsCallback" {
            ensure!(
                *method.name == *MODEL_METHOD && method.descriptor.to_string() == MODEL_DESCRIPTOR,
                "the model preparation SAM changed"
            );
        }
        let Source {
            text: src, tree, ..
        } = self.source(owner)?;
        let body = class_body(tree.root_node(), src, path)?;
        let params = body
            .named_children(&mut body.walk())
            .find(|n| {
                n.kind() == "method_declaration"
                    && n.child_by_field_name("name")
                        .is_some_and(|name| src[name.byte_range()] == *method.name)
            })
            .and_then(|n| n.child_by_field_name("parameters"))
            .with_context(|| format!("no callback parameters for {path}"))?;
        let args: Vec<_> = params
            .named_children(&mut params.walk())
            .filter(|n| n.kind() == "formal_parameter")
            .collect();
        ensure!(
            args.len() == method.descriptor.parameters.len(),
            "parameter mismatch for {path}"
        );
        let mut signature = Vec::new();
        for (node, desc) in args.iter().zip(&method.descriptor.parameters) {
            let ty = &src[node
                .child_by_field_name("type")
                .context("missing argument type")?
                .byte_range()];
            let descriptor = desc.to_string();
            ensure!(
                type_matches(&descriptor, ty),
                "argument {ty} disagrees with {descriptor} on {path}"
            );
            let name = &src[node
                .child_by_field_name("name")
                .context("missing parameter name")?
                .byte_range()];
            // An erased JVM descriptor does not identify the element or the
            // command source. Keep each verified parameter's public view distinct.
            let view = if matches!(
                descriptor.as_str(),
                "Ljava/util/List;"
                    | "Lcom/mojang/brigadier/CommandDispatcher;"
                    | "Lnet/minecraft/core/Holder;"
                    | "Lnet/minecraft/core/Registry;"
            ) {
                Some(match ty {
                    "CommandDispatcher<CommandSourceStack>" => "ServerCommandDispatcher",
                    "CommandDispatcher<FabricClientCommandSource>" => "ClientCommandDispatcher",
                    "Holder<Enchantment>" => "EnchantmentHolder",
                    "Holder<DimensionType>" => "DimensionHolder",
                    "Holder<LootTable>" => "LootTableHolder",
                    "Registry<Advancement>" => "AdvancementRegistry",
                    "Registry<LootTable>" => "LootTableRegistry",
                    list if descriptor == "Ljava/util/List;" => crate::lists::view(list)
                        .with_context(|| format!("unbound callback list {list} on {path}"))?,
                    _ => bail!("unbound generic callback argument {ty} on {path}"),
                })
            } else {
                None
            };
            signature.push(Parameter {
                descriptor,
                nullable: src[node.byte_range()].contains("@Nullable"),
                name: name.to_owned(),
                view,
            });
        }
        Ok((method.descriptor.to_string(), signature))
    }

    /// Include every public static final declaration, with its initializer
    /// from source and its erased descriptor from the matching class.
    pub(super) fn tag_fields(&mut self, java: &str) -> Result<Vec<(Member, String)>> {
        let path = java.replace('.', "/");
        let bytes = self.jars.class(&path)?;
        let info = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )?;
        let names = info
            .fields
            .iter()
            .filter(|f| {
                f.access_flags
                    .contains(Field::PUBLIC | Field::STATIC | Field::FINAL)
            })
            .map(|f| f.name.to_string())
            .collect::<Vec<_>>();
        let fields = self.members(java, &names, true)?;
        ensure!(
            !names.is_empty() && fields.len() == names.len(),
            "missing tag fields on {java}"
        );
        fields
            .into_iter()
            .map(|field| {
                ensure!(
                    field.owner == path && !field.is_method,
                    "unexpected tag declaration"
                );
                let initializer = self.initializer(&field)?.to_owned();
                Ok((field, initializer))
            })
            .collect()
    }

    pub(super) fn initializer(&mut self, field: &Member) -> Result<&str> {
        let Source {
            text: src, tree, ..
        } = self.source(&field.owner)?;
        let owner = class_body(tree.root_node(), src, &field.owner)?;
        let value = owner
            .named_children(&mut owner.walk())
            .filter(|n| matches!(n.kind(), "field_declaration" | "constant_declaration"))
            .filter_map(|n| n.child_by_field_name("declarator"))
            .find(|n| {
                n.child_by_field_name("name")
                    .is_some_and(|key| src[key.byte_range()] == field.name)
            })
            .and_then(|n| n.child_by_field_name("value"))
            .context("missing static field initializer")?;
        Ok(&src[value.byte_range()])
    }

    /// A source alias must reference its canonical field directly and use
    /// the exact same nested SAM type. Independent events need separate IDs.
    pub fn check_alias(&mut self, alias: &Member, target: &Member) -> Result<()> {
        let family = target
            .owner
            .rsplit('/')
            .next()
            .context("missing canonical owner")?;
        let nested = target
            .java_type
            .strip_prefix("Event<")
            .and_then(|s| s.strip_suffix('>'))
            .context("invalid alias target")?;
        ensure!(
            alias.owner != target.owner
                && alias.owner.rsplit_once('/').map(|(path, _)| path)
                    == target.owner.rsplit_once('/').map(|(path, _)| path)
                && alias.descriptor == target.descriptor
                && alias.name == target.name
                && alias.java_type == format!("Event<{family}.{nested}>")
                && self.initializer(alias)? == format!("{family}.{}", target.name),
            "not an exact event alias: {}.{}",
            alias.owner,
            alias.name
        );
        Ok(())
    }

    pub(super) fn item_factory(&mut self, owner: &str, names: &[String]) -> Result<Vec<Member>> {
        ensure!(
            owner == "net.fabricmc.fabric.api.transfer.v1.fluid.FluidStorage"
                && names == ["combinedItemApiProvider"],
            "unknown item event factory"
        );
        let methods = self.matching(owner, names, Selection::Write { is_static: true })?;
        ensure!(
            methods.len() == 1
                && methods[0].descriptor == crate::ITEM_FACTORY_DESCRIPTOR
                && methods[0].java_type == "Event<CombinedItemApiProvider>",
            "unexpected item event signature"
        );
        let api = &self.source(&owner.replace('.', "/"))?.text;
        ensure!(
            api.contains("return CombinedProvidersImpl.getOrCreateItemEvent(item);"),
            "unknown item provider binding"
        );
        let implementation = self
            .source("net/fabricmc/fabric/impl/transfer/fluid/CombinedProvidersImpl")?
            .text
            .split_whitespace()
            .collect::<String>();
        for marker in [
            "event=createEvent(true);",
            "for(FluidStorage.CombinedItemApiProviderlistener:listeners){Storage<FluidVariant>found=listener.find(context);if(found!=null){storages.add(found);",
            "if(!storages.isEmpty()&&invokeFallback)",
            "fallbackFound=FluidStorage.GENERAL_COMBINED_PROVIDER.invoker().find(context);",
            "returnstorages.isEmpty()?null:newCombinedStorage<>(storages);",
        ] {
            ensure!(
                implementation.contains(marker),
                "unrecognized per-item fluid provider order"
            );
        }
        Ok(methods)
    }

    pub(super) fn check_item_provider(
        &mut self,
        field: &Member,
        game: &mut Jars,
    ) -> Result<Callback> {
        let fields = self.members(
            &field.owner.replace('/', "."),
            &["GENERAL_COMBINED_PROVIDER".into()],
            true,
        )?;
        let general = fields.first().context("general provider missing")?;
        ensure!(
            general.java_type == field.java_type,
            "provider callback mismatch"
        );
        let mut callback = self.check_event(general, game)?;
        ensure!(
            callback.behavior == Behavior::CombinedFluids,
            "wrong provider type"
        );
        callback.behavior = Behavior::ItemFluids;
        Ok(callback)
    }

    pub fn check_event(&mut self, field: &Member, game: &mut Jars) -> Result<Callback> {
        let ty = field
            .java_type
            .strip_prefix("Event<")
            .and_then(|s| s.strip_suffix('>'))
            .context("expected Event<Listener>")?;
        ensure!(
            field.descriptor == "Lnet/fabricmc/fabric/api/event/Event;",
            "invalid event {}",
            field.name
        );
        let inner = ty.rsplit('.').next().unwrap();
        let path = if field.owner.rsplit('/').next() == Some(inner) {
            field.owner.clone()
        } else {
            format!("{}${inner}", field.owner)
        };
        // This Fabric field uses a vanilla functional interface, so validate its
        // single method and nullability against the matching Minecraft inputs.
        let decorator = field.owner
            == "net/fabricmc/fabric/api/message/v1/ServerMessageDecoratorEvent"
            && field.name == "EVENT";
        let (descriptor, signature) = if decorator {
            ensure!(ty == "ChatDecorator", "unexpected message decorator type");
            let callback = "net/minecraft/network/chat/ChatDecorator";
            game.inspect().callback_signature(callback, callback)?
        } else {
            self.callback_signature(&path, &field.owner)?
        };
        let init = self.initializer(field)?;
        if decorator {
            ensure!(
                init.contains("EventFactory.createWithPhases(ChatDecorator.class")
                    && init.contains("handle(decorator.decorate(sender, decorated), decorator)")
                    && init.contains("CONTENT_PHASE, Event.DEFAULT_PHASE, STYLING_PHASE")
                    && descriptor
                        == "(Lnet/minecraft/server/level/ServerPlayer;Lnet/minecraft/network/chat/Component;)Lnet/minecraft/network/chat/Component;"
                    && signature[0].nullable
                    && !signature[1].nullable,
                "unexpected decorator signature or invocation order"
            );
            return Ok(Callback {
                args: signature,
                behavior: Behavior::ChainComponent,
            });
        }
        let behavior = match descriptor.rsplit(')').next().unwrap() {
            "Ljava/lang/Object;"
                if field.owner == "net/fabricmc/fabric/api/permission/v1/PermissionEvents"
                    && field.name == "ON_REQUEST"
                    && descriptor
                        == "(Lnet/fabricmc/fabric/api/permission/v1/PermissionContext;Lnet/fabricmc/fabric/api/permission/v1/PermissionNode;)Ljava/lang/Object;"
                    && init.contains("callback.handlePermissionRequest(context, permission)")
                    && init.contains("if (out != null)")
                    && init.contains("return out;") =>
            {
                Behavior::PermissionRequest
            }
            "Ljava/util/concurrent/CompletableFuture;"
                if field.owner == "net/fabricmc/fabric/api/permission/v1/PermissionEvents"
                    && field.name == "PREPARE_OFFLINE_PLAYER"
                    && descriptor
                        == "(Lnet/fabricmc/fabric/api/permission/v1/PermissionContext;Lnet/minecraft/server/MinecraftServer;)Ljava/util/concurrent/CompletableFuture;"
                    && init
                        .contains("list.add(callback.prepareOfflinePlayer(context, server))")
                    && init.contains("CompletableFuture.allOf(")
                    && init.contains("consumer.accept(mutableContext)") =>
            {
                Behavior::PrepareOffline
            }
            "Lnet/fabricmc/fabric/api/transfer/v1/storage/Storage;"
                if field.owner == "net/fabricmc/fabric/api/transfer/v1/fluid/FluidStorage"
                    && field.name == "GENERAL_COMBINED_PROVIDER"
                    && descriptor
                        == "(Lnet/fabricmc/fabric/api/transfer/v1/context/ContainerItemContext;)Lnet/fabricmc/fabric/api/transfer/v1/storage/Storage;"
                    && init.contains("CombinedProvidersImpl.createEvent(false)") =>
            {
                Behavior::CombinedFluids
            }
            "V" => Behavior::Notify,
            "Z" if init.contains("ALL_TRUE") => Behavior::AllTrue,
            "Z" if init.contains("STOP_ON_FALSE") => Behavior::StopOnFalse,
            "Z" if init.contains("STOP_ON_TRUE") => Behavior::StopOnTrue,
            "Lnet/minecraft/world/InteractionResult;"
                if init.contains("invokerUntil") && init.contains("InteractionResult.PASS") =>
            {
                Behavior::FirstNonPass
            }
            "Lnet/minecraft/world/InteractionResult;" if init.contains("FIRST_NON_NULL") => {
                Behavior::FirstNonNull
            }
            "Lnet/minecraft/client/gui/screens/inventory/tooltip/ClientTooltipComponent;"
                if init.contains("FIRST_NON_NULL")
                    && signature.len() == 1
                    && !signature[0].nullable
                    && signature[0].descriptor
                        == "Lnet/minecraft/world/inventory/tooltip/TooltipComponent;" =>
            {
                Behavior::FirstTooltip
            }
            "Lnet/minecraft/advancements/Advancement;"
                if init.contains("Behavior.FIRST_NON_NULL")
                    && descriptor
                        == "(Lnet/minecraft/resources/Identifier;Lnet/minecraft/advancements/Advancement;Lnet/fabricmc/fabric/api/advancement/v1/AdvancementSource;Lnet/minecraft/core/HolderLookup$Provider;)Lnet/minecraft/advancements/Advancement;" =>
            {
                Behavior::FirstAdvancement
            }
            "Lnet/minecraft/world/level/storage/loot/LootTable;"
                if init.contains("Behavior.FIRST_NON_NULL")
                    && descriptor
                        == "(Lnet/minecraft/resources/ResourceKey;Lnet/minecraft/world/level/storage/loot/LootTable;Lnet/fabricmc/fabric/api/loot/v3/LootTableSource;Lnet/minecraft/core/HolderLookup$Provider;)Lnet/minecraft/world/level/storage/loot/LootTable;" =>
            {
                Behavior::FirstLootTable
            }
            "Lnet/minecraft/world/item/ItemStack;" if init.contains("FIRST_NON_NULL") => {
                Behavior::FirstItemStack
            }
            "Lnet/fabricmc/fabric/api/util/TriState;"
                if init.contains("invokerUntil") && init.contains("TriState.DEFAULT") =>
            {
                Behavior::FirstTriState
            }
            "Lnet/fabricmc/fabric/api/util/EventResult;"
                if init.contains("invokerUntil") && init.contains("EventResult.PASS") =>
            {
                Behavior::FirstEventResult
            }
            "Lnet/minecraft/world/entity/player/Player$BedSleepingProblem;"
                if init.contains("FIRST_NON_NULL") =>
            {
                Behavior::FirstSleepingProblem
            }
            "Lnet/minecraft/network/chat/Component;"
                if init.contains("Behavior.CHAIN")
                    && matches!(
                        descriptor.as_str(),
                        "(Lnet/minecraft/network/chat/Component;)Lnet/minecraft/network/chat/Component;"
                            | "(Lnet/minecraft/network/chat/Component;Z)Lnet/minecraft/network/chat/Component;"
                    )
                    && !signature[0].nullable =>
            {
                Behavior::ChainComponent
            }
            "Lnet/minecraft/world/phys/Vec3;"
                if init.contains("Behavior.CHAIN")
                    && descriptor
                        == "(Lnet/minecraft/world/entity/LivingEntity;Lnet/minecraft/core/BlockPos;Lnet/minecraft/world/level/block/state/BlockState;Lnet/minecraft/world/phys/Vec3;)Lnet/minecraft/world/phys/Vec3;"
                    && signature.iter().take(3).all(|arg| !arg.nullable)
                    && signature[3].nullable =>
            {
                Behavior::ChainPosition
            }
            // One non-null String flows through every modifier in order.
            "Ljava/lang/String;"
                if init.contains("Behavior.CHAIN")
                    && descriptor == "(Ljava/lang/String;)Ljava/lang/String;"
                    && signature.len() == 1
                    && !signature[0].nullable =>
            {
                Behavior::ChainText
            }
            // The chain stores its current nullable value in scalar slot zero.
            // A different parameter order or shape must not reuse that layout.
            "Lnet/minecraft/core/Direction;"
                if init.contains("Behavior.CHAIN")
                    && signature.len() == 3
                    && signature[0].descriptor == "Lnet/minecraft/world/entity/LivingEntity;"
                    && signature[1].descriptor == "Lnet/minecraft/core/BlockPos;"
                    && signature[2].descriptor == "Lnet/minecraft/core/Direction;"
                    && signature[2].nullable =>
            {
                Behavior::ChainDirection
            }
            _ => bail!("unsupported Fabric callback policy for {path}: {descriptor}"),
        };
        Ok(Callback {
            args: signature,
            behavior,
        })
    }
}

pub fn named_primitive(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    ["I", "Z", "J", "S", "B", "F", "D", "C"]
        .into_iter()
        .filter_map(primitive)
        .find(|(java, _, _)| *java == name)
}

pub fn primitive(desc: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match desc {
        "Z" => ("boolean", "jboolean", "bool"),
        "B" => ("byte", "jbyte", "i8"),
        "S" => ("short", "jshort", "i16"),
        "I" => ("int", "jint", "i32"),
        "J" => ("long", "jlong", "i64"),
        "F" => ("float", "jfloat", "f32"),
        "D" => ("double", "jdouble", "f64"),
        "C" => ("char", "jchar", "u16"),
        _ => return None,
    })
}

fn type_matches(desc: &str, java: &str) -> bool {
    let erased = java.split('<').next().unwrap().trim();
    if let Some((name, _, _)) = primitive(desc) {
        return name == erased;
    }
    if let Some(elem) = desc.strip_prefix('[') {
        return erased
            .strip_suffix("[]")
            .is_some_and(|base| type_matches(elem, base));
    }
    if desc == "V" {
        return erased == "void";
    }
    let Some(path) = desc.strip_prefix('L').and_then(|s| s.strip_suffix(';')) else {
        return false;
    };
    path.replace('/', ".") == erased
        || path.rsplit('/').next().unwrap().replace('$', ".") == erased
        || path.rsplit(['/', '$']).next() == Some(erased)
}

fn class_body<'a>(mut parent: Node<'a>, src: &str, class: &str) -> Result<Node<'a>> {
    for name in class.rsplit('/').next().unwrap().split('$') {
        parent = parent
            .named_children(&mut parent.walk())
            .find(|n| {
                n.child_by_field_name("name")
                    .is_some_and(|v| &src[v.byte_range()] == name)
            })
            .and_then(|n| n.child_by_field_name("body"))
            .with_context(|| format!("missing body of {class}"))?;
    }
    Ok(parent)
}

fn declarations(
    selection: Selection,
    tree: &Tree,
    src: &str,
    class: &str,
    names: &[String],
) -> Result<Vec<Member>> {
    let text = |node: Node<'_>| &src[node.byte_range()];
    let body = class_body(tree.root_node(), src, class)?;
    let body = body
        .named_children(&mut body.walk())
        .find(|n| n.kind() == "enum_body_declarations")
        .unwrap_or(body);
    // Some simple Minecraft getters omit the annotation on the public
    // method even though the private field they return can be null.
    let nullable_fields: Vec<_> = body
        .named_children(&mut body.walk())
        .filter(|n| n.kind() == "field_declaration")
        .filter(|n| {
            n.child_by_field_name("type")
                .is_some_and(|t| src[n.start_byte()..t.end_byte()].contains("@Nullable"))
        })
        .filter_map(|n| {
            n.child_by_field_name("declarator")?
                .child_by_field_name("name")
        })
        .map(text)
        .collect();
    let mut members = vec![];
    for node in body.named_children(&mut body.walk()) {
        let is_method = node.kind() == "method_declaration";
        let field = match node.kind() {
            "method_declaration" => node,
            "field_declaration" | "constant_declaration" => node
                .child_by_field_name("declarator")
                .context("no field declarator")?,
            _ => continue,
        };
        let Some(name) = field.child_by_field_name("name").map(text) else {
            continue;
        };
        if !names.iter().any(|n| n == name) {
            continue;
        }
        if let Selection::Write { is_static } = selection {
            if !is_method {
                continue;
            }
            let declared_static = node
                .named_children(&mut node.walk())
                .find(|n| n.kind() == "modifiers")
                .is_some_and(|mods| {
                    mods.children(&mut mods.walk())
                        .any(|token| token.kind() == "static")
                });
            if declared_static != is_static {
                continue;
            }
        }
        let typ = node
            .child_by_field_name("type")
            .context("no declaration type")?;
        // Method variables can shadow class variables. Erase only explicitly
        // unbounded parameters, never a literal class named T or a bounded T.
        let erase = |ty: &str| {
            for scope in [Some(node), body.parent()].into_iter().flatten() {
                let Some(params) = scope.child_by_field_name("type_parameters") else {
                    continue;
                };
                for param in params.named_children(&mut params.walk()) {
                    if param.kind() != "type_parameter" {
                        continue;
                    }
                    if text(param) == ty {
                        return "java.lang.Object".to_owned();
                    }
                    if param
                        .named_children(&mut param.walk())
                        .any(|part| part.kind() == "type_identifier" && text(part) == ty)
                    {
                        return ty.to_owned();
                    }
                }
            }
            ty.to_owned()
        };
        let mut parameters = vec![];
        if let Some(args) = node.child_by_field_name("parameters") {
            for param in args
                .named_children(&mut args.walk())
                .filter(|arg| arg.kind() == "formal_parameter")
            {
                let param_type = param
                    .child_by_field_name("type")
                    .context("missing parameter type")?;
                parameters.push(erase(text(param_type)));
            }
        }
        let nullable_getter = node
            .child_by_field_name("body")
            .filter(|block| block.named_child_count() == 1)
            .and_then(|block| block.named_child(0))
            .filter(|stmt| stmt.kind() == "return_statement")
            .and_then(|stmt| stmt.named_child(0))
            .filter(|expr| expr.kind() == "field_access")
            .filter(|expr| {
                expr.child_by_field_name("object")
                    .is_some_and(|obj| obj.kind() == "this")
            })
            .and_then(|expr| expr.child_by_field_name("field"))
            .is_some_and(|field| nullable_fields.contains(&text(field)));
        members.push(Member {
            owner: class.into(),
            name: name.into(),
            is_method,
            write: false,
            parameters,
            nullable: nullable_getter
                || src[node.start_byte()..typ.end_byte()].contains("@Nullable"),
            java_type: erase(&text(typ).replace("@Nullable ", "")),
            descriptor: String::new(),
        });
    }
    // Record components can have compiler-generated no-argument accessors
    // with no method declaration. Match the record header, then require
    // the same public instance method and descriptor in the class file.
    if matches!(selection, Selection::View)
        && let Some(record) = body.parent().filter(|p| p.kind() == "record_declaration")
        && let Some(params) = record.child_by_field_name("parameters")
    {
        for component in params.named_children(&mut params.walk()) {
            let Some(name) = component.child_by_field_name("name").map(text) else {
                continue;
            };
            if !names.iter().any(|n| n == name)
                || members
                    .iter()
                    .any(|m| m.name == name && m.parameters.is_empty())
            {
                continue;
            }
            let ty = component
                .child_by_field_name("type")
                .context("missing record type")?;
            members.push(Member {
                owner: class.into(),
                name: name.into(),
                is_method: true,
                write: false,
                parameters: vec![],
                nullable: src[component.byte_range()].contains("@Nullable"),
                java_type: text(ty).into(),
                descriptor: String::new(),
            });
        }
    }
    Ok(members)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nullable_record_components_and_method_overloads_remain_distinct() -> Result<()> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_java::LANGUAGE.into())?;
        let source = "public record Entry(String id, @Nullable Value value, int flags) { public String id(){return id;} public int flags(int mask){return flags & mask;} }";
        let tree = parser.parse(source, None).unwrap();
        let names = ["id".into(), "value".into(), "flags".into()];
        let members = declarations(Selection::View, &tree, source, "Entry", &names)?;
        assert_eq!(members.len(), 4);
        assert_eq!(members.iter().filter(|m| m.name == "id").count(), 1);
        assert!(
            members
                .iter()
                .any(|m| m.name == "value" && m.nullable && m.is_method && m.parameters.is_empty())
        );
        assert_eq!(members.iter().filter(|m| m.name == "flags").count(), 2);
        assert!(
            declarations(Selection::Event, &tree, source, "Entry", &["value".into()])?.is_empty()
        );
        Ok(())
    }

    #[test]
    fn record_accessors_are_read_only_and_explicit_methods_win() -> Result<()> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_java::LANGUAGE.into())?;
        let src =
            "record Key(int code, int mods, boolean repeat) { public int mods() { return mods; } }";
        let tree = parser.parse(src, None).unwrap();
        let names = vec!["code".into(), "mods".into()];
        let read = declarations(Selection::View, &tree, src, "Key", &names)?;
        assert_eq!(read.len(), 2);
        assert_eq!(read.iter().filter(|m| m.name == "code").count(), 1);
        assert!(
            read.iter()
                .all(|m| m.is_method && m.java_type == "int" && m.parameters.is_empty())
        );
        let declared = declarations(
            Selection::Write { is_static: false },
            &tree,
            src,
            "Key",
            &names,
        )?;
        assert_eq!(declared.len(), 1);
        assert_eq!(declared[0].name, "mods");
        Ok(())
    }

    #[test]
    fn only_explicit_unbounded_method_variables_erase_to_object() -> Result<()> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_java::LANGUAGE.into())?;
        let source = "interface Target { <A> A set(Key<A> key, @Nullable A value); A keep(A value); <A extends Number> A bounded(A value); }";
        let tree = parser.parse(source, None).unwrap();
        let found = declarations(
            Selection::View,
            &tree,
            source,
            "Target",
            &["set".into(), "keep".into(), "bounded".into()],
        )?;
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].parameters, ["Key<A>", "java.lang.Object"]);
        assert_eq!(found[0].java_type, "java.lang.Object");
        for method in &found[1..] {
            assert_eq!(method.parameters, ["A"]);
            assert_eq!(method.java_type, "A");
        }
        Ok(())
    }

    #[test]
    fn source_write_kind_excludes_fields_and_the_other_invocation_kind() -> Result<()> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_java::LANGUAGE.into())?;
        let source = "class Store { static int move; public static <T> long move(@Nullable Box<T> from,T x) {return 0;} public long move(int count){return 0;} }";
        let tree = parser.parse(source, None).unwrap();
        let methods = |is_static| {
            declarations(
                Selection::Write { is_static },
                &tree,
                source,
                "Store",
                &["move".into()],
            )
        };
        let static_methods = methods(true)?;
        assert_eq!(static_methods.len(), 1);
        assert_eq!(static_methods[0].parameters, ["Box<T>", "java.lang.Object"]);
        let instance_methods = methods(false)?;
        assert_eq!(instance_methods.len(), 1);
        assert_eq!(instance_methods[0].parameters, ["int"]);
        Ok(())
    }

    #[test]
    fn static_transfer_methods_are_exclusive_to_explicit_private_writes() {
        let method = Method::PUBLIC | Method::STATIC;
        let static_write = Selection::Write { is_static: true };
        let instance = Selection::Write { is_static: false };
        assert!(static_write.method(method));
        assert!(!instance.method(method));
        assert!(instance.method(Method::PUBLIC));
        assert!(!static_write.method(Method::PUBLIC));
        assert!(!static_write.method(method | Method::BRIDGE));
        assert!(!static_write.method(Method::STATIC));
        assert!(!static_write.field(Field::PUBLIC | Field::STATIC));
        assert!(!Selection::Event.method(method));
        assert!(!Selection::View.method(method));
    }

    #[test]
    fn class_variables_erase_unless_a_bounded_method_variable_shadows_them() -> Result<()> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_java::LANGUAGE.into())?;
        let source = "interface Storage<T> { long insert(T resource, long amount); <T extends Number> T map(T resource); }";
        let tree = parser.parse(source, None).unwrap();
        let entries = declarations(
            Selection::View,
            &tree,
            source,
            "Storage",
            &["insert".into(), "map".into()],
        )?;
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].parameters, ["java.lang.Object", "long"]);
        assert_eq!(entries[1].parameters, ["T"]);
        assert_eq!(entries[1].java_type, "T");
        Ok(())
    }

    #[test]
    fn nested_callbacks_reuse_only_the_matching_owner() -> Result<()> {
        use std::io::Write;
        use zip::{ZipWriter, write::SimpleFileOptions};

        let mut archive = tempfile::NamedTempFile::new()?;
        let mut zip = ZipWriter::new(archive.as_file_mut());
        zip.start_file("one/Events.java", SimpleFileOptions::default())?;
        zip.write_all(b"class Events { interface A {} interface B {} }")?;
        zip.start_file("two/Events.java", SimpleFileOptions::default())?;
        zip.write_all(b"class Events { interface C {} }")?;
        zip.finish()?;

        let mut jars = Jars::new(archive.path(), archive.path())?;
        let mut family = jars.inspect();
        let first = family.source("one/Events")?;
        let root = first.tree.root_node();
        class_body(root, &first.text, "one/Events$A")?;
        let id = root.id();
        let second = family.source("one/Events")?;
        assert_eq!(second.tree.root_node().id(), id);
        class_body(second.tree.root_node(), &second.text, "one/Events$B")?;
        assert!(family.source("missing/Events").is_err());
        let other = family.source("two/Events")?;
        class_body(other.tree.root_node(), &other.text, "two/Events$C")?;
        assert!(class_body(other.tree.root_node(), &other.text, "two/Events$A").is_err());
        assert!(jars.inspect().source.is_none());
        Ok(())
    }

    #[test]
    fn infers_nullability_only_for_a_direct_getter() -> Result<()> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_java::LANGUAGE.into())?;
        let source = r#"class Game {
            private @Nullable String motd;
            public String getMotd() { return this.motd; }
            public String title() { return this.motd == null ? "" : this.motd; }
        }"#;
        let fields = declarations(
            Selection::View,
            &parser.parse(source, None).unwrap(),
            source,
            "Game",
            &["getMotd".into(), "title".into()],
        )?;
        assert!(fields[0].nullable);
        assert!(!fields[1].nullable);
        Ok(())
    }
    #[test]
    fn ignores_calls_and_keeps_overloads() {
        let mut p = Parser::new();
        p.set_language(&tree_sitter_java::LANGUAGE.into()).unwrap();
        let source = "class Mod { @Nullable String value; int get(int i){return get();} int get(){return 1;} }";
        let tree = p.parse(source, None).unwrap();
        let decls = declarations(
            Selection::View,
            &tree,
            source,
            "test/Mod",
            &["get".into(), "value".into()],
        )
        .unwrap();
        assert_eq!(decls.len(), 3);
        assert!(decls[0].nullable);
        assert_eq!(decls[1].parameters, ["int"]);
        assert!(decls[2].parameters.is_empty());
        assert!(type_matches("[I", "int[]"));
        assert!(type_matches("Ljava/util/List;", "List<Item>"));
        assert!(!type_matches("Ljava/lang/String;", "int"));
    }
}
