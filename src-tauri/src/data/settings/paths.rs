pub fn get_account_data_path() -> PathBuf {
    data_dir().join("AccountData.json")
}

pub fn get_scripts_path() -> PathBuf {
    data_dir().join("RAMScripts.json")
}

pub fn get_settings_path() -> PathBuf {
    data_dir().join("RAMSettings.ini")
}

#[cfg(feature = "webserver")]
pub fn get_webserver_port_path() -> PathBuf {
    data_dir().join("webserver_port.txt")
}

pub fn get_theme_path() -> PathBuf {
    data_dir().join("RAMTheme.ini")
}

pub fn get_theme_presets_path() -> PathBuf {
    data_dir().join("RAMThemePresets.json")
}

pub fn get_theme_fonts_dir() -> PathBuf {
    data_dir().join("RAMThemeFonts")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeFontAssetImportResult {
    pub file: String,
    pub suggested_family: String,
}

fn sanitize_font_family_from_path(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Custom Font")
        .trim();
    if stem.is_empty() {
        return "Custom Font".to_string();
    }
    stem.to_string()
}

fn is_allowed_font_ext(ext: &str) -> bool {
    matches!(ext, "ttf" | "otf" | "woff" | "woff2")
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

