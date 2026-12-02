#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};
use tauri_plugin_dialog::DialogExt;

fn installed_tool(name: &str) -> Result<PathBuf, String> {
    let filename = format!("{name}{}", env::consts::EXE_SUFFIX);
    let path = env::var_os("PATH").unwrap_or_else(OsString::new);
    let bins = env::split_paths(&path);
    #[cfg(target_os = "macos")]
    let bins = bins.chain([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]);

    bins.filter(|bin| bin.is_absolute())
        .map(|bin| bin.join(&filename))
        .find(|path| path.is_file())
        .ok_or_else(|| format!("{name} not found. Install FFmpeg with ffprobe, add both to PATH, and restart Sermon Tools."))
}

fn tool_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command.stdin(std::process::Stdio::null());
    command
}

fn encode(source: &Path, output: &Path) -> Result<(), String> {
    if !source.is_absolute() || !source.is_file() {
        return Err("Choose an existing local video file.".into());
    }
    if !output.is_absolute()
        || !output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
    {
        return Err("Choose a destination ending in .mp4.".into());
    }
    let replace = match output.symlink_metadata() {
        Ok(metadata) if metadata.is_file() => {
            let source = source
                .canonicalize()
                .map_err(|err| format!("Could not resolve source: {err}"))?;
            let destination = output
                .canonicalize()
                .map_err(|err| format!("Could not resolve destination: {err}"))?;
            if source == destination {
                return Err("Choose a destination other than the source video.".into());
            }
            true
        }
        Ok(_) => return Err("Choose a regular file, not a folder or link.".into()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
        Err(err) => return Err(format!("Could not check destination: {err}")),
    };

    let ffmpeg = installed_tool("ffmpeg")?;
    let ffprobe = installed_tool("ffprobe")?;
    let probe = tool_command(&ffprobe)
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-select_streams",
            "V:0",
            "-show_entries",
            "stream=index",
            "-of",
            "csv=p=0",
        ])
        .arg(source)
        .output()
        .map_err(|err| format!("Could not run ffprobe: {err}"))?;
    if !probe.status.success() || String::from_utf8_lossy(&probe.stdout).trim().is_empty() {
        return Err("Could not read a video stream from the selected file.".into());
    }

    // Stage beside the destination so a failed export leaves the existing file intact.
    let staged = tempfile::Builder::new()
        .prefix(".sermon-export-")
        .suffix(".mp4")
        .tempfile_in(output.parent().ok_or("Choose a valid output folder.")?)
        .map_err(|err| format!("Could not write to output folder: {err}"))?
        .into_temp_path();
    let staged_file: &Path = staged.as_ref();
    let process = tool_command(&ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-y",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(source)
        .args([
            "-map",
            "0:V:0",
            "-map",
            "0:a:0?",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-movflags",
            "+faststart",
        ])
        .arg(staged_file)
        .output()
        .map_err(|err| format!("Could not run FFmpeg: {err}"))?;
    if !process.status.success() {
        return Err(format!(
            "FFmpeg export failed.\n{}",
            String::from_utf8_lossy(&process.stderr).trim()
        ));
    }
    let saved = if replace {
        staged.persist(output)
    } else {
        staged.persist_noclobber(output)
    };
    saved.map_err(|err| {
        if err.error.kind() == std::io::ErrorKind::AlreadyExists {
            "A file appeared at the destination during export. Choose a new filename or retry."
                .into()
        } else {
            format!("Could not save output: {}", err.error)
        }
    })
}

#[tauri::command]
async fn export_mp4(window: tauri::Window, source: PathBuf) -> Result<Option<PathBuf>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // The native save dialog owns overwrite confirmation; the webview cannot supply a destination.
        let Some(output) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Save MP4")
            .set_file_name("sermon-export.mp4")
            .add_filter("MP4 video", &["mp4"])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let output = output
            .into_path()
            .map_err(|err| format!("Invalid destination: {err}"))?;
        encode(&source, &output)?;
        Ok(Some(output))
    })
    .await
    .map_err(|err| format!("Export stopped: {err}"))?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![export_mp4])
        .run(tauri::generate_context!())
        .expect("failed to start Sermon Tools");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_replace_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.mp4");
        std::fs::write(&source, b"source").unwrap();
        assert!(encode(&source, &dir.path().join("./source.mp4"))
            .unwrap_err()
            .contains("other than the source"));
        assert_eq!(std::fs::read(source).unwrap(), b"source");
    }

    #[test]
    #[ignore = "requires installed ffmpeg and ffprobe"]
    fn exports_real_h264_mp4() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("test source.mkv");
        let output = dir.path().join("test export.mp4");
        let ffmpeg = installed_tool("ffmpeg").unwrap();
        let ffprobe = installed_tool("ffprobe").unwrap();
        let fixture = tool_command(&ffmpeg)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=blue:s=64x64:d=1",
                "-c:v",
                "ffv1",
            ])
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            fixture.status.success(),
            "{}",
            String::from_utf8_lossy(&fixture.stderr)
        );
        let before = std::fs::read(&source).unwrap();
        encode(&source, &output).unwrap();
        std::fs::write(&output, b"previous export").unwrap();
        let invalid = dir.path().join("invalid.mkv");
        std::fs::write(&invalid, b"not a video").unwrap();
        assert!(encode(&invalid, &output).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"previous export");
        encode(&source, &output).unwrap();
        let check = tool_command(&ffprobe)
            .args([
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=codec_name",
                "-of",
                "csv=p=0",
            ])
            .arg(&output)
            .output()
            .unwrap();
        assert!(check.status.success());
        assert_eq!(String::from_utf8_lossy(&check.stdout).trim(), "h264");
        assert_eq!(std::fs::read(source).unwrap(), before);
    }
}
