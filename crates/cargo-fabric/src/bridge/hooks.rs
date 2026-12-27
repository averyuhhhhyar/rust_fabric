//! Java-facing declarations generated from linked hooks. Mixin handlers
//! delegate to a normal class because Mixin merges them into the target.
use crate::{
    hooks::{Hook, Signature, class_name, identifier},
    native::Mod,
    tools::Tools,
};
use anyhow::{Context, Result, bail, ensure};
use cafebabe::{ClassAccessFlags, ClassFile, MethodAccessFlags, ParseOptions};
use fabric_codegen::usage::Plan;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};
use zip::ZipArchive;

mod event;
pub(super) mod lookup;
mod panama;

pub fn mixins(m: &Mod) -> bool {
    m.vulkan || m.client.any() || m.hooks.values().any(|h| h.action == "mixin")
}
pub fn config_name(m: &Mod) -> String {
    format!("{}.rust.mixins.json", m.id)
}
pub fn config(m: &Mod) -> Value {
    let mut doc = json!({
        "required":true,"package":format!("{}.mixin",m.namespace),"compatibilityLevel":"JAVA_25",
        "mixins":[],"client":[],"server":[],"injectors":{"defaultRequire":1}
    });
    for (id, hook) in &m.hooks {
        if hook.action == "mixin" {
            let mut side = hook.get("side", "common");
            if side == "common" {
                side = "mixins";
            }
            doc[side]
                .as_array_mut()
                .expect("validated mixin side")
                .push(json!(format!("M{id}")));
        }
    }
    let client = doc["client"].as_array_mut().expect("mixin list");
    for (class, _, selected) in vulkan_classes(m).chain(super::client::adapters(m)) {
        if selected && let Some(name) = class.strip_prefix("mixin.") {
            client.push(json!(name));
        }
    }
    doc
}

pub fn reflection(m: &Mod, plan: &Plan) -> Result<String> {
    let mut out = String::new();
    for (id, hook) in &m.hooks {
        if hook.action != "reflect" || !(plan.full() || plan.includes(&format!("reflect.{id}"))) {
            continue;
        }
        if out.is_empty() {
            out.push_str(include_str!("../../../../java/bridge/Reflection.java.in"));
        }
        let owner = hook.get("class", "");
        let name = hook.get("name", "");
        let kind = hook.get("kind", "static");
        let desc = hook.get("descriptor", "");
        if !desc.is_empty() {
            Signature::parse(desc)?;
        }
        let sig = Signature::parse(&hook.signature)?;
        let instance = matches!(kind, "virtual" | "get" | "set");
        if instance {
            ensure!(
                sig.params.first().is_some_and(|s| s == "java.lang.Object"),
                "instance calls need a JObject receiver"
            );
        }
        let n = sig.params.len() - usize::from(instance);
        let valid = match kind {
            "constructor" => sig.result == "java.lang.Object",
            "static" | "virtual" => true,
            "get" | "get_static" => n == 0 && sig.result != "void",
            "set" | "set_static" => n == 1 && sig.result == "void",
            _ => false,
        };
        ensure!(valid, "invalid {kind} signature for {owner}.{name}");
        out.push_str(&format!(
            r#"
    private static final class R{id} {{
        static final MethodHandle HANDLE = reflect("{owner}", "{name}", "{kind}", "{}", "{desc}");
    }}
    static {} rf{id}({}) throws Throwable {{
        {}R{id}.HANDLE.invokeExact({});
    }}
"#,
            hook.signature,
            sig.result,
            sig.parameters(),
            sig.return_prefix(),
            sig.args()
        ));
    }
    Ok(out)
}

pub fn source(root: &Path, class: &str, body: &str, cmd: &mut Command) -> Result<()> {
    ensure!(class_name(class), "expected a fully qualified class name");
    super::templates::check(class, body)?;
    let path = root.join(format!("{}.java", class.replace('.', "/")));
    ensure!(!path.exists(), "duplicate Java class {class}");
    fs::create_dir_all(path.parent().context("missing Java source root")?)?;
    let (package, _) = class.rsplit_once('.').context("invalid class name")?;
    fs::write(&path, format!("package {package};\n{body}\n"))?;
    cmd.arg(path);
    Ok(())
}

