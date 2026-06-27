use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MimeAssociation {
    pub mime_type: String,
    pub default_apps: Vec<String>,
    pub added_apps: Vec<String>,
}

pub fn load_mime_associations() -> Vec<MimeAssociation> {
    let mut merged = Vec::<MimeAssociation>::new();

    for path in mimeapps_paths() {
        let Ok(contents) = fs::read_to_string(path) else {
            continue;
        };
        for association in parse_mimeapps_contents(&contents) {
            merge_association(&mut merged, association);
        }
    }

    merged.sort_by(|a, b| a.mime_type.cmp(&b.mime_type));
    merged
}

pub fn add_user_added_association(mime_type: &str, desktop_id: &str) -> Result<PathBuf> {
    let path = user_mimeapps_path()?;
    add_added_association_to_file(&path, mime_type, desktop_id)?;
    Ok(path)
}

pub fn add_added_association_to_file(
    path: &PathBuf,
    mime_type: &str,
    desktop_id: &str,
) -> Result<()> {
    ensure_mime_type(mime_type)?;
    ensure_desktop_id(desktop_id)?;

    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(error).with_context(|| format!("failed to read {}", path.display()));
        }
    };
    let updated = add_added_association_to_contents(&contents, mime_type, desktop_id);

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(path, updated).with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

pub fn add_added_association_to_contents(
    contents: &str,
    mime_type: &str,
    desktop_id: &str,
) -> String {
    let mut lines = contents.lines().map(str::to_string).collect::<Vec<_>>();
    let mut section_start = None;
    let mut section_end = lines.len();

    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed == "[Added Associations]" {
            section_start = Some(index);
            continue;
        }
        if section_start.is_some()
            && index > section_start.unwrap_or(0)
            && trimmed.starts_with('[')
            && trimmed.ends_with(']')
        {
            section_end = index;
            break;
        }
    }

    let Some(section_start) = section_start else {
        if !lines.is_empty() && lines.last().is_some_and(|line| !line.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push("[Added Associations]".to_string());
        lines.push(format!("{mime_type}={desktop_id};"));
        return finish_lines(lines);
    };

    for line in lines.iter_mut().take(section_end).skip(section_start + 1) {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != mime_type {
            continue;
        }
        let mut desktop_ids = parse_desktop_ids(value);
        if !desktop_ids.iter().any(|existing| existing == desktop_id) {
            desktop_ids.push(desktop_id.to_string());
        }
        *line = format!("{mime_type}={};", desktop_ids.join(";"));
        return finish_lines(lines);
    }

    lines.insert(section_end, format!("{mime_type}={desktop_id};"));
    finish_lines(lines)
}

pub fn mimeapps_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    if let Some(config_home) = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".config")))
    {
        paths.push(config_home.join("mimeapps.list"));
    }

    if let Some(data_home) = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".local/share")))
    {
        paths.push(data_home.join("applications/mimeapps.list"));
    }

    let config_dirs = env::var_os("XDG_CONFIG_DIRS")
        .map(|value| env::split_paths(&value).collect::<Vec<_>>())
        .unwrap_or_else(|| vec![PathBuf::from("/etc/xdg")]);
    paths.extend(config_dirs.into_iter().map(|dir| dir.join("mimeapps.list")));

    let data_dirs = env::var_os("XDG_DATA_DIRS")
        .map(|value| env::split_paths(&value).collect::<Vec<_>>())
        .unwrap_or_else(|| {
            vec![
                PathBuf::from("/usr/local/share"),
                PathBuf::from("/usr/share"),
            ]
        });
    paths.extend(
        data_dirs
            .into_iter()
            .map(|dir| dir.join("applications/mimeapps.list")),
    );

    dedupe_paths(paths)
}

fn user_mimeapps_path() -> Result<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".config")))
        .map(|path| path.join("mimeapps.list"))
        .ok_or_else(|| anyhow::anyhow!("could not determine user mimeapps.list path"))
}

pub fn parse_mimeapps_contents(contents: &str) -> Vec<MimeAssociation> {
    let mut associations = Vec::new();
    let mut section = Section::Other;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = match line {
                "[Default Applications]" => Section::DefaultApplications,
                "[Added Associations]" => Section::AddedAssociations,
                _ => Section::Other,
            };
            continue;
        }
        if section == Section::Other {
            continue;
        }
        let Some((mime_type, desktop_ids)) = line.split_once('=') else {
            continue;
        };
        if !looks_like_mime_type(mime_type) {
            continue;
        }

        let desktop_ids = parse_desktop_ids(desktop_ids);

        let association = match section {
            Section::DefaultApplications => MimeAssociation {
                mime_type: mime_type.trim().to_string(),
                default_apps: desktop_ids,
                added_apps: Vec::new(),
            },
            Section::AddedAssociations => MimeAssociation {
                mime_type: mime_type.trim().to_string(),
                default_apps: Vec::new(),
                added_apps: desktop_ids,
            },
            Section::Other => continue,
        };
        merge_association(&mut associations, association);
    }

    associations.sort_by(|a, b| a.mime_type.cmp(&b.mime_type));
    associations
}

