// Shared by the web and desktop front ends. Never translate user data.
use std::collections::HashMap;
use std::sync::LazyLock;

pub const LANGUAGES: [&str; 5] = ["en", "nl", "de", "fr", "es"];

pub fn normalize(tag: &str) -> &'static str {
    let code = tag.trim().split(['-', '_']).next().unwrap_or_default();
    LANGUAGES
        .into_iter()
        .find(|x| x.eq_ignore_ascii_case(code))
        .unwrap_or("en")
}

type Catalog = HashMap<String, [String; 3]>;
static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("catalog.json")).expect("checked translation catalog")
});

pub fn lookup(lang: &str, en: &str) -> Option<&'static str> {
    let index = match lang {
        "de" => 0,
        "fr" => 1,
        "es" => 2,
        _ => return None,
    };
    CATALOG.get(en).map(|row| row[index].as_str())
}
