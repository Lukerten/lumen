use crate::Urgency;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use serde::{Serialize, Serializer};
use std::collections::BTreeMap;

pub const MAX_TEXT_BYTES: usize = 64 * 1024;
pub const MAX_ACTIONS: usize = 32;
pub const MAX_IMAGE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_IMAGE_DIMENSION: i32 = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub key: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageData {
    pub width: i32,
    pub height: i32,
    pub rowstride: i32,
    pub has_alpha: bool,
    pub bits_per_sample: i32,
    pub channels: i32,
    pub bytes: Vec<u8>,
}

impl Serialize for ImageData {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let uri = self.data_uri().map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&uri)
    }
}

impl ImageData {
    pub fn data_uri(&self) -> Result<String, Box<dyn std::error::Error>> {
        validate_image_data(self)?;
        let row_bytes = self.width as usize * self.channels as usize;
        let mut pixels = Vec::with_capacity(row_bytes * self.height as usize);
        for row in self.bytes.chunks_exact(self.rowstride as usize) {
            pixels.extend_from_slice(&row[..row_bytes]);
        }

        let mut png = Vec::new();
        PngEncoder::new(&mut png).write_image(
            &pixels,
            self.width as u32,
            self.height as u32,
            if self.has_alpha {
                ExtendedColorType::Rgba8
            } else {
                ExtendedColorType::Rgb8
            },
        )?;
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(png)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationInput {
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<Action>,
    pub urgency: Urgency,
    pub resident: bool,
    pub expire_timeout: i32,
    pub image: Option<ImageData>,
    pub hints: BTreeMap<String, String>,
    pub activation_token: Option<String>,
}

impl NotificationInput {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if [&self.app_name, &self.app_icon, &self.summary, &self.body]
            .iter()
            .any(|text| text.len() > MAX_TEXT_BYTES)
            || self.hints.values().any(|text| text.len() > MAX_TEXT_BYTES)
            || self
                .activation_token
                .as_ref()
                .is_some_and(|token| token.len() > MAX_TEXT_BYTES)
            || self
                .actions
                .iter()
                .any(|a| a.key.len() > MAX_TEXT_BYTES || a.label.len() > MAX_TEXT_BYTES)
        {
            return Err(ValidationError::TextTooLarge);
        }
        if self.actions.len() > MAX_ACTIONS {
            return Err(ValidationError::TooManyActions);
        }
        if self.expire_timeout < -1 {
            return Err(ValidationError::InvalidTimeout);
        }
        if self
            .image
            .as_ref()
            .is_some_and(|image| image.bytes.len() > MAX_IMAGE_BYTES)
        {
            return Err(ValidationError::ImageTooLarge);
        }
        if let Some(image) = &self.image {
            validate_image_data(image)?;
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ValidationError {
    #[error("notification text exceeds the size limit")]
    TextTooLarge,
    #[error("too many actions")]
    TooManyActions,
    #[error("image payload exceeds the size limit")]
    ImageTooLarge,
    #[error("invalid expiration timeout")]
    InvalidTimeout,
    #[error("invalid image dimensions or payload")]
    InvalidImage,
}

/// Produces Qt RichText with only attribute-free emphasis and line breaks.
/// If the markup cannot be interpreted safely, render the whole body as literal text.
pub(crate) fn render_body(body: &str) -> String {
    let normalized;
    let body = if body.contains('\r') {
        normalized = body.replace("\r\n", "\n").replace('\r', "\n");
        &normalized
    } else {
        body
    };
    sanitize_markup(body).unwrap_or_else(|| {
        let mut escaped = String::with_capacity(body.len());
        push_escaped_text(&mut escaped, body);
        escaped
    })
}

fn sanitize_markup(mut remaining: &str) -> Option<String> {
    let mut markup = String::with_capacity(remaining.len());
    let mut open_tags = Vec::new();
    while let Some(index) = remaining.find(['<', '&', '>', '\n']) {
        let (text, token) = remaining.split_at(index);
        markup.push_str(text);
        remaining = append_markup_token(&mut markup, token, &mut open_tags)?;
    }
    markup.push_str(remaining);
    open_tags.is_empty().then_some(markup)
}

fn append_markup_token<'a>(
    markup: &mut String,
    token: &'a str,
    open_tags: &mut Vec<&'a str>,
) -> Option<&'a str> {
    let (delimiter, rest) = token.split_at(1);
    let next = match delimiter {
        "<" if rest.starts_with(|ch: char| ch.is_ascii_alphabetic() || "/!?".contains(ch)) => {
            Some(consume_safe_tag(rest, open_tags)?)
        }
        "&" => consume_entity(rest),
        _ => None,
    };
    if let Some(next) = next {
        markup.push_str(&token[..token.len() - next.len()]);
        return Some(next);
    }
    push_escaped_text(markup, delimiter);
    Some(rest)
}

fn consume_safe_tag<'a>(text: &'a str, open_tags: &mut Vec<&'a str>) -> Option<&'a str> {
    let (tag, terminator) = text.split_at(text.find(['<', '>'])?);
    let rest = terminator.strip_prefix('>')?;
    if tag == "br" {
        return Some(rest);
    }
    if let Some(name) = tag.strip_prefix('/') {
        return (open_tags.pop() == Some(name)).then_some(rest);
    }
    if !matches!(
        tag,
        "b" | "i" | "u" | "s" | "tt" | "small" | "big" | "sub" | "sup"
    ) {
        return None;
    }
    open_tags.push(tag);
    Some(rest)
}

fn consume_entity(text: &str) -> Option<&str> {
    let end = text.find(|ch: char| !ch.is_ascii_alphanumeric() && ch != '#')?;
    let (name, terminator) = text.split_at(end);
    let rest = terminator.strip_prefix(';')?;
    let is_named_entity = matches!(name, "amp" | "lt" | "gt" | "quot" | "apos");
    let is_decimal_entity = name
        .strip_prefix('#')
        .and_then(|decimal| decimal.parse().ok())
        .and_then(char::from_u32)
        .is_some();
    (is_named_entity || is_decimal_entity).then_some(rest)
}

fn push_escaped_text(markup: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => markup.push_str("&amp;"),
            '<' => markup.push_str("&lt;"),
            '>' => markup.push_str("&gt;"),
            '\n' => markup.push_str("<br>"),
            _ => markup.push(ch),
        }
    }
}

