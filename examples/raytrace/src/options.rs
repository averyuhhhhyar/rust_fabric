//! All presentation, defaults, pass selection and failure policy live here.
use crate::settings::{DEMO, ENABLED, Quality};
use fabric::client::ui::{Activity, Control, Page, Values};

const RESOLUTIONS: &[(i32, &str)] = &[(1, "Native"), (2, "Half"), (3, "Third")];
const SAMPLES: &[(i32, &str)] = &[(1, "1"), (2, "2"), (4, "4"), (8, "8"), (16, "16")];

const CONTROLS: &[Control] = &[
    Control::toggle("enabled", "Ray tracing", true).hint("Enable or disable all ray tracing."),
    Control::choice(
        "resolutionDivisor",
        "Resolution",
        RESOLUTIONS,
        Quality::DEFAULT.scale as i32,
    )
    .hint("Internal lighting resolution. Textures and HUD stay at full size."),
    Control::choice(
        "raysPerPixel",
        "Rays per pixel",
        SAMPLES,
        Quality::DEFAULT.rays as i32,
    )
    .hint("Visibility samples per lighting pixel. More rays reduce noise."),
    Control::slider(
        "bounces",
        "Reflection bounces",
        0,
        8,
        Quality::DEFAULT.bounces as i32,
    ),
    Control::toggle("sunlight", "Sun shadows", true)
        .hint("Trace sunlight, including transmission through stained glass."),
    Control::toggle("ambientOcclusion", "Ambient occlusion", true)
        .hint("Darken corners with short, diffuse visibility rays."),
    Control::toggle("glass", "Glass", true)
        .hint("Trace reflections and refraction through glass and panes."),
    Control::toggle("water", "Water", true)
        .hint("Trace waves, underwater absorption and refracted light."),
    Control::toggle("sunShafts", "Sun shafts", true)
        .hint("Sample light visibility between the camera and terrain."),
    Control::toggle("showDemo", "Demo inset", false)
        .hint("Show a separate, fixed two-sphere scene."),
    Control::toggle("localLights", "Local lights", true)
        .hint("Trace colored light and shadows from nearby luminous blocks."),
];

pub fn install() {
    Page {
        button: "Ray tracing...",
        title: "Vulkan ray tracing",
        subtitle: "World lighting",
        hint: "Lighting, glass and water",
        controls: CONTROLS,
    }
    .install(apply);
}

fn apply(values: &Values<'_>) -> Activity {
    // WGSL consumes these eight bits as part of one push-constant word.
    let flags = [
        "sunlight",
        "ambientOcclusion",
        "glass",
        "water",
        "sunShafts",
        "showDemo",
        "enabled",
        "localLights",
    ]
    .into_iter()
    .enumerate()
    .fold(0, |bits, (bit, name)| {
        bits | (u32::from(values.enabled(name)) << bit)
    });
    let quality = Quality {
        rays: values.number("raysPerPixel") as u32,
        bounces: values.number("bounces") as u32,
        flags,
        scale: values.number("resolutionDivisor") as u32,
    };
    quality.publish();
    let lighting = quality.enabled() && flags & !(ENABLED | DEMO) != 0;
    Activity {
        world: lighting,
        post: quality.show_demo(),
        sections: lighting,
    }
}
