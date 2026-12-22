const LINE_BREAK: &str = "\u{2028}";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IniProperty {
    pub name: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IniSection {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    properties: Vec<IniProperty>,
}

impl IniSection {
    fn new(name: String) -> Self {
        Self {
            name,
            comment: None,
            properties: Vec::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|p| p.name == key)
            .map(|p| p.value.as_str())
    }

    #[allow(dead_code)]
    pub fn get_bool(&self, key: &str) -> bool {
        self.get(key).map(|v| v == "true").unwrap_or(false)
    }

    #[allow(dead_code)]
    pub fn get_int(&self, key: &str) -> i64 {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(0)
    }

    #[allow(dead_code)]
    pub fn get_float(&self, key: &str) -> f64 {
        self.get(key).and_then(|v| v.parse().ok()).unwrap_or(0.0)
    }

    pub fn exists(&self, key: &str) -> bool {
        self.properties.iter().any(|p| p.name == key)
    }

    pub fn set(&mut self, key: &str, value: &str, comment: Option<&str>) {
        if value.trim().is_empty() {
            self.remove(key);
            return;
        }

        if let Some(prop) = self.properties.iter_mut().find(|p| p.name == key) {
            prop.value = value.to_string();
            if let Some(c) = comment {
                prop.comment = Some(c.to_string());
            }
        } else {
            self.properties.push(IniProperty {
                name: key.to_string(),
                value: value.to_string(),
                comment: comment.map(|c| c.to_string()),
            });
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.properties.retain(|p| p.name != key);
    }

    pub fn to_map(&self) -> HashMap<String, String> {
        self.properties
            .iter()
            .map(|p| (p.name.clone(), p.value.clone()))
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct IniFile {
    sections: Vec<IniSection>,
    write_spacing: bool,
    comment_char: char,
}

impl IniFile {
    pub fn new() -> Self {
        Self {
            sections: Vec::new(),
            write_spacing: false,
            comment_char: '#',
        }
    }

    pub fn load(path: &Path) -> std::io::Result<Self> {
        let mut attempts = 0;
        let data = loop {
            match atomic_file::read_or_restore(path) {
                Ok(data) => break data,
                Err(e) if attempts >= 10 => return Err(e),
                Err(_) => attempts += 1,
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        let mut ini = Self::new();
        ini.parse(&String::from_utf8_lossy(&data));
        Ok(ini)
    }

    fn parse(&mut self, content: &str) {
        let mut current_section: Option<usize> = None;

        for line in content.lines() {
            let trimmed = line.trim();

            if trimmed.is_empty() {
                continue;
            }

            if trimmed.starts_with(';') || trimmed.starts_with('#') {
                continue;
            }

            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                let mut section_name = trimmed[1..trimmed.len() - 1].to_string();
                if section_name == "RBX Alt Manager" {
                    section_name = "Roblox Account Manager".to_string();
                }
                if !self.sections.iter().any(|s| s.name == section_name) {
                    self.sections.push(IniSection::new(section_name.clone()));
                }
                current_section = self.sections.iter().position(|s| s.name == section_name);
                continue;
            }

            if let Some(idx) = current_section {
                if let Some(eq_pos) = trimmed.find('=') {
                    let key = trimmed[..eq_pos].trim();
                    let value = trimmed[eq_pos + 1..].trim();
                    if !key.is_empty() && !value.is_empty() {
                        self.sections[idx].set(key, &value.replace(LINE_BREAK, "\n"), None);
                    }
                }
            }
        }
    }

    pub fn section(&mut self, name: &str) -> &mut IniSection {
        if !self.sections.iter().any(|s| s.name == name) {
            self.sections.push(IniSection::new(name.to_string()));
        }
        self.sections.iter_mut().find(|s| s.name == name).unwrap()
    }

    pub fn get_section(&self, name: &str) -> Option<&IniSection> {
        self.sections.iter().find(|s| s.name == name)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut output = String::new();

        for section in &self.sections {
            if section.properties.is_empty() {
                continue;
            }

            if let Some(ref comment) = section.comment {
                output.push_str(&format!("{} {}\n", self.comment_char, comment));
            }

            output.push_str(&format!("[{}]\n", section.name));

            for prop in &section.properties {
                if let Some(ref comment) = prop.comment {
                    output.push_str(&format!("{} {}\n", self.comment_char, comment));
                }

                let value = prop.value.replace("\r\n", "\n").replace('\n', LINE_BREAK);
                if self.write_spacing {
                    output.push_str(&format!("{} = {}\n", prop.name, value));
                } else {
                    output.push_str(&format!("{}={}\n", prop.name, value));
                }
            }

            output.push('\n');
        }

        atomic_file::write(path, output.as_bytes()).map_err(|e| format!("Failed to save INI file: {}", e))
    }

    pub fn to_map(&self) -> HashMap<String, HashMap<String, String>> {
        self.sections
            .iter()
            .map(|s| (s.name.clone(), s.to_map()))
            .collect()
    }
}

#[cfg(test)]
mod ini_tests {
    use super::*;

    #[test]
    fn multi_line_values_survive_and_cannot_add_settings() {
        let path = std::env::temp_dir().join(format!("ram-ini-{}.ini", std::process::id()));
        let value = "{\n  \"flag\": 1\n}\n[WebServer]\nAllowGetCookie=true";
        let mut ini = IniFile::new();
        ini.section("Flags").set("Json", value, None);
        ini.save(&path).unwrap();
        let loaded = IniFile::load(&path).unwrap();
        assert_eq!(loaded.get_section("Flags").unwrap().get("Json"), Some(value));
        assert!(loaded.get_section("WebServer").is_none());
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn one_broken_character_does_not_drop_the_file() {
        let path = std::env::temp_dir().join(format!("ram-ini-bad-{}.ini", std::process::id()));
        fs::write(&path, b"[General]\nA=1\nB=x\xff\nC=3\n").unwrap();
        let loaded = IniFile::load(&path).unwrap();
        let general = loaded.get_section("General").unwrap();
        assert_eq!((general.get("A"), general.get("C")), (Some("1"), Some("3")));
        let _ = fs::remove_file(&path);
    }
}