// One table controls source generation, the client mixin list and JAR
// verification. Adding an optional hook cannot silently enable another one.
fn vulkan_classes(m: &Mod) -> impl Iterator<Item = (&'static str, &'static str, bool)> {
    macro_rules! adapter {
        ($file:literal, $class:literal, $selected:expr) => {
            (
                $class,
                include_str!(concat!(
                    "../../../../java/bridge/vulkan/",
                    $file,
                    ".java.in"
                )),
                $selected,
            )
        };
    }
    [
        adapter!("VulkanBridge", "VulkanBridge", m.vulkan),
        adapter!("VulkanAccess", "mixin.VulkanAccess", m.vulkan),
        adapter!("VulkanClose", "mixin.VulkanClose", m.vulkan),
        adapter!("RustFrameMixin", "mixin.RustFrameMixin", m.post),
        adapter!("RayQuery", "RayQuery", m.ray_query),
        adapter!("RayQueryMixin", "mixin.RayQueryMixin", m.ray_query),
        adapter!("VulkanFeatures", "mixin.VulkanFeatures", m.ray_query),
        adapter!("WorldPass", "WorldPass", m.world),
        adapter!("WorldMixin", "mixin.WorldMixin", m.world),
        adapter!("VulkanPrepare", "mixin.VulkanPrepare", m.prepare),
    ]
    .into_iter()
}

/// Public export or generated bridge entry, as named by bytecode clients.
/// The target of a mixin or reflection lookup can have a different descriptor.
pub(super) fn entrypoint(m: &Mod, id: &str, hook: &Hook) -> Value {
    let (owner, method) = match hook.action.as_str() {
        "event" => (hook.get("class", "").to_owned(), "fire".to_owned()),
        "export" => (
            hook.get("class", "").to_owned(),
            hook.get("name", "").to_owned(),
        ),
        "reflect" => (format!("{}.NativeBridge", m.namespace), format!("rf{id}")),
        _ => (wrapper_name(id), "call".to_owned()),
    };
    json!({"owner":owner, "method":method, "descriptor":hook.signature})
}

fn wrapper_name(id: &str) -> String {
    format!("org.rustfabric.generated.H{id}")
}

pub fn compile(m: &Mod, tmp: &Path, cmd: &mut Command, classpath: &[PathBuf]) -> Result<()> {
    if m.hooks.values().any(|hook| hook.segment_name().is_some()) {
        source(
            tmp,
            &format!("{}.SegmentChecks", m.namespace),
            include_str!("../../../../java/bridge/SegmentChecks.java.in"),
            cmd,
        )?;
    }
    for (class, template, selected) in vulkan_classes(m) {
        if selected {
            let mut body = super::client::names(m, template);
            if body.contains("@SYMBOL@") {
                body = body.replace("@SYMBOL@", &m.vulkan_symbol());
            }
            if body.contains("@FEATURES@") {
                let features = if m.ray_query {
                    "RayQuery.enabled(backend)"
                } else {
                    "0"
                };
                body = body.replace("@FEATURES@", features);
            }
            source(tmp, &format!("{}.{class}", m.namespace), &body, cmd)?;
        }
    }
    let mut exports = BTreeMap::<&str, String>::new();
    for (id, hook) in &m.hooks {
        if hook.action == "reflect" {
            continue;
        }
        let sig = Signature::parse(&hook.signature)?;
        let params = sig.parameters();
        let args = sig.args();
        let sep = if args.is_empty() { "" } else { ", " };
        let ret = &sig.result;
        let give = if ret == "void" { "" } else { "return " };
        let wrapper = wrapper_name(id);
        let ns = &m.namespace;
        let implementation = if hook.panama() {
            panama::wrapper(id, ns, hook, &sig)
        } else {
            format!(
                r#"
public final class H{id} {{
    private H{id}() {{}}
    private static native {ret} invoke(Class<?> bridge{sep}{params});
    public static {ret} call({params}) {{
        {ns}.NativeBridge.ensureLoaded();
        {give}invoke({ns}.NativeBridge.class{sep}{args});
    }}
}}"#
            )
        };
        source(tmp, &wrapper, &implementation, cmd)?;
        if hook.is_event() {
            source(
                tmp,
                hook.get("class", ""),
                &event::render(hook, &sig, &wrapper)?,
                cmd,
            )?;
        } else if hook.action == "export" {
            let class = hook.get("class", "");
            for (name, descriptor) in hook.exports() {
                let params = Signature::parse(&descriptor)?.parameters();
                exports.entry(class).or_default().push_str(&format!(
                    "    public static {ret} {name}({params}) {{ {give}{wrapper}.call({args}); }}\n"
                ));
            }
        } else {
            let class = format!("{ns}.mixin.M{id}");
            source(
                tmp,
                &class,
                &mixin(hook, id, &sig, &wrapper, classpath)?,
                cmd,
            )?;
        }
    }
    for (class, methods) in exports {
        let (_, name) = class.rsplit_once('.').context("invalid export class")?;
        source(
            tmp,
            class,
            &format!("public final class {name} {{\n    private {name}() {{}}\n{methods}}}"),
            cmd,
        )?;
    }
    Ok(())
}