pub fn filter_mime_associations(associations: &[MimeAssociation], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    associations
        .iter()
        .enumerate()
        .filter(|(_, association)| {
            query.is_empty()
                || association.mime_type.to_lowercase().contains(&query)
                || association
                    .default_apps
                    .iter()
                    .chain(association.added_apps.iter())
                    .any(|desktop_id| desktop_id.to_lowercase().contains(&query))
        })
        .map(|(index, _)| index)
        .collect()
}

fn merge_association(associations: &mut Vec<MimeAssociation>, incoming: MimeAssociation) {
    if let Some(existing) = associations
        .iter_mut()
        .find(|association| association.mime_type == incoming.mime_type)
    {
        extend_unique(&mut existing.default_apps, incoming.default_apps);
        extend_unique(&mut existing.added_apps, incoming.added_apps);
    } else {
        associations.push(incoming);
    }
}

fn extend_unique(target: &mut Vec<String>, values: Vec<String>) {
    for value in values {
        if !target.contains(&value) {
            target.push(value);
        }
    }
}

fn dedupe_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    paths
        .into_iter()
        .filter(|path| seen.insert(path.clone()))
        .collect()
}

fn looks_like_mime_type(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value.contains('/') && !value.contains(char::is_whitespace)
}

fn parse_desktop_ids(value: &str) -> Vec<String> {
    value
        .split(';')
        .filter(|desktop_id| !desktop_id.trim().is_empty())
        .map(|desktop_id| desktop_id.trim().to_string())
        .collect()
}

fn ensure_mime_type(value: &str) -> Result<()> {
    if !looks_like_mime_type(value) {
        bail!("invalid MIME type: {value}");
    }
    Ok(())
}

fn ensure_desktop_id(value: &str) -> Result<()> {
    let value = value.trim();
    if value.is_empty() || !value.ends_with(".desktop") || value.contains('/') {
        bail!("invalid desktop id: {value}");
    }
    Ok(())
}

fn finish_lines(lines: Vec<String>) -> String {
    let mut contents = lines.join("\n");
    contents.push('\n');
    contents
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    DefaultApplications,
    AddedAssociations,
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_defaults_and_added_associations() {
        let associations = parse_mimeapps_contents(
            r#"
[Default Applications]
text/plain=nvim.desktop;vim.desktop;
image/png=org.kde.okular.desktop;

[Added Associations]
text/plain=code.desktop;nvim.desktop;

[Removed Associations]
text/plain=ignored.desktop;
"#,
        );

        let text = associations
            .iter()
            .find(|association| association.mime_type == "text/plain")
            .unwrap();
        assert_eq!(text.default_apps, vec!["nvim.desktop", "vim.desktop"]);
        assert_eq!(text.added_apps, vec!["code.desktop", "nvim.desktop"]);
        assert_eq!(associations.len(), 2);
    }

    #[test]
    fn merges_duplicate_mime_keys() {
        let associations = parse_mimeapps_contents(
            r#"
[Default Applications]
text/plain=nvim.desktop;
text/plain=vim.desktop;nvim.desktop;
"#,
        );

        assert_eq!(associations.len(), 1);
        assert_eq!(
            associations[0].default_apps,
            vec!["nvim.desktop", "vim.desktop"]
        );
    }

    #[test]
    fn filters_by_mime_or_desktop_id() {
        let associations = parse_mimeapps_contents(
            r#"
[Default Applications]
text/plain=nvim.desktop;
image/png=viewer.desktop;
"#,
        );

        assert_eq!(filter_mime_associations(&associations, "plain"), vec![1]);
        assert_eq!(filter_mime_associations(&associations, "viewer"), vec![0]);
    }

    #[test]
    fn adds_new_added_associations_section() {
        let updated = add_added_association_to_contents(
            "[Default Applications]\ntext/plain=nvim.desktop;\n",
            "image/png",
            "viewer.desktop",
        );

        assert!(updated.contains("[Added Associations]\nimage/png=viewer.desktop;"));
    }

    #[test]
    fn appends_to_existing_added_association() {
        let updated = add_added_association_to_contents(
            "[Added Associations]\ntext/plain=nvim.desktop;\n",
            "text/plain",
            "vim.desktop",
        );

        assert_eq!(
            updated,
            "[Added Associations]\ntext/plain=nvim.desktop;vim.desktop;\n"
        );
    }

    #[test]
    fn does_not_duplicate_existing_added_association() {
        let updated = add_added_association_to_contents(
            "[Added Associations]\ntext/plain=nvim.desktop;\n",
            "text/plain",
            "nvim.desktop",
        );

        assert_eq!(updated, "[Added Associations]\ntext/plain=nvim.desktop;\n");
    }
}
