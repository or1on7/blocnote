//! Internationalisation minimaliste : fichiers `.ftl` embarqués (fr / en),
//! parsing ligne par ligne (`clé = valeur`).

use std::collections::HashMap;

const FR: &str = include_str!("../../../resources/i18n/fr.ftl");
const EN: &str = include_str!("../../../resources/i18n/en.ftl");

pub struct I18n {
    map: HashMap<String, String>,
}

impl I18n {
    pub fn load(language: &str) -> Self {
        let src = if language == "en" { EN } else { FR };
        let mut map = HashMap::new();
        for line in src.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        Self { map }
    }

    pub fn t(&self, key: &str) -> String {
        self.map
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_and_en_have_same_keys() {
        let fr = I18n::load("fr");
        let en = I18n::load("en");
        for key in fr.map.keys() {
            assert!(en.map.contains_key(key), "clé manquante en EN : {key}");
        }
        for key in en.map.keys() {
            assert!(fr.map.contains_key(key), "clé manquante en FR : {key}");
        }
    }
}
