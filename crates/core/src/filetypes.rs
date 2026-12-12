//! Types de fichiers reconnus par extension (affichage dans la barre d'état,
//! filtres proposés dans la boîte « Enregistrer sous… », extension par défaut).

use std::path::Path;

/// Un type de fichier : nom affiché + extensions reconnues (minuscules, sans le point).
pub struct FileType {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
}

/// Table des types supportés (ordre = ordre des filtres dans le dialogue).
pub const FILE_TYPES: &[FileType] = &[
    FileType {
        name: "Texte",
        extensions: &["txt", "text", "log", "ini", "cfg", "conf"],
    },
    FileType {
        name: "Markdown",
        extensions: &["md", "markdown"],
    },
    FileType {
        name: "Python",
        extensions: &["py", "pyw", "pyi"],
    },
    FileType {
        name: "JSON",
        extensions: &["json", "jsonc"],
    },
    FileType {
        name: "C",
        extensions: &["c", "h"],
    },
    FileType {
        name: "C++",
        extensions: &["cpp", "cxx", "cc", "hpp", "hh", "hxx", "c++", "h++"],
    },
    FileType {
        name: "Java",
        extensions: &["java"],
    },
    FileType {
        name: "C#",
        extensions: &["cs"],
    },
    FileType {
        name: "XML",
        extensions: &["xml", "xsd", "xsl", "xslt", "resx", "svg", "plist"],
    },
    FileType {
        name: "HTML",
        extensions: &["html", "htm", "xhtml"],
    },
    FileType {
        name: "CSS",
        extensions: &["css", "scss", "less"],
    },
    FileType {
        name: "JavaScript",
        extensions: &["js", "mjs", "cjs", "jsx"],
    },
    FileType {
        name: "TypeScript",
        extensions: &["ts", "mts", "cts", "tsx"],
    },
    FileType {
        name: "Rust",
        extensions: &["rs"],
    },
    FileType {
        name: "Go",
        extensions: &["go"],
    },
    FileType {
        name: "TOML",
        extensions: &["toml"],
    },
    FileType {
        name: "YAML",
        extensions: &["yaml", "yml"],
    },
    FileType {
        name: "Shell",
        extensions: &["sh", "bash", "zsh"],
    },
    FileType {
        name: "CSV",
        extensions: &["csv", "tsv"],
    },
];

/// Type de fichier correspondant au chemin (d'après l'extension, insensible à la casse).
pub fn file_type_for_path(path: &Path) -> Option<&'static FileType> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    FILE_TYPES
        .iter()
        .find(|ft| ft.extensions.iter().any(|e| *e == ext))
}

/// Nom du type affiché dans la barre d'état (« Texte » si inconnu).
pub fn file_type_name_for_path(path: &Path) -> &'static str {
    file_type_for_path(path)
        .map(|ft| ft.name)
        .unwrap_or("Texte")
}

/// Extension par défaut pour un chemin (son extension si elle a un type connu,
/// sinon l'extension du type, sinon "txt").
pub fn default_extension(path: &Path) -> &'static str {
    if let Some(ft) = file_type_for_path(path) {
        return ft.extensions[0];
    }
    "txt"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_requested_types() {
        let cases = [
            ("a.py", "Python"),
            ("a.PY", "Python"),
            ("a.json", "JSON"),
            ("a.c", "C"),
            ("a.h", "C"),
            ("a.cpp", "C++"),
            ("a.c++", "C++"),
            ("a.hpp", "C++"),
            ("a.java", "Java"),
            ("a.xml", "XML"),
            ("a.svg", "XML"),
            ("a.html", "HTML"),
            ("a.htm", "HTML"),
            ("a.css", "CSS"),
            ("a.js", "JavaScript"),
            ("a.jsx", "JavaScript"),
            ("a.rs", "Rust"),
            ("a.unknownext", "Texte"),
        ];
        for (file, expected) in cases {
            assert_eq!(file_type_name_for_path(Path::new(file)), expected, "{file}");
        }
    }

    #[test]
    fn default_extension_follows_type() {
        assert_eq!(default_extension(Path::new("x.py")), "py");
        assert_eq!(default_extension(Path::new("x")), "txt");
        assert_eq!(default_extension(Path::new("x.zzz")), "txt");
    }

    #[test]
    fn no_duplicate_extensions() {
        let mut all: Vec<&str> = FILE_TYPES
            .iter()
            .flat_map(|ft| ft.extensions.iter().copied())
            .collect();
        all.sort_unstable();
        let before = all.len();
        all.dedup();
        assert_eq!(all.len(), before, "extensions en double dans FILE_TYPES");
    }
}