fn target_static(class: &str, method: &str, paths: &[PathBuf]) -> Result<bool> {
    let file = format!("{}.class", class.replace('.', "/"));
    for path in paths {
        let mut jar = ZipArchive::new(fs::File::open(path)?)?;
        if jar.index_for_name(&file).is_none() {
            continue;
        }
        let mut bytes = Vec::new();
        jar.by_name(&file)?.read_to_end(&mut bytes)?;
        let info = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )?;
        let target = info
            .methods
            .iter()
            .find(|m| format!("{}{}", m.name, m.descriptor) == method)
            .with_context(|| format!("missing mixin target {class}.{method}"))?;
        return Ok(target.access_flags.contains(MethodAccessFlags::STATIC));
    }
    bail!("missing mixin class {class}")
}

fn boxed(ty: &str) -> &str {
    match ty {
        "byte" => "Byte",
        "short" => "Short",
        "int" => "Integer",
        "long" => "Long",
        "float" => "Float",
        "double" => "Double",
        "boolean" => "Boolean",
        "char" => "Character",
        "void" => "Void",
        other => other,
    }
}
fn numeric(hook: &Hook, key: &str, default: &str) -> Result<i32> {
    hook.get(key, default)
        .parse()
        .with_context(|| format!("invalid {key} in {}", hook.function))
}
fn annotation_at(hook: &Hook, kind: &str) -> Result<String> {
    let at = hook.get(
        "at",
        if kind == "modify_return" {
            "RETURN"
        } else {
            "HEAD"
        },
    );
    ensure!(identifier(at), "invalid injection point");
    let target = hook.get("target", "");
    ensure!(
        target
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/$;_()[]:<>".contains(&b)),
        "invalid @At target"
    );
    let shift = hook.get("shift", "NONE");
    ensure!(
        matches!(shift, "BEFORE" | "AFTER" | "NONE"),
        "invalid @At shift"
    );
    let ordinal = numeric(hook, "ordinal", "-1")?;
    Ok(format!(
        "@At(value=\"{at}\", target=\"{target}\", ordinal={ordinal}, shift=At.Shift.{shift})"
    ))
}
fn mixin(
    h: &Hook,
    id: &str,
    callback: &Signature,
    wrapper: &str,
    paths: &[PathBuf],
) -> Result<String> {
    let target = h.get("class", "");
    ensure!(
        h.get("remap", "false") == "false",
        "only official runtime names are supported"
    );
    let method = h.get("method", "");
    let (name, desc) = method
        .split_once('(')
        .context("use method = \"name(args)return\"")?;
    ensure!(
        identifier(name) || matches!(name, "<init>" | "<clinit>"),
        "invalid mixin method"
    );
    let original = Signature::parse(&format!("({desc}"))?;
    let is_static = target_static(target, method, paths)?;
    let qualifier = if is_static { "static " } else { "" };
    let kind = h.get("kind", "inject");
    let priority = numeric(h, "priority", "1000")?;
    let require = numeric(h, "require", "1")?;
    let at = annotation_at(h, kind)?;
    let mut extra = String::new();
    if let Some(value) = h
        .options
        .get("slice_from")
        .or_else(|| h.options.get("slice_to"))
    {
        let from = h.get("slice_from", "HEAD");
        let to = h.get("slice_to", "TAIL");
        ensure!(
            identifier(value) && identifier(from) && identifier(to),
            "invalid slice"
        );
        extra = format!(", slice=@Slice(from=@At(\"{from}\"), to=@At(\"{to}\"))");
    }
    let args = format!("method=\"{method}\", at={at}, require={require}{extra}");
    let mut handler = format!("rustfabric{id}");
    let mut params = callback.parameters();
    let mut call = callback.args();
    let mut ret = callback.result.as_str();
    let mut visibility = "private";
    let give = if ret == "void" { "" } else { "return " };
    let mut body = format!("{give}{wrapper}.call({call});");
    let annotation = match kind {
        "inject" | "cancel" => {
            let cancel = kind == "cancel";
            let capture = h.get("capture", "args");
            let instance = capture == "this";
            ensure!(
                matches!(capture, "args" | "this"),
                "expected capture this or args"
            );
            ensure!(!instance || !is_static, "a static target has no receiver");
            let mut expected = callback.params.clone();
            if instance {
                ensure!(
                    expected.first().is_some_and(|t| t == "java.lang.Object"),
                    "this requires a JObject first parameter"
                );
                expected.remove(0);
            }
            let mut locals = Vec::new();
            if let Some(ordinals) = h.options.get("locals") {
                for (i, ordinal) in ordinals.split(',').rev().enumerate() {
                    let ty = expected.pop().context("missing local capture parameter")?;
                    let ordinal = ordinal.trim().parse::<u32>()?;
                    locals.push((ty, ordinal, i));
                }
            }
            if !expected.is_empty() {
                ensure!(
                    expected.len() == original.params.len()
                        && expected.iter().zip(&original.params).all(|(a, b)| a == b
                            || (a == "java.lang.Object" && (b.contains('.') || b.ends_with("[]")))),
                    "injection arguments do not match {method}"
                );
                params = original.parameters();
                call = original.args();
            } else {
                params.clear();
                call.clear();
            }
            if instance {
                call = if call.is_empty() {
                    "this".into()
                } else {
                    format!("this, {call}")
                };
            }
            if !params.is_empty() {
                params.push_str(", ");
            }
            if original.result == "void" {
                params.push_str("CallbackInfo ci");
            } else {
                params.push_str(&format!(
                    "CallbackInfoReturnable<{}> ci",
                    boxed(&original.result)
                ));
            }
            for (ty, ordinal, i) in locals.into_iter().rev() {
                params.push_str(&format!(
                    ", @com.llamalad7.mixinextras.sugar.Local(ordinal={ordinal}) {ty} local{i}"
                ));
                if !call.is_empty() {
                    call.push_str(", ");
                }
                call.push_str(&format!("local{i}"));
            }
            if cancel {
                if original.result == "void" {
                    ensure!(ret == "boolean", "cancelling a void target requires a bool");
                    body = format!("if ({wrapper}.call({call})) ci.cancel();");
                } else {
                    ensure!(
                        ret == original.result,
                        "replacement value must match {method}"
                    );
                    body = format!("ci.setReturnValue({wrapper}.call({call}));");
                }
            } else {
                ensure!(ret == "void", "inject handlers must return ()");
                body = format!("{wrapper}.call({call});");
            }
            ret = "void";
            format!("@Inject({args}, cancellable={cancel})")
        }
        "modify_return" => {
            ensure!(
                ret != "void" && ret == original.result && callback.params == [ret],
                "modify_return expects fn(original) -> original"
            );
            format!("@ModifyReturnValue({args})")
        }
        "modify_expression" => {
            ensure!(
                ret != "void" && callback.params == [ret],
                "modify_expression needs a matching parameter and return type"
            );
            format!("@ModifyExpressionValue({args})")
        }
        "modify_arg" => {
            ensure!(
                ret != "void" && callback.params == [ret],
                "modify_arg expects one argument and the same return type"
            );
            format!("@ModifyArg({args}, index={})", numeric(h, "index", "-1")?)
        }
        "redirect" => format!("@Redirect({args})"),
        "overwrite" => {
            ensure!(
                original == *callback && identifier(name),
                "overwrite must have the exact target signature"
            );
            handler = name.into();
            visibility = "public";
            "@Overwrite".into()
        }
        "wrap_method" | "wrap_operation" => {
            ensure!(
                callback
                    .params
                    .last()
                    .is_some_and(|t| t == "java.lang.Object"),
                "pass the original Operation as the last JObject"
            );
            let index = callback.params.len() - 1;
            if kind == "wrap_method" {
                ensure!(
                    original.result == ret && original.params == callback.params[..index],
                    "incompatible wrap_method signature"
                );
            }
            params = params.replace(
                &format!("java.lang.Object a{index}"),
                &format!("Operation<{}> a{index}", boxed(ret)),
            );
            if kind == "wrap_method" {
                format!("@WrapMethod(method=\"{method}\", require={require})")
            } else {
                format!("@WrapOperation({args})")
            }
        }
        _ => bail!("unsupported mixin kind {kind}"),
    };
    Ok(format!(
        r#"
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Overwrite;
import org.spongepowered.asm.mixin.injection.*;
import org.spongepowered.asm.mixin.injection.callback.*;
import com.llamalad7.mixinextras.injector.*;
import com.llamalad7.mixinextras.injector.wrapoperation.*;
import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
@Mixin(targets="{target}", priority={priority}, remap=false)
abstract class M{id} {{
    {annotation}
    {visibility} {qualifier}{ret} {handler}({params}) {{
        {body}
    }}
}}"#
    ))
}

