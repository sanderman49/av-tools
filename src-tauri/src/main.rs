#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};
mod export_settings;
mod media_probe;
mod output_paths;
mod workbench_jobs;
mod workbench_plan;
#[cfg(test)]
use export_settings::ExportSettings;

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

#[cfg(test)]
fn encode(source: &Path, output: &Path, settings: &ExportSettings) -> Result<(), String> {
    let extension = settings.format.extension();
    if !source.is_absolute() || !source.is_file() {
        return Err("Choose an existing local media file.".into());
    }
    if !output.is_absolute()
        || !output
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    {
        return Err(format!("Choose a destination ending in .{extension}."));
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

    let input_args = settings.input_args()?;
    let output_args = settings.output_args()?;
    let info = media_probe::read(source)?;
    if settings.format.is_video() && info.video.is_none() {
        return Err("This file has no video. Choose an audio format.".into());
    }
    if !settings.format.is_video() && info.audio.is_none() {
        return Err("This file has no audio. Choose a video format.".into());
    }
    let ffmpeg = installed_tool("ffmpeg")?;

    // Stage beside the destination so a failed export leaves the existing file intact.
    let staged = tempfile::Builder::new()
        .prefix(".sermon-export-")
        .suffix(&format!(".{extension}"))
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
        ])
        .args(input_args)
        .arg("-i")
        .arg(source)
        .args(output_args)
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

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(|app| {
            use tauri::menu::{Menu, MenuItem, MenuItemKind};
            let menu = Menu::default(app)?;
            if let Some(MenuItemKind::Submenu(application)) = menu.items()?.first() {
                // Route the default Quit action through the same close guard as the window button.
                if let Some(index) = application.items()?.len().checked_sub(1) {
                    application.remove_at(index)?;
                    application.append(&MenuItem::with_id(
                        app,
                        "guarded-quit",
                        format!("Quit {}", app.package_info().name),
                        true,
                        Some("Cmd+Q"),
                    )?)?;
                }
            }
            Ok(menu)
        })
        .on_menu_event(|app, event| {
            use tauri::Manager;
            if event.id() == "guarded-quit" {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.close();
                }
            }
        });
    builder
        .plugin(tauri_plugin_dialog::init())
        .manage(workbench_jobs::JobStore::default())
        .invoke_handler(tauri::generate_handler![
            media_probe::probe_media,
            export_settings::hardware_encoders,
            workbench_jobs::preview_workbench,
            workbench_jobs::queue_workbench,
            workbench_jobs::run_encode,
            workbench_jobs::cancel_encode,
            workbench_jobs::retry_encode,
            workbench_jobs::reveal_encode,
            workbench_jobs::forget_finished,
        ])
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
        assert!(encode(
            &source,
            &dir.path().join("./source.mp4"),
            &ExportSettings::default()
        )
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
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000:duration=1",
                "-c:v",
                "ffv1",
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            fixture.status.success(),
            "{}",
            String::from_utf8_lossy(&fixture.stderr)
        );
        let info = media_probe::read(&source).unwrap();
        assert!(info.video.is_some() && info.audio.is_some());
        assert_eq!(info.duration, Some(1.0));
        let before = std::fs::read(&source).unwrap();
        let defaults = ExportSettings::default();
        encode(&source, &output, &defaults).unwrap();
        std::fs::write(&output, b"previous export").unwrap();
        let invalid = dir.path().join("invalid.mkv");
        std::fs::write(&invalid, b"not a video").unwrap();
        assert!(encode(&invalid, &output, &defaults).is_err());
        assert_eq!(std::fs::read(&output).unwrap(), b"previous export");
        encode(&source, &output, &defaults).unwrap();
        for (json, name, stream, expected) in [
            (
                r#"{"format":"webm","codec":"libvp9","height":32,"framerate":"30","deinterlace":"bwdif","onlyInterlaced":true}"#,
                "test.webm",
                "v:0",
                "vp9,32,30/1",
            ),
            (
                r#"{"format":"wav","bitDepth":24,"channels":1}"#,
                "test.wav",
                "a:0",
                "pcm_s24le",
            ),
        ] {
            let settings = serde_json::from_str(json).unwrap();
            let target = dir.path().join(name);
            encode(&source, &target, &settings).unwrap();
            let entries = if stream == "v:0" {
                "stream=codec_name,height,r_frame_rate"
            } else {
                "stream=codec_name"
            };
            let probe = tool_command(&ffprobe)
                .args([
                    "-v",
                    "error",
                    "-select_streams",
                    stream,
                    "-show_entries",
                    entries,
                    "-of",
                    "csv=p=0",
                ])
                .arg(target)
                .output()
                .unwrap();
            assert!(probe.status.success());
            assert_eq!(String::from_utf8_lossy(&probe.stdout).trim(), expected);
        }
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
