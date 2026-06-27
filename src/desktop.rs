use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub mime_types: Vec<String>,
    pub no_display: bool,
    pub hidden: bool,
}

impl DesktopEntry {
    pub fn supports(&self, mime_type: &str) -> bool {
        self.mime_types.iter().any(|mime| mime == mime_type)
    }
}

pub fn load_desktop_entries() -> Vec<DesktopEntry> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();

    for dir in application_dirs() {
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };

        for item in read_dir.flatten() {
            let path = item.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let id = file_name.to_string();
            if seen.contains(&id) {
                continue;
            }
            if let Ok(entry) = parse_desktop_file(&path, id.clone()) {
                seen.insert(id);
                if !entry.hidden {
                    entries.push(entry);
                }
            }
        }
    }

    entries.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(a.id.cmp(&b.id))
    });
    entries
}

pub fn application_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let data_home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".local/share")));

    if let Some(data_home) = data_home {
        dirs.push(data_home.join("applications"));
    }

    let data_dirs = env::var_os("XDG_DATA_DIRS")
        .map(|value| env::split_paths(&value).collect::<Vec<_>>())
        .unwrap_or_else(|| {
            vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ]
        });

    dirs.extend(data_dirs.into_iter().map(|dir| dir.join("applications")));
    dirs
}

pub fn parse_desktop_file(path: &Path, id: String) -> Result<DesktopEntry> {
    let contents =
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))?;
    parse_desktop_contents(&contents, id, path.to_path_buf())
}

pub fn parse_desktop_contents(contents: &str, id: String, path: PathBuf) -> Result<DesktopEntry> {
    let mut values = HashMap::new();
    let mut in_desktop_entry = false;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        values.entry(key.to_string()).or_insert(value.to_string());
    }

    let name = values
        .get("Name")
        .cloned()
        .unwrap_or_else(|| id.trim_end_matches(".desktop").to_string());
    let mime_types = values
        .get("MimeType")
        .map(|value| {
            value
                .split(';')
                .filter(|mime| !mime.trim().is_empty())
                .map(|mime| mime.trim().to_string())
                .collect()
        })
        .unwrap_or_else(Vec::new);

    Ok(DesktopEntry {
        id,
        name,
        path,
        mime_types,
        no_display: values
            .get("NoDisplay")
            .is_some_and(|value| value.eq_ignore_ascii_case("true")),
        hidden: values
            .get("Hidden")
            .is_some_and(|value| value.eq_ignore_ascii_case("true")),
    })
}

pub fn filter_entries_with_extra_ids(
    entries: &[DesktopEntry],
    query: &str,
    mime_type: &str,
    extra_desktop_ids: &[String],
) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mime_type = mime_type.trim();
    let has_query = !query.is_empty();

    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            let matches_query = query.is_empty()
                || entry.id.to_lowercase().contains(&query)
                || entry.name.to_lowercase().contains(&query);
            let matches_mime = mime_type.is_empty()
                || has_query
                || entry.supports(mime_type)
                || extra_desktop_ids
                    .iter()
                    .any(|desktop_id| desktop_id == &entry.id);
            matches_query && matches_mime
        })
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_desktop_entry_fields() {
        let entry = parse_desktop_contents(
            r#"
[Desktop Entry]
Name=Neovim
MimeType=text/plain;text/markdown;
NoDisplay=true
"#,
            "nvim.desktop".to_string(),
            PathBuf::from("/tmp/nvim.desktop"),
        )
        .unwrap();

        assert_eq!(entry.name, "Neovim");
        assert_eq!(entry.mime_types, vec!["text/plain", "text/markdown"]);
        assert!(entry.no_display);
        assert!(!entry.hidden);
    }

    #[test]
    fn ignores_non_desktop_entry_sections() {
        let entry = parse_desktop_contents(
            r#"
[Other]
Name=Wrong
[Desktop Entry]
Name=Right
Hidden=true
"#,
            "right.desktop".to_string(),
            PathBuf::from("/tmp/right.desktop"),
        )
        .unwrap();

        assert_eq!(entry.name, "Right");
        assert!(entry.hidden);
    }

    #[test]
    fn filters_by_query_and_mime() {
        let entries = vec![
            DesktopEntry {
                id: "nvim.desktop".to_string(),
                name: "Neovim".to_string(),
                path: PathBuf::new(),
                mime_types: vec!["text/plain".to_string()],
                no_display: false,
                hidden: false,
            },
            DesktopEntry {
                id: "mpv.desktop".to_string(),
                name: "mpv".to_string(),
                path: PathBuf::new(),
                mime_types: vec!["video/mp4".to_string()],
                no_display: false,
                hidden: false,
            },
        ];

        let matches = filter_entries_with_extra_ids(&entries, "neo", "text/plain", &[]);

        assert_eq!(matches, vec![0]);
    }

    #[test]
    fn includes_extra_desktop_ids_for_mime_filter() {
        let entries = vec![DesktopEntry {
            id: "viewer.desktop".to_string(),
            name: "Viewer".to_string(),
            path: PathBuf::new(),
            mime_types: Vec::new(),
            no_display: false,
            hidden: false,
        }];

        let matches = filter_entries_with_extra_ids(
            &entries,
            "",
            "image/png",
            &["viewer.desktop".to_string()],
        );

        assert_eq!(matches, vec![0]);
    }

    #[test]
    fn query_can_find_entries_outside_mime_filter() {
        let entries = vec![DesktopEntry {
            id: "viewer.desktop".to_string(),
            name: "Viewer".to_string(),
            path: PathBuf::new(),
            mime_types: Vec::new(),
            no_display: false,
            hidden: false,
        }];

        let matches = filter_entries_with_extra_ids(&entries, "viewer", "image/png", &[]);

        assert_eq!(matches, vec![0]);
    }
}