pub fn classes(
    root: &Path,
    dir: &Path,
    files: &mut BTreeMap<String, std::borrow::Cow<'_, [u8]>>,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            classes(root, &path, files)?;
        } else {
            ensure!(
                entry.file_type()?.is_file() && path.extension().is_some_and(|s| s == "class"),
                "unexpected compiler output"
            );
            let key = path
                .strip_prefix(root)?
                .to_str()
                .context("invalid class path")?
                .replace('\\', "/");
            insert_class(key, fs::read(&path)?, files)?;
        }
    }
    Ok(())
}

pub(super) fn insert_class(
    key: String,
    bytes: Vec<u8>,
    files: &mut BTreeMap<String, std::borrow::Cow<'_, [u8]>>,
) -> Result<()> {
    let class =
        cafebabe::parse_class_with_options(&bytes, ParseOptions::default().parse_bytecode(false))
            .with_context(|| format!("invalid Java adapter class {key}"))?;
    ensure!(
        format!("{}.class", class.this_class) == key
            && !key.starts_with("META-INF/")
            && !key.starts_with("natives/"),
        "unexpected Java class path {key}"
    );
    ensure!(!files.contains_key(&key), "duplicate Java class {key}");
    files.insert(key, std::borrow::Cow::Owned(bytes));
    Ok(())
}

