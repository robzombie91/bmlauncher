//! Display settings: reading from and writing to BmEngine.ini / UserEngine.ini, and presets.

use std::io;

use crate::files;
use crate::paths::Paths;
use crate::textfile::{TextFile, set_read_only};

pub const LANGUAGES: [(&str, &str); 11] = [
    ("Int", "English"),
    ("Deu", "Deutsch"),
    ("Esm", "Español (México)"),
    ("Esn", "Español (España)"),
    ("Fra", "Français"),
    ("Ita", "Italiano"),
    ("Jpn", "日本語"),
    ("Kor", "한국인"),
    ("Pol", "Polskie"),
    ("Por", "Português"),
    ("Rus", "Русский"),
];

/// A dropdown whose choices each write one or more INI values.
pub struct Choice {
    pub label: &'static str,
    pub tip: &'static str,
    section: &'static str,
    keys: &'static [&'static str],
    /// (label shown, value per key)
    pub options: &'static [(&'static str, &'static [&'static str])],
    /// Index used when the file holds an unrecognised value.
    fallback: usize,
}

macro_rules! choices {
    ($($id:ident => $choice:expr,)*) => {
        #[derive(Clone, Copy)]
        pub enum Id { $($id),* }
        pub static CHOICES: &[Choice] = &[$($choice),*];
    };
}

macro_rules! choice {
    ($label:literal, $section:literal, $keys:expr, $fallback:literal, $options:expr, $tip:literal) => {
        Choice {
            label: $label,
            tip: $tip,
            section: $section,
            keys: &$keys,
            options: &$options,
            fallback: $fallback,
        }
    };
}

