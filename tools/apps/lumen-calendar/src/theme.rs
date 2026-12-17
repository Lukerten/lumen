//! Loads Lumen's base16 palette and slot assignments so the app matches the bar.

use std::{collections::BTreeMap, fs, path::PathBuf};

use serde::Deserialize;
use slint::Color;

#[derive(Deserialize)]
struct ThemeFile {
    palette: BTreeMap<String, String>,
}

#[derive(Deserialize, Default)]
struct FontConfig {
    family: Option<String>,
    size: Option<f32>,
}

#[derive(Deserialize, Default)]
struct ConfigFile {
    rounding: Option<f32>,
    background: Option<String>,
    #[serde(rename = "background-alt")]
    background_alt: Option<String>,
    #[serde(rename = "background-accent")]
    background_accent: Option<String>,
    color: Option<String>,
    #[serde(rename = "color-alt")]
    color_alt: Option<String>,
    #[serde(rename = "color-accent")]
    color_accent: Option<String>,
    #[serde(default)]
    font: FontConfig,
}

#[derive(Default)]
pub struct Palette {
    slots: BTreeMap<String, Color>,
}

impl Palette {
    pub fn slot(&self, slot: &str) -> Color {
        if slot.starts_with('#') {
            return parse_hex(slot).unwrap_or_default();
        }
        self.slots.get(slot).copied().unwrap_or_default()
    }
}

pub struct ResolvedTheme {
    pub palette: Palette,
    pub background: Color,
    pub background_alt: Color,
    pub background_accent: Color,
    pub color: Color,
    pub color_alt: Color,
    pub color_accent: Color,
    pub error: Color,
    pub rounding: f32,
    pub font_family: String,
    pub font_size: f32,
}

pub fn load() -> Result<ResolvedTheme, String> {
    let dir = config_home().join("lumen");
    let theme: ThemeFile = read_yaml(dir.join("theme.yaml"), "LUMEN_THEME_JSON")?
        .ok_or("lumen/theme.yaml is missing")?;
    let config: ConfigFile =
        read_yaml(dir.join("config.yaml"), "LUMEN_CONFIG_JSON")?.unwrap_or_default();

    let slots = theme
        .palette
        .iter()
        .filter_map(|(slot, hex)| parse_hex(hex).map(|color| (slot.clone(), color)))
        .collect();
    let palette = Palette { slots };
    let pick =
        |value: &Option<String>, fallback: &str| palette.slot(value.as_deref().unwrap_or(fallback));

    Ok(ResolvedTheme {
        background: pick(&config.background, "base00"),
        background_alt: pick(&config.background_alt, "base02"),
        background_accent: pick(&config.background_accent, "base01"),
        color: pick(&config.color, "base05"),
        color_alt: pick(&config.color_alt, "base04"),
        color_accent: pick(&config.color_accent, "base0D"),
        error: palette.slot("base08"),
        rounding: config.rounding.unwrap_or(10.0),
        font_family: config.font.family.unwrap_or_else(|| "monospace".into()),
        font_size: config.font.size.unwrap_or(16.0),
        palette,
    })
}

fn config_home() -> PathBuf {
    match std::env::var_os("XDG_CONFIG_HOME") {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"),
    }
}

/// Prefers the pre-parsed JSON the Nix module exports, then the YAML file on disk.
/// JSON is valid YAML, so one parser handles both.
fn read_yaml<T: for<'de> Deserialize<'de>>(path: PathBuf, env: &str) -> Result<Option<T>, String> {
    let text = match std::env::var(env) {
        Ok(text) if !text.is_empty() => text,
        _ => match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(format!("{}: {err}", path.display())),
        },
    };
    serde_saphyr::from_str(&text)
        .map(Some)
        .map_err(|err| format!("{}: {err}", path.display()))
}

fn parse_hex(value: &str) -> Option<Color> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let channel = |range| u8::from_str_radix(&hex[range], 16).ok();
    Some(Color::from_rgb_u8(
        channel(0..2)?,
        channel(2..4)?,
        channel(4..6)?,
    ))
}
