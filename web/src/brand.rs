//! Single place in Rust for the brand name and mark colour, read from static/brand.js.

use std::sync::OnceLock;

const BRAND_SOURCE: &str = include_str!("../static/brand.js");

fn field(key: &str, fallback: &'static str) -> String {
    let needle = format!("{key}: \"");
    BRAND_SOURCE
        .split_once(&needle)
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(value, _)| value.trim())
        .filter(|v| !v.is_empty())
        .unwrap_or(fallback)
        .to_string()
}

pub fn name() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| field("name", "Smidvi")).as_str()
}

pub fn color() -> &'static str {
    static COLOR: OnceLock<String> = OnceLock::new();
    COLOR.get_or_init(|| field("color", "#e39d5c")).as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_name_and_color_come_from_the_single_brand_file() {
        assert_eq!(name(), "Smidvi");
        assert!(color().starts_with('#') && color().len() == 7);
        assert!(include_str!("../static/icon.svg").contains(color()));
    }
}
