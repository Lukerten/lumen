use crate::Urgency;
use serde::Serialize;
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageData {
    pub width: i32,
    pub height: i32,
    pub rowstride: i32,
    pub has_alpha: bool,
    pub bits_per_sample: i32,
    pub channels: i32,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationInput {
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<Action>,
    pub urgency: Urgency,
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
        validate_markup(&self.body)?;
        if self
            .image
            .as_ref()
            .is_some_and(|image| image.bytes.len() > MAX_IMAGE_BYTES)
        {
            return Err(ValidationError::ImageTooLarge);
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
    #[error("body contains unsupported or malformed markup")]
    InvalidMarkup,
}

/// Accepts only balanced, attribute-free emphasis tags and escaped text entities.
/// Restricting attributes excludes URI handlers and other renderer-active content.
pub fn validate_markup(markup: &str) -> Result<(), ValidationError> {
    let mut open_tags = Vec::<&str>::new();
    let mut remaining = markup;
    while let Some((before, after_open)) = remaining.split_once('<') {
        validate_entities(before)?;
        let (tag, after_close) = after_open
            .split_once('>')
            .ok_or(ValidationError::InvalidMarkup)?;
        let (closing, name) = tag
            .strip_prefix('/')
            .map_or((false, tag), |name| (true, name));
        if !["b", "i", "u", "s", "tt", "small", "big", "sub", "sup", "br"].contains(&name) {
            return Err(ValidationError::InvalidMarkup);
        }
        if name == "br" {
            if closing {
                return Err(ValidationError::InvalidMarkup);
            }
        } else if closing {
            if open_tags.pop() != Some(name) {
                return Err(ValidationError::InvalidMarkup);
            }
        } else {
            open_tags.push(name);
        }
        remaining = after_close;
    }
    validate_entities(remaining)?;
    if open_tags.is_empty() {
        Ok(())
    } else {
        Err(ValidationError::InvalidMarkup)
    }
}

fn validate_entities(text: &str) -> Result<(), ValidationError> {
    let mut remaining = text;
    while let Some((_, entity)) = remaining.split_once('&') {
        let (name, rest) = entity
            .split_once(';')
            .ok_or(ValidationError::InvalidMarkup)?;
        let known = ["amp", "lt", "gt", "quot", "apos"].contains(&name)
            || (name.starts_with('#')
                && name[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .is_some());
        if !known {
            return Err(ValidationError::InvalidMarkup);
        }
        remaining = rest;
    }
    Ok(())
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
    if width <= 0
        || height <= 0
        || width > MAX_IMAGE_DIMENSION
        || height > MAX_IMAGE_DIMENSION
        || bits != 8
        || ![3, 4].contains(&channels)
        || has_alpha != (channels == 4)
        || rowstride < width.saturating_mul(channels)
        || (rowstride as usize).saturating_mul(height as usize) != bytes.len()
        || bytes.len() > MAX_IMAGE_BYTES
    {
        return Err(ValidationError::InvalidImage);
    }
    Ok(ImageData {
        width,
        height,
        rowstride,
        has_alpha,
        bits_per_sample: bits,
        channels,
        bytes: bytes.to_vec(),
    })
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
    fn markup_policy_accepts_simple_balanced_tags_and_rejects_active_or_broken_markup() {
        assert!(validate_markup("hello <b>world</b>").is_ok());
        assert!(validate_markup("Fish &amp; chips").is_ok());
        assert_eq!(
            validate_markup("<b>broken</i>"),
            Err(ValidationError::InvalidMarkup)
        );
        assert_eq!(
            validate_markup("<a href='javascript:x'>x</a>"),
            Err(ValidationError::InvalidMarkup)
        );
        assert_eq!(
            validate_markup("unescaped & text"),
            Err(ValidationError::InvalidMarkup)
        );
    }
}
