//! The colours, fonts and margins of everything Glyphlow draws, and the serde
//! plumbing that lets them be written as hex strings and `Name:size` fonts.

use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::CGColor;
use objc2_foundation::{NSString, ns_string};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct GlyphlowTheme {
    #[serde(with = "nsfont_format", default = "default_hint_font")]
    pub hint_font: Retained<NSFont>,
    #[serde(default = "default_hint_margin")]
    pub hint_margin_size: u8,
    #[serde(with = "cgcolor_format", default = "default_hint_bg")]
    pub hint_bg_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_hint_fg")]
    pub hint_fg_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_hint_hl")]
    pub hint_hl_color: CFRetained<CGColor>,
    #[serde(with = "nsfont_format", default = "default_menu_font")]
    pub menu_font: Retained<NSFont>,
    #[serde(default = "default_menu_margin")]
    pub menu_margin_size: u8,
    #[serde(with = "cgcolor_format", default = "default_menu_bg")]
    pub menu_bg_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_menu_fg")]
    pub menu_fg_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_menu_hl")]
    pub menu_hl_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_menu_text_hl")]
    pub menu_text_hl_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_menu_header_hl")]
    pub menu_header_hl_color: CFRetained<CGColor>,
    #[serde(with = "cgcolor_format", default = "default_menu_error_hl")]
    pub menu_error_hl_color: CFRetained<CGColor>,
    #[serde(with = "vec_cgcolor_format", default = "default_frame_colors")]
    pub frame_colors: Vec<CFRetained<CGColor>>,
    #[serde(with = "cgcolor_format", default = "default_shadow_color")]
    pub shadow_color: CFRetained<CGColor>,
    #[serde(default = "default_enable_animation")]
    pub enable_animation: bool,
}

pub(super) fn default_hint_font() -> Retained<NSFont> {
    NSFont::fontWithName_size(ns_string!("Andale Mono"), 12.0).expect("Default font should exist.")
}
fn default_hint_margin() -> u8 {
    3
}
pub(super) fn default_hint_bg() -> CFRetained<CGColor> {
    color_from_hex("#769ff0d0")
}
pub(super) fn default_hint_fg() -> CFRetained<CGColor> {
    color_from_hex("#111726ff")
}
fn default_hint_hl() -> CFRetained<CGColor> {
    color_from_hex("#11172620")
}
fn default_menu_font() -> Retained<NSFont> {
    NSFont::fontWithName_size(ns_string!("Andale Mono"), 20.0).expect("Default font should exist.")
}
fn default_menu_margin() -> u8 {
    10
}
fn default_menu_bg() -> CFRetained<CGColor> {
    color_from_hex("#111726dd")
}
fn default_menu_fg() -> CFRetained<CGColor> {
    color_from_hex("#a3aed2ff")
}
fn default_menu_hl() -> CFRetained<CGColor> {
    color_from_hex("#769ff0d0")
}
fn default_menu_text_hl() -> CFRetained<CGColor> {
    color_from_hex("#9ece6aff")
}
fn default_menu_header_hl() -> CFRetained<CGColor> {
    color_from_hex("#e0af68ff")
}
fn default_menu_error_hl() -> CFRetained<CGColor> {
    color_from_hex("#f7768eff")
}
fn default_frame_colors() -> Vec<CFRetained<CGColor>> {
    vec![
        color_from_hex("#e0af68ff"),
        color_from_hex("#9ece6aff"),
        color_from_hex("#bb9af7ff"),
        color_from_hex("#f7768eff"),
    ]
}
fn default_shadow_color() -> CFRetained<CGColor> {
    color_from_hex("#414868d0")
}
fn default_enable_animation() -> bool {
    true
}

impl Default for GlyphlowTheme {
    fn default() -> Self {
        Self {
            hint_font: default_hint_font(),
            hint_margin_size: default_hint_margin(),
            hint_bg_color: default_hint_bg(),
            hint_fg_color: default_hint_fg(),
            hint_hl_color: default_hint_hl(),
            menu_font: default_menu_font(),
            menu_margin_size: default_menu_margin(),
            menu_bg_color: default_menu_bg(),
            menu_fg_color: default_menu_fg(),
            menu_hl_color: default_menu_hl(),
            menu_text_hl_color: default_menu_text_hl(),
            menu_header_hl_color: default_menu_header_hl(),
            menu_error_hl_color: default_menu_error_hl(),
            frame_colors: default_frame_colors(),
            shadow_color: default_shadow_color(),
            enable_animation: default_enable_animation(),
        }
    }
}

pub(super) fn default_theme() -> GlyphlowTheme {
    GlyphlowTheme::default()
}

fn hex_to_rgba(hex: &str) -> Option<(f64, f64, f64, f64)> {
    let hex = hex.trim_start_matches('#');
    let to_float = |i: std::ops::Range<usize>| -> Option<f64> {
        hex.get(i)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .map(|iu8| iu8 as f64 / 255.0)
    };
    let r = to_float(0..2)?;
    let g = to_float(2..4)?;
    let b = to_float(4..6)?;
    let a = if hex.len() == 8 { to_float(6..8)? } else { 1.0 };
    Some((r, g, b, a))
}

