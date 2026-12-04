use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Paths {
    pub destination: String,
    pub subfolder: String,
    pub video_folder: String,
    pub audio_folder: String,
    pub video_name: String,
    pub audio_name: String,
}
pub type Variables = BTreeMap<String, String>;

pub fn expand(template: &str, variables: &Variables) -> String {
    let mut result = String::new();
    let mut remaining = template;
    while let Some((prefix, after)) = remaining.split_once('$') {
        result.push_str(prefix);
        let matched = variables
            .iter()
            .filter(|(key, _)| {
                after.strip_prefix(key.as_str()).is_some_and(|rest| {
                    key.as_str() == "SOURCE_PATH"
                        || !rest.starts_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit())
                })
            })
            .max_by_key(|(key, _)| key.len());
        if let Some((key, value)) = matched {
            result.push_str(value);
            remaining = &after[key.len()..];
            if key == "SOURCE_PATH" {
                remaining =
                    remaining.trim_start_matches(|c| c == '/' || (cfg!(windows) && c == '\\'));
            }
        } else {
            result.push('$');
            remaining = after;
        }
    }
    result.push_str(remaining);
    result
}

fn valid_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." || name.contains('\0') || name.contains('/') {
        return false;
    }
    if cfg!(windows) {
        let base = name
            .split('.')
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_ascii_uppercase();
        let reserved = matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || ["COM", "LPT"].iter().any(|prefix| {
            base.strip_prefix(prefix).is_some_and(|n| {
                matches!(
                    n,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        });
        return !reserved
            && !name.ends_with([' ', '.'])
            && !name
                .chars()
                .any(|c| c.is_control() || "<>:\"\\|?*".contains(c));
    }
    !cfg!(target_os = "macos") || !name.contains(':')
}

fn subfolder(root: &mut PathBuf, value: &str, label: &str) -> Result<(), String> {
    for component in Path::new(value).components() {
        if let Component::Normal(name) = component {
            if name.to_str().is_some_and(valid_name) {
                root.push(name);
                continue;
            }
        }
        return Err(format!(
            "{label} must be a valid relative folder inside the output folder."
        ));
    }
    Ok(())
}

/// Canonicalize the existing prefix and refuse a symlink in preset-created subfolders.
pub fn checked_parent(root: &Path, parent: &Path) -> Result<(), String> {
    if !root
        .symlink_metadata()
        .is_ok_and(|info| info.file_type().is_dir())
    {
        return Err("The output folder is no longer available.".into());
    }
    let relative = parent
        .strip_prefix(root)
        .map_err(|_| "Output folder escapes the selected location.")?;
    let mut cursor = root.to_owned();
    for part in relative.components() {
        cursor.push(part.as_os_str());
        match cursor.symlink_metadata() {
            Ok(info) if info.file_type().is_dir() => {}
            Ok(_) => {
                return Err(format!(
                    "Output folder is not a regular directory: {}",
                    cursor.display()
                ))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Could not inspect output folder: {error}")),
        }
    }
    Ok(())
}

pub fn target(
    source: &Path,
    paths: &Paths,
    vars: &Variables,
    audio: bool,
    extension: &str,
    output_folder: Option<&Path>,
) -> Result<(PathBuf, PathBuf), String> {
    let configured = expand(&paths.destination, vars);
    let root = if !configured.trim().is_empty() {
        Path::new(&configured)
    } else {
        output_folder.ok_or("Choose an output folder.")?
    };
    if !root.is_absolute()
        || root.components().any(|part| match part {
            Component::Normal(name) => !name.to_str().is_some_and(valid_name),
            Component::ParentDir => true,
            _ => false,
        })
    {
        return Err("Output folder must be a valid absolute path.".into());
    }
    let mut existing = root;
    let anchor = loop {
        match existing.canonicalize() {
            Ok(directory) if directory.is_dir() => break directory,
            Ok(_) => return Err("Output folder must be a directory.".into()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                existing = existing
                    .parent()
                    .ok_or("Output folder has no accessible root.")?;
            }
            Err(err) => return Err(format!("Could not open output folder: {err}")),
        }
    };
    let mut parent = anchor.clone();
    parent.push(
        root.strip_prefix(existing)
            .map_err(|_| "Could not resolve output folder.")?,
    );
    subfolder(
        &mut parent,
        &expand(&paths.subfolder, vars),
        "Export subfolder",
    )?;
    let (folder, title, label) = if audio {
        (&paths.audio_folder, &paths.audio_name, "Audio")
    } else {
        (&paths.video_folder, &paths.video_name, "Video")
    };
    subfolder(
        &mut parent,
        &expand(folder, vars),
        &format!("{label} subfolder"),
    )?;
    checked_parent(&anchor, &parent)?;
    let stem = if title.trim().is_empty() {
        paths.video_name.trim()
    } else {
        title.trim()
    };
    let stem = expand(
        if stem.is_empty() {
            "$SOURCE_NAME"
        } else {
            stem
        },
        vars,
    );
    if !valid_name(&stem) {
        return Err(format!(
            "{label} filename must be a valid name without folders."
        ));
    }
    let mut path = parent.join(format!("{stem}.{extension}"));
    if path == source || path.canonicalize().is_ok_and(|resolved| resolved == source) {
        path = parent.join(format!("{stem}-export.{extension}"));
    }
    if path == source || path.canonicalize().is_ok_and(|resolved| resolved == source) {
        return Err("Choose an output filename other than the source file.".into());
    }
    Ok((anchor, path))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variables_preserve_final_extension_and_do_not_duplicate_separators() {
        let vars = Variables::from([
            ("SOURCE_PATH".into(), "/local/".into()),
            ("SOURCE_NAME".into(), "Recording".into()),
            ("SOURCE_FULL_NAME".into(), "Recording.mov".into()),
        ]);
        assert_eq!(
            expand("$SOURCE_PATH//Exports/$SOURCE_FULL_NAME.mp4", &vars),
            "/local/Exports/Recording.mov.mp4"
        );
        assert_eq!(expand("$SOURCE_NAME_video", &vars), "Recording_video");
    }
    #[test]
    fn requires_a_folder_and_keeps_preset_naming_with_a_selected_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let source = root.join("recording.mov");
        let selected = root.join("$SOURCE_NAME");
        let paths = Paths {
            video_folder: "Video".into(),
            video_name: "$SOURCE_NAME-final".into(),
            ..Default::default()
        };
        let vars = Variables::from([("SOURCE_NAME".into(), "recording".into())]);
        assert_eq!(
            target(&source, &paths, &vars, false, "mp4", None).unwrap_err(),
            "Choose an output folder."
        );
        assert_eq!(
            target(&source, &paths, &vars, false, "mp4", Some(&selected))
                .unwrap()
                .1,
            selected.join("Video/recording-final.mp4")
        );
    }
    #[test]
    fn rejects_traversal_and_avoids_source_path() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().canonicalize().unwrap();
        let source = dir.join("recording.mp4");
        std::fs::write(&source, b"source").unwrap();
        let vars = Variables::from([("SOURCE_NAME".into(), "recording".into())]);
        assert_eq!(
            target(&source, &Paths::default(), &vars, false, "mp4", Some(&dir))
                .unwrap()
                .1,
            dir.join("recording-export.mp4")
        );
        let paths = Paths {
            subfolder: "../elsewhere".into(),
            ..Default::default()
        };
        assert!(target(&source, &paths, &vars, false, "mp4", Some(&dir))
            .unwrap_err()
            .contains("relative"));
    }
}