pub fn validate_image(
    width: i32,
    height: i32,
    rowstride: i32,
    has_alpha: bool,
    bits: i32,
    channels: i32,
    bytes: &[u8],
) -> Result<ImageData, ValidationError> {
    let image = ImageData {
        width,
        height,
        rowstride,
        has_alpha,
        bits_per_sample: bits,
        channels,
        bytes: bytes.to_vec(),
    };
    validate_image_data(&image)?;
    Ok(image)
}

fn validate_image_data(image: &ImageData) -> Result<(), ValidationError> {
    let ImageData {
        width,
        height,
        rowstride,
        has_alpha,
        bits_per_sample: bits,
        channels,
        bytes,
    } = image;
    if *width <= 0
        || *height <= 0
        || *width > MAX_IMAGE_DIMENSION
        || *height > MAX_IMAGE_DIMENSION
        || *bits != 8
        || ![3, 4].contains(channels)
        || *has_alpha != (*channels == 4)
        || *rowstride < width.saturating_mul(*channels)
        || (*rowstride as usize).saturating_mul(*height as usize) != bytes.len()
        || bytes.len() > MAX_IMAGE_BYTES
    {
        return Err(ValidationError::InvalidImage);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_payload_requires_consistent_bounded_dimensions() {
        assert!(validate_image(2, 2, 6, false, 8, 3, &[0; 12]).is_ok());
        assert_eq!(
            validate_image(2, 2, 5, false, 8, 3, &[0; 10]),
            Err(ValidationError::InvalidImage)
        );
        assert_eq!(
            validate_image(MAX_IMAGE_DIMENSION + 1, 1, 12, false, 8, 3, &[0; 12]),
            Err(ValidationError::InvalidImage)
        );
    }

    #[test]
    fn image_serializes_as_png_data_uri_and_discards_row_padding() {
        let image = ImageData {
            width: 1,
            height: 2,
            rowstride: 4,
            has_alpha: false,
            bits_per_sample: 8,
            channels: 3,
            bytes: vec![255, 0, 0, 99, 0, 255, 0, 99],
        };
        let uri = serde_json::to_value(&image).unwrap();
        let encoded = uri
            .as_str()
            .unwrap()
            .strip_prefix("data:image/png;base64,")
            .unwrap();
        let png = STANDARD.decode(encoded).unwrap();
        let decoded = image::load_from_memory(&png).unwrap().to_rgb8();
        assert_eq!(decoded.dimensions(), (1, 2));
        assert_eq!(decoded.as_raw(), &[255, 0, 0, 0, 255, 0]);
    }

    #[test]
    fn body_escapes_plain_text_and_preserves_line_breaks() {
        assert_eq!(
            render_body("Café & tea\r\n2 < 3 > 1\n&bogus; && <"),
            "Café &amp; tea<br>2 &lt; 3 &gt; 1<br>&amp;bogus; &amp;&amp; &lt;"
        );
    }

    #[test]
    fn body_keeps_supported_emphasis_and_entities_without_double_escaping() {
        let markup = "<b><i>x</i></b><u>y</u><s>z</s><tt>t</tt><small>s</small>\
                      <big>b</big><sub>1</sub><sup>2</sup><br>&amp; &lt; &gt; &quot; &apos; &#65;";
        assert_eq!(render_body(markup), markup);
        assert_eq!(
            render_body("<b>Fish & chips, 2 < 3</b>"),
            "<b>Fish &amp; chips, 2 &lt; 3</b>"
        );
    }

    #[test]
    fn body_falls_back_to_literal_text_for_malformed_or_unsupported_markup() {
        for (markup, escaped) in [
            ("<b>broken</i>", "&lt;b&gt;broken&lt;/i&gt;"),
            ("<b>unclosed", "&lt;b&gt;unclosed"),
            ("</br>", "&lt;/br&gt;"),
            ("<b", "&lt;b"),
            ("<em>x &amp; y</em>", "&lt;em&gt;x &amp;amp; y&lt;/em&gt;"),
        ] {
            assert_eq!(render_body(markup), escaped);
        }
    }

    #[test]
    fn body_never_passes_active_tags_or_attributes_to_rich_text() {
        for markup in [
            "<script>unsafe</script>",
            "<!--comment--><img src='https://example.invalid/track'>",
            "<IMG SRC='file:///tmp/image.png'>",
            "<a href='javascript:x'>link</a>",
            "<b style='background-image: url(file:///tmp/image.png)'>text</b>",
        ] {
            let rendered = render_body(markup);
            assert!(rendered.starts_with("&lt;"), "{rendered}");
            assert!(!rendered.contains(['<', '>']), "{rendered}");
        }
        assert_eq!(
            render_body("&#60;img src='file:///tmp/image.png'&#62; &lt;b&gt;"),
            "&#60;img src='file:///tmp/image.png'&#62; &lt;b&gt;"
        );
    }
}