// The order of this table must match the `Id` variants, which the macro guarantees.
choices! {
    Detail => choice!("Texture Quality", "SystemSettings", ["DetailMode"], 0,
        [("Low", &["0"]), ("Medium", &["1"]), ("High", &["2"])],
        "Replaces the Detail Level option from the original launcher and covers every value.\n- Highest setting is required for the HD Texture Pack."),
    AntiAliasing => choice!("Anti-Aliasing", "SystemSettings", ["PostProcessAAType", "MultisampleMode"], 0,
        [("Off", &["0", "1xMSAA"]), ("FXAA Low", &["1", "1xMSAA"]), ("FXAA Medium", &["2", "1xMSAA"]),
         ("FXAA High", &["3", "1xMSAA"]), ("2x MSAA", &["0", "2xMSAA"]), ("4x MSAA", &["0", "4xMSAA"]),
         ("8x MSAA", &["0", "8xMSAA"])],
        "Cleans up edge aliasing. MSAA may induce stutter. Reshade SMAA suggested for sharp and stable AA."),
    Anisotropy => choice!("Anisotropic Filtering", "SystemSettings", ["MaxAnisotropy"], 0,
        [("4x (Default)", &["4"]), ("8x", &["8"]), ("16x", &["16"])],
        "Improve texture clarity across oblique surfaces."),
    PoolSize => choice!("Texture Memory", "TextureStreaming", ["PoolSize", "MemoryMargin"], 0,
        [("512MB (Default)", &["512", "16"]), ("1GB", &["1024", "32"]), ("2GB", &["2048", "32"]),
         ("3GB", &["3072", "64"]), ("4GB", &["4096", "64"]), ("Infinite", &["0", "64"])],
        "Allocates GPU memory to texture streaming and should be set to a portion of the GPU ram.\n2GB minimum is recommended for a smooth experience with the HD Texture Pack.\n\n- 'Infinite' = Streaming limit will be removed. Useful for in-game texture dumping and debugging, but may cause crashes."),
    Tessellation => choice!("Tessellation Quality", "SystemSettings",
        ["TessellationAdaptivePixelsPerTriangle", "WorldDisplacementMultiplier"], 0,
        [("Off", &["0.000000", "1.000000"]), ("Normal", &["2048.000000", "1.000000"]),
         ("Balanced", &["512.000000", "1.000000"]), ("High (Default)", &["256.000000", "1.000000"]),
         ("Very High", &["128.000000", "1.100000"]), ("Extreme", &["64.000000", "1.200000"])],
        "Increases mesh detail on certain objects when viewed up close (ice, vines, trees, etc). Very demanding setting.\n'Off' will disable Tessellation."),
    ShadowQuality => choice!("Shadow Quality", "SystemSettings", ["MaxShadowResolution", "ShadowDepthBias"], 0,
        [("Low (Default)", &["512", "0.012000"]), ("Medium", &["1024", "0.024000"]),
         ("High", &["2048", "0.048000"]), ("Very High", &["4096", "0.096000"])],
        "Increases the quality of shadow rendering by increasing the shadowmap resolution."),
    Mvss => choice!("MVSS Coverage", "SystemSettings", ["MultiViewSoftShadowDepthBiasScale"], 0,
        [("Low (Default)", &["1.000000"]), ("Medium", &["0.750000"]), ("High", &["0.500000"]),
         ("Very High", &["0.250000"])],
        "Increases self-shadowing amount. Recommended to increase shadow quality before pushing this setting.\n- Lower this setting if experiencing visual artifacts."),
    ShadowSoftness => choice!("Shadow Softness", "SystemSettings", ["MultiViewSoftShadowLightRadius"], 3,
        [("Very Sharp", &["2.000000"]), ("Sharp", &["4.000000"]), ("Balanced", &["8.000000"]),
         ("Soft (Default)", &["16.000000"]), ("Very Soft", &["32.000000"])],
        "Adjust MVSS softness amount.\n- Effect only applies to player character."),
    Hbao => choice!("HBAO Intensity", "SystemSettings", ["HBAOGamma"], 0,
        [("Subtle", &["1.750000"]), ("Medium (Default)", &["3.000000"]), ("Intense", &["5.000000"])],
        "Adjusts ambient occlusion intensity. Higher values will increase ambient occlusion darkness."),
    RenderDistance => choice!("Detail Render Distance", "SystemSettings",
        ["ShadowTexelsPerPixel", "TessellationDistance"], 0,
        [("Low (Default)", &["1.000000", "1000.000000"]), ("Medium", &["1.500000", "2000.000000"]),
         ("High", &["2.000000", "3000.000000"]), ("Very High", &["4.000000", "4000.000000"])],
        "Increases shadow and tessellation draw distance. Tessellation range only increases in interiors."),
    PhysX => choice!("Nvidia PhysX", "Engine.Engine", ["PhysXLevel"], 0,
        [("Off", &["0"]), ("Medium", &["1"]), ("High", &["2"])],
        "Demanding Feature. Adds breakable fences, cloth physics, smoke simulations etc."),
}

/// On/off settings: (label, key, tooltip)
macro_rules! toggles {
    ($($id:ident => ($label:literal, $key:literal, $tip:literal),)*) => {
        // Only some variants are named in code; the rest document the table's order.
        #[allow(dead_code)]
        #[derive(Clone, Copy)]
        pub enum Toggle { $($id),* }
        pub static TOGGLES: &[(&str, &str, &str)] = &[$(($label, $key, $tip)),*];
    };
}

toggles! {
    AmbientOcclusion => ("Ambient Occlusion", "AmbientOcclusion", "Improves ambient lighting. HBAO is used instead of SSAO if DirectX 11 is enabled."),
    MotionBlur => ("Motion Blur", "MotionBlur", "Emphasizes movement using blur to connect motion between frames."),
    DynamicShadows => ("Dynamic Shadows", "DynamicShadows", "Enables real-time shadows."),
    Distortion => ("Distortion", "Distortion", "Dynamically distorts areas of the screen to enhance certain actions."),
    Reflections => ("Reflections", "Reflections", "Environment will reflect light sources."),
    DepthOfField => ("Depth of Field", "DepthOfField", "Adds selective focus to improve depth perception. Will obscure view distance with a blur pass. This effect is tied with colour grading filters and certain post-processing effects."),
    LightRays => ("Light Rays", "bAllowLightShafts", "Simulates light traversal in the atmosphere."),
    DynamicLighting => ("Dynamic Lighting", "CompositeDynamicLights", "Improves game lighting."),
    LensFlares => ("Lens Flares", "LensFlares", "Simulates perspective-based flares when looking at bright lights.\n- Requires Depth of Field to be enabled."),
    Bloom => ("Bloom", "Bloom", "Enunciates lighting by adding a glow to bright areas.\n- Requires Depth of Field to be enabled."),
}

