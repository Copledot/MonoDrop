//! Persistencia atómica de preferencias del usuario, presets rápidos y
//! formateo limpio de notas de versión de GitHub.

use crate::{engine::write_atomic, i18n::Lang};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use tracing::warn;

fn default_rate_limit() -> String {
    "unlimited".into()
}

fn default_fragments() -> u8 {
    4
}

fn default_retries() -> String {
    "5".into()
}

fn default_true() -> bool {
    true
}

fn default_max_concurrent() -> u8 {
    2
}

/// Combinación rápida de modo, calidad y formato aplicable en un clic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub is_audio: bool,
    pub quality: String,
    pub format: String,
    pub audio_quality: String,
}

/// Presets incluidos por defecto en la primera ejecución.
pub fn default_presets() -> Vec<Preset> {
    vec![
        Preset {
            name: "1080p MP4".into(),
            is_audio: false,
            quality: "1080".into(),
            format: "mp4".into(),
            audio_quality: "0".into(),
        },
        Preset {
            name: "MP3 320k".into(),
            is_audio: true,
            quality: "best".into(),
            format: "mp3".into(),
            audio_quality: "320K".into(),
        },
        Preset {
            name: "Audio FLAC".into(),
            is_audio: true,
            quality: "best".into(),
            format: "flac".into(),
            audio_quality: "0".into(),
        },
    ]
}

/// Filtro rápido de la columna de descargas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobFilter {
    All,
    Active,
    Paused,
    Done,
}

/// Preferencias persistentes del usuario almacenadas en `%LOCALAPPDATA%\MonoDrop\settings.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSettings {
    pub dark_mode: bool,
    pub lang: Lang,
    pub output_dir: String,
    #[serde(default = "default_rate_limit")]
    pub rate_limit: String,
    #[serde(default = "default_fragments")]
    pub concurrent_fragments: u8,
    #[serde(default = "default_retries")]
    pub retries: String,
    #[serde(default)]
    pub proxy: String,
    #[serde(default = "default_true")]
    pub embed_metadata: bool,
    #[serde(default = "default_max_concurrent")]
    pub max_concurrent_downloads: u8,
    #[serde(default = "default_true")]
    pub notify_on_complete: bool,
    #[serde(default)]
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub show_presets: bool,
    #[serde(default = "default_presets")]
    pub presets: Vec<Preset>,
    #[serde(default)]
    pub cookies_file: String,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            dark_mode: true,
            lang: Lang::Es,
            output_dir: String::new(),
            rate_limit: default_rate_limit(),
            concurrent_fragments: default_fragments(),
            retries: default_retries(),
            proxy: String::new(),
            embed_metadata: true,
            max_concurrent_downloads: default_max_concurrent(),
            notify_on_complete: true,
            minimize_to_tray: false,
            show_presets: true,
            presets: default_presets(),
            cookies_file: String::new(),
        }
    }
}

fn settings_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MonoDrop")
        .join("settings.json")
}

/// Carga la configuración del usuario o devuelve valores seguros por defecto.
pub fn load_settings() -> UserSettings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Guarda la configuración de forma atómica (`*.tmp` + `rename`).
pub fn save_settings(s: &UserSettings) {
    let path = settings_path();
    match serde_json::to_string_pretty(s) {
        Ok(json) => {
            if let Err(err) = write_atomic(&path, &json) {
                warn!("failed saving settings to {}: {err}", path.display());
            }
        }
        Err(err) => warn!("failed serializing settings: {err}"),
    }
}

/// Convierte un idioma a su código BCP-47 corto para el dropdown.
pub fn lang_to_code(l: Lang) -> &'static str {
    match l {
        Lang::Es => "es",
        Lang::En => "en",
        Lang::ZhCn => "zh-CN",
        Lang::ZhTw => "zh-TW",
        Lang::It => "it",
        Lang::Fr => "fr",
        Lang::Pt => "pt",
        Lang::Ja => "ja",
        Lang::De => "de",
    }
}

