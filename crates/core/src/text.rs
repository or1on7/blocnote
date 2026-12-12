//! Encodages et fins de ligne.
//!
//! En interne, le texte d'un [`crate::Document`] est toujours normalisé en LF
//! (`\n`). La conversion vers l'EOL d'origine n'a lieu qu'à la sauvegarde.
//!
//! UTF-16 est géré en `std` (`str::encode_utf16` / `String::from_utf16_lossy`) :
//! `encoding_rs` suit le standard WHATWG où encoder en « UTF-16BE » produit en
//! réalité de l'ASCII/UTF-16LE — piège évité ici.

use serde::{Deserialize, Serialize};

/// Encodage d'un document texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextEncoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

impl TextEncoding {
    pub fn name(self) -> &'static str {
        match self {
            TextEncoding::Utf8 => "UTF-8",
            TextEncoding::Utf8Bom => "UTF-8 (BOM)",
            TextEncoding::Utf16Le => "UTF-16 LE (BOM)",
            TextEncoding::Utf16Be => "UTF-16 BE (BOM)",
        }
    }

    pub fn all() -> [TextEncoding; 4] {
        [
            TextEncoding::Utf8,
            TextEncoding::Utf8Bom,
            TextEncoding::Utf16Le,
            TextEncoding::Utf16Be,
        ]
    }
}

/// Décode une séquence UTF-16 (sans BOM) en `String`.
fn decode_utf16(bytes: &[u8], big_endian: bool) -> String {
    let (chunks, _remainder) = bytes.as_chunks::<2>();
    let units: Vec<u16> = chunks
        .iter()
        .map(|c| {
            if big_endian {
                u16::from_be_bytes(*c)
            } else {
                u16::from_le_bytes(*c)
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

/// Encode en UTF-16 avec BOM dans l'ordre demandé.
fn encode_utf16(text: &str, big_endian: bool) -> Vec<u8> {
    let mut v = Vec::with_capacity(2 + text.len() * 2);
    if big_endian {
        v.extend_from_slice(b"\xFE\xFF");
        for u in text.encode_utf16() {
            v.extend_from_slice(&u.to_be_bytes());
        }
    } else {
        v.extend_from_slice(b"\xFF\xFE");
        for u in text.encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
    }
    v
}

/// Détecte l'encodage via le BOM et décode les octets en `String`.
pub fn detect_and_decode(bytes: &[u8]) -> (TextEncoding, String) {
    if bytes.starts_with(b"\xEF\xBB\xBF") {
        (
            TextEncoding::Utf8Bom,
            String::from_utf8_lossy(&bytes[3..]).into_owned(),
        )
    } else if bytes.starts_with(b"\xFF\xFE") {
        (TextEncoding::Utf16Le, decode_utf16(&bytes[2..], false))
    } else if bytes.starts_with(b"\xFE\xFF") {
        (TextEncoding::Utf16Be, decode_utf16(&bytes[2..], true))
    } else {
        (
            TextEncoding::Utf8,
            String::from_utf8_lossy(bytes).into_owned(),
        )
    }
}

/// Encode le texte selon l'encodage choisi (BOM inclus si demandé).
pub fn encode(text: &str, encoding: TextEncoding) -> Vec<u8> {
    match encoding {
        TextEncoding::Utf8 => text.as_bytes().to_vec(),
        TextEncoding::Utf8Bom => {
            let mut v = b"\xEF\xBB\xBF".to_vec();
            v.extend_from_slice(text.as_bytes());
            v
        }
        TextEncoding::Utf16Le => encode_utf16(text, false),
        TextEncoding::Utf16Be => encode_utf16(text, true),
    }
}

/// Fin de ligne d'un document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Eol {
    Lf,
    Crlf,
    Cr,
}

impl Eol {
    pub fn name(self) -> &'static str {
        match self {
            Eol::Lf => "LF",
            Eol::Crlf => "CRLF",
            Eol::Cr => "CR",
        }
    }

    pub fn all() -> [Eol; 3] {
        [Eol::Lf, Eol::Crlf, Eol::Cr]
    }

    /// Chaîne littérale de la fin de ligne.
    pub fn as_str(self) -> &'static str {
        match self {
            Eol::Lf => "\n",
            Eol::Crlf => "\r\n",
            Eol::Cr => "\r",
        }
    }

    /// Détecte la fin de ligne dominante d'un texte (CRLF > LF > CR en cas d'égalité).
    pub fn detect(text: &str) -> Eol {
        let crlf = text.matches("\r\n").count();
        let lf = text.matches('\n').count().saturating_sub(crlf);
        let cr = text.matches('\r').count().saturating_sub(crlf);
        if crlf >= lf && crlf >= cr {
            Eol::Crlf
        } else if lf >= cr {
            Eol::Lf
        } else {
            Eol::Cr
        }
    }

    /// Normalise n'importe quelle fin de ligne vers LF (utilisé à l'ouverture).
    pub fn to_lf(text: &str) -> String {
        if text.contains('\r') {
            text.replace("\r\n", "\n").replace('\r', "\n")
        } else {
            text.to_string()
        }
    }

    /// Convertit un texte interne (LF) vers la fin de ligne cible (utilisé à la sauvegarde).
    pub fn from_lf(text: &str, eol: Eol) -> String {
        match eol {
            Eol::Lf => text.to_string(),
            _ => text.replace('\n', eol.as_str()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_bom_utf8() {
        let (enc, s) = detect_and_decode(b"\xEF\xBB\xBFhello");
        assert_eq!(enc, TextEncoding::Utf8Bom);
        assert_eq!(s, "hello");
    }

    #[test]
    fn detect_utf16le_bom() {
        let bytes = b"\xFF\xFEh\x00i\x00";
        let (enc, s) = detect_and_decode(bytes);
        assert_eq!(enc, TextEncoding::Utf16Le);
        assert_eq!(s, "hi");
    }

    #[test]
    fn default_is_utf8_without_bom() {
        let (enc, s) = detect_and_decode("héllo".as_bytes());
        assert_eq!(enc, TextEncoding::Utf8);
        assert_eq!(s, "héllo");
    }

    #[test]
    fn roundtrip_utf16be() {
        let bytes = encode("abc", TextEncoding::Utf16Be);
        assert_eq!(&bytes[..2], b"\xFE\xFF");
        assert_eq!(bytes.len(), 2 + 6);
        assert_eq!(&bytes[2..], b"\x00a\x00b\x00c");
        let (enc, s) = detect_and_decode(&bytes);
        assert_eq!(enc, TextEncoding::Utf16Be);
        assert_eq!(s, "abc");
    }

    #[test]
    fn roundtrip_utf16le_unicode() {
        let bytes = encode("héllo→", TextEncoding::Utf16Le);
        assert_eq!(&bytes[..2], b"\xFF\xFE");
        let (enc, s) = detect_and_decode(&bytes);
        assert_eq!(enc, TextEncoding::Utf16Le);
        assert_eq!(s, "héllo→");
    }

    #[test]
    fn eol_detect_and_convert() {
        assert_eq!(Eol::detect("a\r\nb\r\nc"), Eol::Crlf);
        assert_eq!(Eol::detect("a\nb\n"), Eol::Lf);
        assert_eq!(Eol::detect("a\rb"), Eol::Cr);
        assert_eq!(Eol::to_lf("a\r\nb\rc\n"), "a\nb\nc\n");
        assert_eq!(Eol::from_lf("a\nb\n", Eol::Crlf), "a\r\nb\r\n");
        assert_eq!(Eol::from_lf("a\nb", Eol::Lf), "a\nb");
    }
}