pub fn add_classpath(tools: &Tools, cp: &mut Vec<PathBuf>) -> Result<()> {
    cp.extend(tools.mixin_classpath()?);
    Ok(())
}

pub fn class_directory(package: &cargo_metadata::Package) -> Result<Option<PathBuf>> {
    local_directory(package, "java-classes")
}

fn local_directory(package: &cargo_metadata::Package, key: &str) -> Result<Option<PathBuf>> {
    let Some(dir) = package.metadata["fabric"].get(key) else {
        return Ok(None);
    };
    let dir = Path::new(dir.as_str().context("expected a local directory name")?);
    ensure!(
        dir.components().count() == 1
            && matches!(
                dir.components().next(),
                Some(std::path::Component::Normal(_))
            ),
        "{key} must be a crate-local directory"
    );
    let root = package
        .manifest_path
        .parent()
        .context("missing crate root")?
        .as_std_path()
        .join(dir);
    ensure!(
        root.is_dir() && !root.is_symlink(),
        "{key} must be a local directory, got {}",
        root.display()
    );
    Ok(Some(root))
}

/// JVM-only interfaces and Mixin plugins need a real class definition.
/// Opt this directory in explicitly to keep fixtures and tests out of mods.
pub fn java_sources(
    package: &cargo_metadata::Package,
    tmp: &Path,
    cmd: &mut Command,
) -> Result<bool> {
    let Some(root) = local_directory(package, "java-sources")? else {
        return Ok(false);
    };
    let mut paths = Vec::new();
    fn collect(path: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let ty = entry.file_type()?;
            let path = entry.path();
            if ty.is_dir() {
                collect(&path, paths)?;
            } else if path.extension().is_some_and(|e| e == "java") {
                ensure!(ty.is_file(), "unexpected Java source {}", path.display());
                paths.push(path);
            }
        }
        Ok(())
    }
    collect(&root, &mut paths)?;
    paths.sort();
    ensure!(
        !paths.is_empty(),
        "no Java sources under {}",
        root.display()
    );
    // Freeze the actual bytes passed to javac. A concurrent editor cannot
    // associate output from one version with another version's fingerprint.
    for path in paths {
        let staged = tmp
            .join(super::javac::AUTHOR_INPUTS)
            .join(path.strip_prefix(&root)?);
        fs::create_dir_all(staged.parent().context("missing Java source root")?)?;
        fs::write(&staged, fs::read(path)?)?;
        cmd.arg(staged);
    }
    Ok(true)
}