/// Convierte un código BCP-47 corto a `Lang`.
pub fn code_to_lang(code: &str) -> Lang {
    match code {
        "en" => Lang::En,
        "zh-CN" => Lang::ZhCn,
        "zh-TW" => Lang::ZhTw,
        "it" => Lang::It,
        "fr" => Lang::Fr,
        "pt" => Lang::Pt,
        "ja" => Lang::Ja,
        "de" => Lang::De,
        _ => Lang::Es,
    }
}

/// Indica si el idioma activo requiere cargar la fuente de respaldo CJK.
pub fn lang_needs_cjk(lang: Lang) -> bool {
    matches!(lang, Lang::ZhCn | Lang::ZhTw | Lang::Ja)
}

/// Extrae un resumen limpio (sin Markdown crudo) de las notas de un release de GitHub.
pub fn summarize_release_notes(raw: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut skip_section = false;
    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            let heading = line.trim_start_matches('#').trim().to_lowercase();
            skip_section = heading.contains("descarga") || heading.contains("download");
            continue;
        }
        if skip_section {
            continue;
        }
        let bullet = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("• "));
        let Some(content) = bullet else {
            continue;
        };
        let cleaned = strip_markdown_inline(content);
        if cleaned.is_empty() {
            continue;
        }
        let short = if let Some((head, _)) = cleaned.split_once(':') {
            let h = head.trim();
            if h.chars().count() >= 10 && h.chars().count() <= 72 {
                h.to_string()
            } else {
                truncate_chars(&cleaned, 76)
            }
        } else {
            truncate_chars(&cleaned, 76)
        };
        items.push(short);
        if items.len() >= 5 {
            break;
        }
    }
    if items.is_empty() {
        for raw_line in raw.lines() {
            let cleaned = strip_markdown_inline(raw_line.trim().trim_start_matches('#').trim());
            if !cleaned.is_empty() {
                items.push(truncate_chars(&cleaned, 76));
                if items.len() >= 3 {
                    break;
                }
            }
        }
    }
    items
}

fn strip_markdown_inline(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' {
            if let Some(close_b) = chars[i + 1..].iter().position(|&c| c == ']') {
                let close_idx = i + 1 + close_b;
                if close_idx + 1 < chars.len() && chars[close_idx + 1] == '(' {
                    if let Some(close_p) = chars[close_idx + 2..].iter().position(|&c| c == ')') {
                        for &c in &chars[i + 1..close_idx] {
                            if c != '`' && c != '*' {
                                out.push(c);
                            }
                        }
                        i = close_idx + 2 + close_p + 1;
                        continue;
                    }
                }
            }
        }
        let c = chars[i];
        if c != '`' && c != '*' && c != '_' {
            out.push(c);
        }
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut it = s.chars();
    let head: String = it.by_ref().take(max_chars).collect();
    if it.next().is_some() {
        format!("{}...", head.trim_end())
    } else {
        head
    }
}

#[cfg(test)]
mod tests {
    use super::{summarize_release_notes, UserSettings};

    #[test]
    fn test_summarize_release_notes_cleans_markdown() {
        let md = "## Novedades v2.3.0\n\
                  - **Diseño moderno redondeado**: bordes suaves y paleta refinada.\n\
                  - **Video sin audio (`MUTE`)**: casilla para descargar solo pista de video.\n\
                  ### Descarga\n\
                  - `install.exe`: instalador de Windows.\n";
        let summary = summarize_release_notes(md);
        assert_eq!(
            summary,
            vec![
                "Diseño moderno redondeado".to_string(),
                "Video sin audio (MUTE)".to_string(),
            ]
        );
    }

    #[test]
    fn test_legacy_settings_deserialization_uses_defaults() {
        let legacy = r#"{"dark_mode": false, "lang": "En", "output_dir": "C:\\Videos"}"#;
        let parsed: UserSettings = serde_json::from_str(legacy).expect("valid legacy json");
        assert!(!parsed.dark_mode);
        assert_eq!(parsed.max_concurrent_downloads, 2);
        assert!(parsed.show_presets);
        assert_eq!(parsed.presets.len(), 3);
        assert!(parsed.cookies_file.is_empty());
    }
}
