use gpui::{Hsla, Pixels, Rgba, SharedString, px, rgb};

use crate::{theme::ResolvedTheme, types::Rgb};

#[derive(Clone, Debug)]
pub struct UiTheme {
    pub background: Hsla,
    pub background_alt: Hsla,
    pub background_accent: Hsla,
    pub color: Hsla,
    pub color_alt: Hsla,
    pub color_accent: Hsla,
    pub error: Hsla,
    pub rounding: f32,
    pub font_family: SharedString,
    pub em: f32,
}

impl From<&ResolvedTheme> for UiTheme {
    fn from(resolved: &ResolvedTheme) -> Self {
        Self {
            background: rgb_to_hsla(resolved.background),
            background_alt: rgb_to_hsla(resolved.background_alt),
            background_accent: rgb_to_hsla(resolved.background_accent),
            color: rgb_to_hsla(resolved.color),
            color_alt: rgb_to_hsla(resolved.color_alt),
            color_accent: rgb_to_hsla(resolved.color_accent),
            error: rgb_to_hsla(resolved.error),
            rounding: resolved.rounding,
            font_family: SharedString::from(resolved.font_family.clone()),
            em: resolved.font_size,
        }
    }
}

impl Default for UiTheme {
    fn default() -> Self {
        Self::from(&ResolvedTheme::default())
    }
}

impl UiTheme {
    pub fn em(&self, factor: f32) -> Pixels {
        px(self.em * factor)
    }

    pub fn radius(&self, factor: f32) -> Pixels {
        px(self.rounding * factor)
    }

    pub fn field_height(&self) -> Pixels {
        self.em(2.5)
    }

    pub fn field_inset(&self) -> Pixels {
        self.em(0.7)
    }

    pub fn field_font_size(&self) -> Pixels {
        self.em(0.85)
    }

    pub fn title_font_size(&self) -> Pixels {
        self.em(1.3)
    }

    pub fn section_font_size(&self) -> Pixels {
        self.em(1.0)
    }

    pub fn body_font_size(&self) -> Pixels {
        self.em(0.78)
    }

    pub fn caption_font_size(&self) -> Pixels {
        self.em(0.72)
    }

    pub fn sidebar_fade(&self) -> Hsla {
        mix_hsla(self.background, self.background_accent, 0.5)
    }
}

pub fn rgb_to_hsla(color: Rgb) -> Hsla {
    rgb(color.to_u32()).into()
}

pub fn with_alpha(mut color: Hsla, alpha: f32) -> Hsla {
    color.a = alpha;
    color
}

pub fn brighter(color: Hsla, factor: f32) -> Hsla {
    let rgba: Rgba = color.into();
    Rgba {
        r: (rgba.r * (1.0 + factor)).min(1.0),
        g: (rgba.g * (1.0 + factor)).min(1.0),
        b: (rgba.b * (1.0 + factor)).min(1.0),
        a: rgba.a,
    }
    .into()
}

pub fn mix_hsla(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let ra: Rgba = a.into();
    let rb: Rgba = b.into();
    let inv = 1.0 - t;
    Rgba {
        r: ra.r * inv + rb.r * t,
        g: ra.g * inv + rb.g * t,
        b: ra.b * inv + rb.b * t,
        a: ra.a * inv + rb.a * t,
    }
    .into()
}