pub fn resources(
    package: &cargo_metadata::Package,
    info: &Value,
    files: &mut BTreeMap<String, std::borrow::Cow<'_, [u8]>>,
) -> Result<()> {
    for entries in info["entrypoints"]
        .as_object()
        .context("invalid entrypoints")?
        .values()
    {
        for class in entries.as_array().context("invalid Java entrypoints")? {
            let name = class.as_str().context("invalid entrypoint class")?;
            ensure!(
                files.contains_key(&format!("{}.class", name.replace('.', "/"))),
                "missing Java entrypoint {name}"
            );
        }
    }
    if let Some(access) = info.get("accessWidener") {
        let file = access
            .as_str()
            .context("accessWidener must be a resource path")?;
        ensure!(files.contains_key(file), "missing access widener {file}");
    }
    if let Some(configs) = info["mixins"].as_array() {
        for value in configs {
            let path = value
                .as_str()
                .or_else(|| value["config"].as_str())
                .context("invalid mixin configuration")?;
            let bytes = files
                .get(path)
                .with_context(|| format!("missing mixin configuration {path}"))?;
            let config: Value = serde_json::from_slice(bytes)?;
            if let Some(plugin) = config["plugin"].as_str() {
                ensure!(
                    class_name(plugin)
                        && files.contains_key(&format!("{}.class", plugin.replace('.', "/"))),
                    "missing mixin plugin {plugin}"
                );
            }
        }
    }
    if let Some(services) = package.metadata["fabric"].get("services") {
        for (name, list) in services.as_object().context("services must be a table")? {
            ensure!(class_name(name), "invalid service class {name}");
            let mut providers = String::new();
            for provider in list
                .as_array()
                .context("expected an array of Java service providers")?
            {
                let class = provider.as_str().context("expected a provider class")?;
                ensure!(
                    class_name(class)
                        && files.contains_key(&format!("{}.class", class.replace('.', "/"))),
                    "missing service provider {class}"
                );
                providers.push_str(class);
                providers.push('\n');
            }
            files.insert(
                format!("META-INF/services/{name}"),
                std::borrow::Cow::Owned(providers.into_bytes()),
            );
        }
    }
    Ok(())
}

// Only generated cross-package calls use this contract. Mixin targets,
// reflection targets and author-supplied classes may be instance-based.
pub(super) fn public_static(class: &ClassFile<'_>, name: &str, descriptor: &str) -> bool {
    class.access_flags.contains(ClassAccessFlags::PUBLIC)
        && !class.access_flags.contains(ClassAccessFlags::INTERFACE)
        && class.methods.iter().any(|method| {
            *method.name == *name
                && method
                    .access_flags
                    .contains(MethodAccessFlags::PUBLIC | MethodAccessFlags::STATIC)
                && !method.access_flags.contains(MethodAccessFlags::NATIVE)
                && method.descriptor.to_string() == descriptor
        })
}