const COLOR_KEYS: [&str; 4] = [
    "PP_DesaturationMultiplier",
    "PP_HighlightsMultiplier",
    "PP_MidTonesMultiplier",
    "PP_ShadowsMultiplier",
];
pub const COLOR_LABELS: [&str; 4] = ["Saturation", "Highlights", "Midtones", "Shadows"];

/// (button label, preview image index, [saturation, highlights, midtones, shadows])
pub const COLOR_PRESETS: [(&str, [i32; 4]); 6] = [
    ("Default", [100, 100, 100, 100]),
    ("Monochrome", [0, 100, 100, 100]),
    ("Muted", [85, 100, 100, 100]),
    ("Log Profile 1", [95, 80, 110, 110]),
    ("Log Profile 2", [90, 30, 115, 120]),
    ("High Contrast", [105, 105, 95, 100]),
];

fn color_from_ini(value: &str) -> Option<i32> {
    let v: f64 = value.parse().ok()?;
    Some(-((v / 0.04 - 125.0) as i32))
}

fn color_to_ini(percent: i32) -> String {
    let v = f64::from(125 - percent) * 0.04;
    let suffix = if v % 1.0 == 0.0 { ".00" } else { "" };
    format!("{v}{suffix}")
}

// Texture group values for the HD texture pack fix.
const TEX_DEFAULT: [&str; 4] = [
    "(MinLODSize=256,MaxLODSize=2048,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
    "(MinLODSize=128,MaxLODSize=2048,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
    "(MinLODSize=128,MaxLODSize=1024,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
    "(MinLODSize=1024,MaxLODSize=2048,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
];
const TEX_PACK: [&str; 4] = [
    "(MinLODSize=256,MaxLODSize=4096,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
    "(MinLODSize=128,MaxLODSize=4096,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
    "(MinLODSize=128,MaxLODSize=8192,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
    "(MinLODSize=1024,MaxLODSize=4096,LODBias=0,MinMagFilter=Aniso,MipFilter=Point,MipGenSettings=TMGS_SimpleAverage)",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub resolution: (u32, u32),
    pub fullscreen: bool,
    pub vsync: bool,
    /// Index into [`LANGUAGES`].
    pub language: usize,
    pub frame_cap: String,
    pub dx11: bool,
    pub skip_intro: bool,
    pub choices: Vec<usize>,
    pub toggles: Vec<bool>,
    pub colors: [i32; 4],
    pub texture_fix: bool,
    pub texture_plus: bool,
}

impl Display {
    pub fn load(paths: &Paths) -> io::Result<Self> {
        let engine = TextFile::read(&paths.config("BmEngine.ini"))?;
        let mut display = Self::from_ini(&engine);
        display.skip_intro = files::intro_disabled(paths)?;
        Ok(display)
    }

