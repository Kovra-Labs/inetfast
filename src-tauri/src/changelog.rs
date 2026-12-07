//! Changelog bundled into the app ("What's new" after an update, About tab).

const EN: &str = include_str!("../../CHANGELOG.md");
const ID: &str = include_str!("../../CHANGELOG.id.md");

fn source(lang: &str) -> &'static str {
    if lang == "id" {
        ID
    } else {
        EN
    }
}

/// The body of the `## [version]` section, without its heading.
pub fn section(text: &str, version: &str) -> Option<String> {
    let head = format!("## [{version}]");
    let start = text.lines().position(|l| l.starts_with(&head))?;
    let body: Vec<&str> = text.lines().skip(start + 1).take_while(|l| !l.starts_with("## [")).collect();
    let body = body.join("\n").trim().to_string();
    (!body.is_empty()).then_some(body)
}

pub fn for_version(lang: &str, version: &str) -> Option<String> {
    section(source(lang), version).or_else(|| section(EN, version))
}

/// Everything from the first version section on (skips the file's intro).
pub fn full(lang: &str) -> String {
    let text = source(lang);
    text.find("\n## [").map_or(text, |i| &text[i + 1..]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_sections() {
        let text = "# Changelog\n\n## [1.1.0] - 2026-01-02\n### Added\n- B\n\n## [1.0.0] - 2026-01-01\n- A\n";
        assert_eq!(section(text, "1.1.0").unwrap(), "### Added\n- B");
        assert_eq!(section(text, "1.0.0").unwrap(), "- A");
        assert!(section(text, "2.0.0").is_none());
    }

    #[test]
    fn current_version_is_documented() {
        let v = env!("CARGO_PKG_VERSION");
        assert!(section(EN, v).is_some(), "CHANGELOG.md has no section for {v}");
        assert!(section(ID, v).is_some(), "CHANGELOG.id.md has no section for {v}");
    }
}