/// Check selected adapters against the native declarations even for a JAR
/// that was supplied to `test --jar` after the original build.
pub fn inspect(
    archive: &mut ZipArchive<fs::File>,
    m: &Mod,
    plan: &Plan,
    bridge: &[u8],
) -> Result<()> {
    let prefix = m.namespace.replace('.', "/");
    let config_file = config_name(m);
    if mixins(m) {
        let actual: Value = serde_json::from_reader(archive.by_name(&config_file)?)?;
        ensure!(
            actual == config(m),
            "incorrect generated mixin configuration"
        );
    } else {
        ensure!(
            archive.index_for_name(&config_file).is_none(),
            "unexpected generated mixin configuration"
        );
    }
    for (class, _, selected) in vulkan_classes(m).chain([("VulkanBridge$Renderer", "", m.vulkan)]) {
        let file = format!("{prefix}/{}.class", class.replace('.', "/"));
        ensure!(
            archive.index_for_name(&file).is_some() == selected,
            "unexpected or missing Vulkan class {file}"
        );
    }
    if m.vulkan {
        let owner = format!("{prefix}/VulkanBridge$Renderer");
        let mut bytes = Vec::new();
        archive
            .by_name(&format!("{owner}.class"))?
            .read_to_end(&mut bytes)?;
        lookup::renderer(&bytes, &owner, &m.vulkan_symbol())?;
    }
    let parsed =
        cafebabe::parse_class_with_options(bridge, ParseOptions::default().parse_bytecode(false))?;
    ensure!(
        archive
            .index_for_name(&format!("{prefix}/SegmentChecks.class"))
            .is_some()
            == m.hooks.values().any(|hook| hook.segment_name().is_some()),
        "unexpected or missing Panama segment validation"
    );
    if m.hooks.values().any(|hook| hook.action != "reflect") {
        ensure!(
            public_static(&parsed, "ensureLoaded", "()V"),
            "missing public static {prefix}/NativeBridge.ensureLoaded()V"
        );
    }
    let mut exports = BTreeMap::<String, Vec<(&str, String)>>::new();
    let mut interfaces = BTreeMap::new();
    for (id, hook) in &m.hooks {
        if hook.action == "reflect" {
            let retained = plan.full() || plan.includes(&format!("reflect.{id}"));
            let helper = format!("{prefix}/NativeBridge$R{id}.class");
            let method = format!("rf{id}");
            ensure!(
                archive.index_for_name(&helper).is_some() == retained
                    && parsed
                        .methods
                        .iter()
                        .any(|m| *m.name == method && m.descriptor.to_string() == hook.signature)
                        == retained,
                "unexpected or missing reflection helper {id}"
            );
            continue;
        }
        let wrapper = format!("org/rustfabric/generated/H{id}");
        let mut bytes = Vec::new();
        archive
            .by_name(&format!("{wrapper}.class"))
            .context("missing native Java hook")?
            .read_to_end(&mut bytes)?;
        let class = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(hook.panama()),
        )?;
        ensure!(
            *class.this_class == wrapper,
            "unexpected Java hook class {wrapper}"
        );
        ensure!(
            public_static(&class, "call", &hook.signature),
            "missing public static {wrapper}.call{}",
            hook.signature
        );
        if hook.panama() {
            lookup::wrapper(&class, &wrapper, id)?;
        } else {
            let invoke = hook.signature.replacen('(', "(Ljava/lang/Class;", 1);
            ensure!(
                class.methods.iter().any(|method| *method.name == *"invoke"
                    && method
                        .access_flags
                        .contains(MethodAccessFlags::STATIC | MethodAccessFlags::NATIVE)
                    && method.descriptor.to_string() == invoke),
                "missing static native {wrapper}.invoke{invoke}"
            );
        }
        if let Some(descriptor) = hook.segment_descriptor() {
            ensure!(
                public_static(&class, "call", &descriptor),
                "missing public static {wrapper}.call{descriptor}"
            );
        }
        if hook.is_event() || hook.action == "export" {
            let adapter = hook.get("class", "").replace('.', "/");
            if hook.is_event() {
                interfaces.insert(adapter.clone(), hook);
            }
            exports.entry(adapter).or_default().extend(hook.exports());
            continue;
        }
        let adapter = format!("{prefix}/mixin/M{id}");
        ensure!(
            archive
                .index_for_name(&format!("{adapter}.class"))
                .is_some(),
            "missing Java adapter {adapter}"
        );
    }
    for (adapter, methods) in exports {
        let mut bytes = Vec::new();
        archive
            .by_name(&format!("{adapter}.class"))
            .with_context(|| format!("missing Java export class {adapter}"))?
            .read_to_end(&mut bytes)?;
        let class = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )?;
        ensure!(
            *class.this_class == adapter,
            "unexpected export class {adapter}"
        );
        if let Some(hook) = interfaces.get(&adapter) {
            event::verify(hook, &class)?;
            continue;
        }
        for (name, descriptor) in methods {
            ensure!(
                public_static(&class, name, &descriptor),
                "missing public static Java export {adapter}.{name}{descriptor}"
            );
        }
    }
    Ok(())
}