    pub fn from_ini(ini: &TextFile) -> Self {
        let system = |key: &str| ini.get("SystemSettings", key).unwrap_or_default();
        let truthy = |key: &str| system(key).eq_ignore_ascii_case("true");
        let number = |key: &str, default: u32| system(key).parse().unwrap_or(default);

        let choices = CHOICES
            .iter()
            .map(|choice| {
                let values: Vec<&str> = choice
                    .keys
                    .iter()
                    .map(|key| ini.get(choice.section, key).unwrap_or_default())
                    .collect();
                // FXAA is identified by its type alone: the stock file pairs it with "FXAA-HI".
                if choice.keys[0] == "PostProcessAAType" {
                    match values[0] {
                        "1" => return 1,
                        "2" => return 2,
                        "3" => return 3,
                        _ => {}
                    }
                    return match values[1] {
                        "1xMSAA" => 0,
                        "2xMSAA" => 4,
                        "4xMSAA" => 5,
                        _ => 6,
                    };
                }
                // Otherwise the first key decides.
                choice
                    .options
                    .iter()
                    .position(|(_, option)| option[0] == values[0])
                    .unwrap_or(choice.fallback)
            })
            .collect();

        let matches = |key: &str, expected: &str| system(key) == expected;
        let texture_fix = matches("TEXTUREGROUP_Character", TEX_PACK[0])
            && matches("TEXTUREGROUP_CharacterNormalMap", TEX_PACK[1])
            && matches("TEXTUREGROUP_World_Hi", TEX_PACK[2])
            && matches("TEXTUREGROUP_WorldNormalMap_Hi", TEX_PACK[2])
            && matches("TEXTUREGROUP_UI", TEX_PACK[3]);
        let texture_plus = texture_fix
            && matches("TEXTUREGROUP_World", TEX_PACK[2])
            && matches("TEXTUREGROUP_WorldNormalMap", TEX_PACK[2])
            && matches("TEXTUREGROUP_WorldSpecular", TEX_DEFAULT[1]);

        let frame_cap = ini
            .get("Engine.Engine", "MaxSmoothedFrameRate")
            .and_then(|v| v.parse::<i32>().ok())
            .map_or(60, |v| v.saturating_sub(2));

        let language = ini.get("Engine.Engine", "Language").unwrap_or_default();

        Self {
            resolution: (number("ResX", 1920), number("ResY", 1080)),
            fullscreen: truthy("Fullscreen"),
            vsync: truthy("UseVsync"),
            language: LANGUAGES
                .iter()
                .position(|(code, _)| *code == language)
                .unwrap_or(0),
            frame_cap: frame_cap.to_string(),
            dx11: truthy("AllowD3D11"),
            skip_intro: false,
            choices,
            toggles: TOGGLES.iter().map(|(_, key, _)| truthy(key)).collect(),
            colors: COLOR_KEYS.map(|key| {
                ini.get("Engine.Player", key)
                    .and_then(color_from_ini)
                    .unwrap_or(100)
                    .clamp(0, 125)
            }),
            texture_fix,
            texture_plus,
        }
    }

    /// Writes the settings into `ini`. Normalises an out-of-range frame cap back to 60.
    pub fn apply_to(&mut self, ini: &mut TextFile) {
        let boolean = |v: bool| if v { "True" } else { "False" };

        ini.set_all("ResX", &self.resolution.0.to_string());
        ini.set_all("ResY", &self.resolution.1.to_string());
        ini.set_all("Fullscreen", boolean(self.fullscreen));
        ini.set_all("UseVsync", boolean(self.vsync));
        ini.set_all("AllowD3D11", boolean(self.dx11));
        ini.set_all("Language", LANGUAGES[self.language].0);

        let cap = match self.frame_cap.trim().parse::<i16>() {
            Ok(cap) if cap > 24 => cap.min(i16::MAX - 2),
            _ => 60,
        };
        self.frame_cap = cap.to_string();
        ini.set_all("MaxSmoothedFrameRate", &(cap + 2).to_string());

        for (choice, &selected) in CHOICES.iter().zip(&self.choices) {
            for (key, value) in choice.keys.iter().zip(choice.options[selected].1) {
                ini.set_all(key, value);
            }
        }
        for ((_, key, _), &on) in TOGGLES.iter().zip(&self.toggles) {
            ini.set_all(key, boolean(on));
        }
        for (key, &percent) in COLOR_KEYS.iter().zip(&self.colors) {
            ini.set_all(key, &color_to_ini(percent));
        }

        let [d0, d1, d2, d3] = TEX_DEFAULT;
        let [p0, p1, p2, p3] = TEX_PACK;
        let groups = if self.texture_fix {
            let (world, specular) = if self.texture_plus {
                (p2, d1)
            } else {
                (d2, d2)
            };
            [p0, p1, p2, p2, world, world, specular, p3]
        } else {
            [d0, d1, d1, d1, d2, d2, d2, d3]
        };
        for (name, value) in [
            "Character",
            "CharacterNormalMap",
            "World_Hi",
            "WorldNormalMap_Hi",
            "World",
            "WorldNormalMap",
            "WorldSpecular",
            "UI",
        ]
        .iter()
        .zip(groups)
        {
            ini.set_all(&format!("TEXTUREGROUP_{name}"), value);
        }
    }