fn color_try_from_hex(hex: &str) -> Option<CFRetained<CGColor>> {
    let (r, g, b, a) = hex_to_rgba(hex)?;
    Some(CGColor::new_generic_rgb(r, g, b, a))
}

pub(super) fn color_from_hex(hex: &str) -> CFRetained<CGColor> {
    color_try_from_hex(hex).expect("Invalid color")
}

pub fn cgcolor_to_rgba(cgcolor: &CFRetained<CGColor>) -> Option<(u8, u8, u8, u8)> {
    unsafe {
        let ptr = CGColor::components(Some(cgcolor));
        if !ptr.is_null() {
            let r = *ptr.offset(0) * 255.0;
            let g = *ptr.offset(1) * 255.0;
            let b = *ptr.offset(2) * 255.0;
            let a = *ptr.offset(3) * 255.0;
            Some((r as u8, g as u8, b as u8, a as u8))
        } else {
            None
        }
    }
}

pub(super) mod cgcolor_format {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S>(color: &CFRetained<CGColor>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let Some((r, g, b, a)) = cgcolor_to_rgba(color) else {
            return Err(serde::ser::Error::custom(
                "Failed to convert color {color:?} to hex string.",
            ));
        };
        let s = if a == 255 {
            format!("#{:02x}{:02x}{:02x}", r, g, b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", r, g, b, a)
        };
        serializer.serialize_str(&s)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<CFRetained<CGColor>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        color_try_from_hex(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("Invalid color: {}", s)))
    }
}

pub(super) mod nsfont_format {
    use super::*;
    use serde::{Deserializer, Serializer};

    // --- Serialization: NSFont -> e.g. "Helvetica:15" ---
    pub fn serialize<S>(font: &Retained<NSFont>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let name = NSFont::fontName(font);
        let size = NSFont::pointSize(font);
        let s = format!("{}:{}", name, size);
        serializer.serialize_str(&s)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Retained<NSFont>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        let mut iter = s.split(':');
        let name = iter
            .next()
            .ok_or_else(|| serde::de::Error::custom("Missing font name."))?
            .trim();
        let size = if let Some(num_str) = iter.next() {
            num_str
                .parse::<f64>()
                .map_err(|e| serde::de::Error::custom(format!("Invalid font size: {e}")))?
        } else {
            NSFont::systemFontSize()
        };
        NSFont::fontWithName_size(&NSString::from_str(name), size).ok_or_else(|| {
            serde::de::Error::custom(format!("Failed to find font with name {name}."))
        })
    }
}

pub(super) mod vec_cgcolor_format {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S>(v: &[CFRetained<CGColor>], s: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // Use a local wrapper to bridge the "with" module to the vector
        #[derive(Serialize)]
        struct Wrapper<'a>(#[serde(with = "cgcolor_format")] &'a CFRetained<CGColor>);

        v.iter().map(Wrapper).collect::<Vec<_>>().serialize(s)
    }

    pub fn deserialize<'de, D>(d: D) -> Result<Vec<CFRetained<CGColor>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Wrapper(#[serde(with = "cgcolor_format")] CFRetained<CGColor>);

        let vec = Vec::<Wrapper>::deserialize(d)?;
        Ok(vec.into_iter().map(|w| w.0).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hex_color_conversion() {
        let hex = "#ff000080"; // 50% transparent red
        let color = color_try_from_hex(hex).expect("Should parse valid hex");

        let (r, g, b, a) = cgcolor_to_rgba(&color).expect("Should extract components");

        assert_eq!(r, 255);
        assert_eq!(g, 0);
        assert_eq!(b, 0);
        assert_eq!(a, 128); // 0.5 * 255
    }

    #[test]
    fn test_hex_no_alpha() {
        let hex_6 = "#FF00FF";
        let (r, g, b, a) = hex_to_rgba(hex_6).expect("Should parse 6-digit hex");

        assert_eq!(r, 1.0);
        assert_eq!(g, 0.0);
        assert_eq!(b, 1.0);
        assert_eq!(a, 1.0);
    }

    #[test]
    fn test_theme_toml_roundtrip() {
        let mut theme = GlyphlowTheme::default();
        let custom_color = color_from_hex("#aabbccff");
        theme.hint_bg_color = custom_color;

        let toml_str = toml::to_string(&theme).expect("Should serialize theme");

        // Ensure our custom color string is present in the TOML
        assert!(toml_str.contains("#aabbcc"));

        let decoded: GlyphlowTheme = toml::from_str(&toml_str).expect("Should deserialize theme");

        // Verify the font name survived
        let font_name = NSFont::fontName(&decoded.hint_font).to_string();
        assert_eq!(font_name, "AndaleMono"); // NSFont often strips spaces in fontName
    }
}