    pub fn save(&mut self, paths: &Paths) -> io::Result<()> {
        let engine_path = paths.config("BmEngine.ini");
        let mut engine = TextFile::read(&engine_path)?;
        self.apply_to(&mut engine);
        engine.write(&engine_path)?;

        let user_path = paths.config("UserEngine.ini");
        let mut user = TextFile::read(&user_path)?;
        for line in &mut user.lines {
            if line.contains("Language") {
                *line = format!("Language={}", LANGUAGES[self.language].0);
            }
        }
        user.write(&user_path)?;

        files::set_intro_disabled(paths, self.skip_intro)?;

        for name in ["BmEngine.ini", "UserEngine.ini", "BmInput.ini"] {
            set_read_only(&paths.config(name), true)?;
        }
        Ok(())
    }

    /// Restores the stock BmEngine.ini.
    pub fn reset(paths: &Paths) -> io::Result<Self> {
        let path = paths.config("BmEngine.ini");
        TextFile::parse(files::BM_ENGINE.as_bytes()).write(&path)?;
        set_read_only(&path, true)?;
        Self::load(paths)
    }

    pub fn choice(&mut self, id: Id) -> &mut usize {
        &mut self.choices[id as usize]
    }

    fn toggle(&mut self, id: Toggle, on: bool) {
        self.toggles[id as usize] = on;
    }

    /// The texture pack needs the highest detail mode.
    pub fn enforce_constraints(&mut self) {
        if self.texture_fix {
            *self.choice(Id::Detail) = 2;
        } else {
            self.texture_plus = false;
        }
    }

    pub fn toggle_texture_fix(&mut self) {
        self.texture_fix = !self.texture_fix;
        let pool = *self.choice(Id::PoolSize);
        if self.texture_fix && pool < 2 {
            *self.choice(Id::PoolSize) = 2;
        } else if !self.texture_fix && pool >= 2 {
            *self.choice(Id::PoolSize) = 0;
        }
        self.enforce_constraints();
    }

    fn preset_base(&mut self) {
        self.dx11 = true;
        self.toggles.fill(true);
        *self.choice(Id::Detail) = 2;
        *self.choice(Id::Hbao) = 1;
        *self.choice(Id::ShadowSoftness) = 3;
    }

    fn preset(&mut self, values: [(Id, usize); 8]) {
        for (id, value) in values {
            *self.choice(id) = value;
        }
    }

    pub fn preset_vanilla(&mut self) {
        self.preset_base();
        self.preset([
            (Id::AntiAliasing, 3),
            (Id::Mvss, 0),
            (Id::PhysX, 0),
            (Id::PoolSize, 0),
            (Id::Anisotropy, 0),
            (Id::Tessellation, 3),
            (Id::ShadowQuality, 0),
            (Id::RenderDistance, 0),
        ]);
        self.enforce_constraints();
    }

    pub fn preset_optimized(&mut self, nvidia: bool) {
        self.preset_base();
        self.toggle(Toggle::MotionBlur, false);
        let pool = if self.texture_fix { 2 } else { 0 };
        self.preset([
            (Id::AntiAliasing, 3),
            (Id::Mvss, 2),
            (Id::PhysX, usize::from(nvidia)),
            (Id::PoolSize, pool),
            (Id::Anisotropy, 2),
            (Id::Tessellation, 2),
            (Id::ShadowQuality, 2),
            (Id::RenderDistance, 2),
        ]);
        self.enforce_constraints();
    }

    pub fn preset_ultra(&mut self, nvidia: bool) {
        self.preset_base();
        self.toggle(Toggle::MotionBlur, false);
        let pool = if *self.choice(Id::PoolSize) < 2 && !self.texture_fix {
            1
        } else {
            2
        };
        self.preset([
            (Id::AntiAliasing, 4),
            (Id::Mvss, 3),
            (Id::PhysX, if nvidia { 2 } else { 0 }),
            (Id::PoolSize, pool),
            (Id::Anisotropy, 2),
            (Id::Tessellation, 4),
            (Id::ShadowQuality, 2),
            (Id::RenderDistance, 3),
        ]);
        self.enforce_constraints();
    }
}
