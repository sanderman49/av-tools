use crate::{
    output_paths::{checked_parent, OutputOverride},
    workbench_plan::{self, Output, PlannedJob, Preview, Request},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime},
};
use tauri::{ipc::Channel, State, Window};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

const MAX_RUNNING: usize = 2;
#[derive(Default)]
pub struct JobStore(Arc<Store>);
#[derive(Default)]
struct Store {
    next: AtomicU64,
    queue_approval: Mutex<()>,
    override_approval: Mutex<Option<OverrideApproval>>,
    jobs: Mutex<HashMap<String, Entry>>,
}
struct Entry {
    destination: PathBuf,
    prepared: Option<(PlannedJob, Option<FileStamp>)>,
    flag: Arc<AtomicBool>,
    running: bool,
    finished: bool,
}
#[derive(Serialize)]
pub struct Queued {
    id: String,
    #[serde(flatten)]
    output: Output,
}
#[derive(Clone)]
struct OverrideApproval {
    id: String,
    path: PathBuf,
    stamp: FileStamp,
}
#[derive(Clone, Debug, PartialEq)]
struct FileStamp {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64),
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    percent: Option<f64>,
    speed: Option<f64>,
    eta_seconds: Option<f64>,
}

fn file_stamp(path: &Path, source: &Path) -> Result<Option<FileStamp>, String> {
    match path.symlink_metadata() {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!("Could not check destination: {err}")),
        Ok(info) if info.file_type().is_file() => {
            if path.canonicalize().map_err(|err| err.to_string())? == source {
                return Err("The source file cannot be overwritten.".into());
            }
            #[cfg(unix)]
            use std::os::unix::fs::MetadataExt;
            Ok(Some(FileStamp {
                len: info.len(),
                modified: info.modified().ok(),
                #[cfg(unix)]
                identity: (info.dev(), info.ino()),
            }))
        }
        Ok(_) => Err(format!(
            "Choose a regular file, not a directory or link: {}",
            path.display()
        )),
    }
}

#[tauri::command]
pub async fn preview_workbench(request: Request) -> Result<Preview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        workbench_plan::plan(&request).map(|(preview, _)| preview)
    })
    .await
    .map_err(|err| err.to_string())?
}

fn picker_stem(path: &Path, extension: Option<&str>) -> Result<String, String> {
    let has_extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .zip(extension)
        .is_some_and(|(actual, expected)| actual.eq_ignore_ascii_case(expected));
    let name = if has_extension {
        path.file_stem()
    } else {
        path.file_name()
    };
    name.and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| "Choose a supported filename.".into())
}

#[tauri::command]
pub async fn pick_output_override(
    window: Window,
    state: State<'_, JobStore>,
    directory: Option<PathBuf>,
    stem: String,
    extension: Option<String>,
) -> Result<Option<OutputOverride>, String> {
    let store = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = store
            .queue_approval
            .lock()
            .map_err(|_| "Export approval is unavailable.")?;
        let extension = extension.as_deref().filter(|ext| {
            !ext.is_empty()
                && ext.len() <= 8
                && ext.bytes().all(|byte| byte.is_ascii_alphanumeric())
        });
        let filename = extension.map_or_else(|| stem.clone(), |ext| format!("{stem}.{ext}"));
        let mut dialog = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Override export destination")
            .set_file_name(filename);
        if let Some(directory) = directory.filter(|dir| dir.is_dir()) {
            dialog = dialog.set_directory(directory);
        }
        if let Some(ext) = extension {
            dialog = dialog.add_filter(ext.to_ascii_uppercase(), &[ext]);
        }
        let Some(path) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let path = path
            .into_path()
            .map_err(|err| format!("Invalid destination: {err}"))?;
        let folder = path
            .parent()
            .ok_or("Choose a destination folder.")?
            .canonicalize()
            .map_err(|err| format!("Could not open destination folder: {err}"))?;
        let stem = picker_stem(&path, extension)?;
        let id = store.next.fetch_add(1, Ordering::Relaxed).to_string();
        let confirmed = if extension.is_some() {
            file_stamp(&path, Path::new(""))?.map(|stamp| OverrideApproval {
                id: id.clone(),
                path: folder.join(path.file_name().expect("picker_stem validated the name")),
                stamp,
            })
        } else {
            None
        };
        *store
            .override_approval
            .lock()
            .map_err(|_| "Export approval is unavailable.")? = confirmed;
        Ok(Some(OutputOverride { id, folder, stem }))
    })
    .await
    .map_err(|err| err.to_string())?
}

fn check_encoders(jobs: &[PlannedJob]) -> Result<(), String> {
    let ffmpeg = super::installed_tool("ffmpeg")?;
    let info = super::tool_command(&ffmpeg)
        .args(["-hide_banner", "-encoders"])
        .output()
        .map_err(|err| err.to_string())?;
    if !info.status.success() {
        return Err("Could not list the installed FFmpeg encoders.".into());
    }
    let stdout = String::from_utf8_lossy(&info.stdout);
    let names = stdout
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect::<std::collections::HashSet<_>>();
    for required in jobs
        .iter()
        .flat_map(|job| job.output_args.windows(2))
        .filter(|pair| ["-c:a", "-c:v"].contains(&pair[0].as_str()))
        .map(|pair| pair[1].as_str())
    {
        if required != "copy" && !names.contains(required) {
            return Err(format!("Your installed FFmpeg does not provide {required}. Change the preset or install a compatible FFmpeg build."));
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn queue_workbench(
    window: Window,
    state: State<'_, JobStore>,
    request: Request,
    expected_paths: Vec<PathBuf>,
) -> Result<Vec<Queued>, String> {
    let store = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (_, planned) = workbench_plan::plan(&request)?;
        if !planned.iter().map(|job| &job.output.path).eq(expected_paths.iter()) {
            return Err("The output paths changed after preview. Reload the recording and review them again.".into());
        }
        check_encoders(&planned)?;
        // Serialize approval and enqueue across requests without blocking running jobs.
        let _approval = store.queue_approval.lock().map_err(|_| "Export approval is unavailable.")?;
        {
            let jobs = store.jobs.lock().map_err(|_| "The job list is unavailable.")?;
            if planned.iter().any(|job| jobs.values().any(|entry| {
                (entry.running || entry.prepared.is_some()) && entry.destination == job.output.path
            })) {
                return Err("This destination already belongs to a queued or running export.".into());
            }
        }
        let override_id = request.output_override.as_ref().map(|value| value.id.as_str());
        let approval = store.override_approval.lock().map_err(|_| "Export approval is unavailable.")?.clone();
        let mut confirmed = Vec::new();
        for job in planned {
            let stamp = file_stamp(&job.output.path, &job.source)?;
            let picked = approval.as_ref().is_some_and(|approval| Some(approval.id.as_str()) == override_id && job.output.path == approval.path && stamp.as_ref() == Some(&approval.stamp));
            if stamp.is_some()
                && !picked
                && !window
                    .dialog()
                    .message(format!(
                        "Replace the existing file?\n\n{}",
                        job.output.path.display()
                    ))
                    .title("Replace export")
                    .kind(MessageDialogKind::Warning)
                    .buttons(MessageDialogButtons::OkCancelCustom(
                        "Replace".into(),
                        "Cancel".into(),
                    ))
                    .blocking_show()
            {
                return Ok(Vec::new());
            }
            confirmed.push((job, stamp));
        }
        if approval.as_ref().is_some_and(|value| Some(value.id.as_str()) == override_id) {
            *store.override_approval.lock().map_err(|_| "Export approval is unavailable.")? = None;
        }
        let mut jobs = store
            .jobs
            .lock()
            .map_err(|_| "The job list is unavailable.")?;
        Ok(confirmed
            .into_iter()
            .map(|(job, stamp)| {
                let id = store.next.fetch_add(1, Ordering::Relaxed).to_string();
                let queued = Queued {
                    id: id.clone(),
                    output: job.output.clone(),
                };
                jobs.insert(
                    id,
                    Entry {
                        destination: job.output.path.clone(),
                        prepared: Some((job, stamp)),
                        flag: Arc::new(AtomicBool::new(false)),
                        running: false,
                        finished: false,
                    },
                );
                queued
            })
            .collect())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
pub async fn run_encode(
    state: State<'_, JobStore>,
    id: String,
    progress: Channel<Progress>,
) -> Result<bool, String> {
    let store = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let ((job, stamp), flag) = {
            let mut jobs = store
                .jobs
                .lock()
                .map_err(|_| "The job list is unavailable.")?;
            if jobs.values().filter(|job| job.running).count() >= MAX_RUNNING {
                return Err("Both export slots are in use.".into());
            }
            let Some(entry) = jobs.get_mut(&id) else {
                return Ok(false);
            };
            let Some(prepared) = entry.prepared.take() else {
                return Ok(false);
            };
            entry.running = true;
            (prepared, entry.flag.clone())
        };
        let result = execute(&job, stamp.as_ref(), &flag, |update| {
            let _ = progress.send(update);
        });
        let mut jobs = store
            .jobs
            .lock()
            .map_err(|_| "The job list is unavailable.")?;
        if result == Ok(true) {
            if let Some(entry) = jobs.get_mut(&id) {
                entry.running = false;
                entry.finished = true;
            }
        } else {
            jobs.remove(&id);
        }
        result
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
pub fn cancel_encode(state: State<'_, JobStore>, id: String) -> Result<(), String> {
    let mut jobs = state
        .0
        .jobs
        .lock()
        .map_err(|_| "The job list is unavailable.")?;
    if let Some(entry) = jobs.get(&id) {
        if entry.running {
            entry.flag.store(true, Ordering::Release);
        } else if !entry.finished {
            jobs.remove(&id);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn forget_finished(state: State<'_, JobStore>) -> Result<(), String> {
    state
        .0
        .jobs
        .lock()
        .map_err(|_| "The job list is unavailable.")?
        .retain(|_, entry| !entry.finished);
    Ok(())
}

#[tauri::command]
pub fn reveal_encode(state: State<'_, JobStore>, id: String) -> Result<(), String> {
    let path = state
        .0
        .jobs
        .lock()
        .map_err(|_| "The job list is unavailable.")?
        .get(&id)
        .filter(|entry| entry.finished)
        .map(|entry| entry.destination.clone())
        .ok_or("This output did not finish in this session.")?;
    if !path.is_file() {
        return Err("This output was moved or deleted.".into());
    }
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .spawn();
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", path.display()))
        .spawn();
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let result = std::process::Command::new("xdg-open")
        .arg(path.parent().ok_or("Output folder not found.")?)
        .spawn();
    result
        .map(|mut child| {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        })
        .map_err(|err| format!("Could not open file browser: {err}"))
}

fn execute(
    job: &PlannedJob,
    approved: Option<&FileStamp>,
    cancelled: &AtomicBool,
    report: impl FnMut(Progress) + Send,
) -> Result<bool, String> {
    let destination = &job.output.path;
    let parent = destination
        .parent()
        .ok_or("Choose a valid output folder.")?;
    if cancelled.load(Ordering::Acquire) {
        return Ok(false);
    }
    checked_parent(&job.root, parent)?;
    if file_stamp(destination, &job.source)?.as_ref() != approved {
        return Err("The destination changed. Review and queue the export again.".into());
    }
    fs::create_dir_all(parent).map_err(|err| format!("Could not create output folder: {err}"))?;
    checked_parent(&job.root, parent)?;
    let tmp = tempfile::Builder::new()
        .prefix(".sermon-export-")
        .tempdir_in(parent)
        .map_err(|err| format!("Could not stage export: {err}"))?;
    let stage = tmp.path().join(format!("output.{}", job.extension));
    let log_path = tmp.path().join("ffmpeg.log");
    let log = fs::File::create(&log_path).map_err(|err| err.to_string())?;
    let ffmpeg = super::installed_tool("ffmpeg")?;
    let mut child = super::tool_command(&ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-n",
            "-progress",
            "pipe:1",
            "-nostats",
            "-protocol_whitelist",
            "file",
        ])
        .args(&job.input_args)
        .arg("-i")
        .arg(&job.source)
        .args(&job.output_args)
        .arg(&stage)
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|err| format!("Could not start FFmpeg: {err}"))?;
    let stdout = child.stdout.take().expect("FFmpeg progress is piped");
    let success = std::thread::scope(|scope| {
        let duration = job.duration;
        scope.spawn(move || read_progress(stdout, duration, report));
        loop {
            if cancelled.load(Ordering::Acquire) {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(false);
            }
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(true),
                Ok(Some(_)) => return Err(ffmpeg_error(&log_path)),
                Ok(None) => std::thread::sleep(Duration::from_millis(75)),
                Err(err) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("Could not wait for FFmpeg: {err}"));
                }
            }
        }
    })?;
    if !success || cancelled.load(Ordering::Acquire) {
        return Ok(false);
    }
    checked_parent(&job.root, parent)?;
    if file_stamp(destination, &job.source)?.as_ref() != approved {
        return Err("The destination changed during export. Existing files were kept.".into());
    }
    let staged = tempfile::TempPath::try_from_path(stage).map_err(|err| err.to_string())?;
    let saved = if approved.is_some() {
        staged.persist(destination)
    } else {
        staged.persist_noclobber(destination)
    };
    saved.map_err(|err| format!("Could not save output: {}", err.error))?;
    Ok(true)
}

fn read_progress(stdout: impl Read, duration: Option<f64>, mut report: impl FnMut(Progress)) {
    let duration = duration.filter(|seconds| *seconds > 0.0);
    let (mut elapsed, mut speed) = (None, None);
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        if let Some(value) = line.strip_prefix("out_time_us=") {
            elapsed = value
                .parse::<i64>()
                .ok()
                .map(|time| (time as f64 / 1_000_000.0).max(0.0));
        } else if let Some(value) = line.strip_prefix("speed=") {
            speed = value
                .trim()
                .trim_end_matches('x')
                .parse::<f64>()
                .ok()
                .filter(|rate| rate.is_finite() && *rate > 0.0);
        } else if line.starts_with("progress=") {
            let timing = duration.zip(elapsed);
            let percent = timing.map(|(total, done)| (done / total * 100.0).clamp(0.0, 99.0));
            let eta_seconds = timing
                .zip(speed)
                .map(|((total, done), rate)| (total - done).max(0.0) / rate)
                .filter(|eta| eta.is_finite());
            report(Progress {
                percent,
                speed,
                eta_seconds,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_removes_only_the_apps_extension_when_it_is_known() {
        assert_eq!(
            picker_stem(Path::new("Recording.mov.MP4"), Some("mp4")).unwrap(),
            "Recording.mov"
        );
        assert_eq!(
            picker_stem(Path::new("Recording.mov"), None).unwrap(),
            "Recording.mov"
        );
        assert_eq!(
            picker_stem(Path::new("Recording.mov"), Some("mp4")).unwrap(),
            "Recording.mov"
        );
    }

    #[test]
    fn progress_reports_elapsed_percent_speed_and_eta() {
        let mut updates = Vec::new();
        read_progress(
            &b"out_time_us=2500000\nspeed=2x\nprogress=continue\n"[..],
            Some(10.0),
            |update| updates.push(update),
        );
        assert_eq!(updates[0].percent, Some(25.0));
        assert_eq!(updates[0].speed, Some(2.0));
        assert_eq!(updates[0].eta_seconds, Some(3.75));
    }

    #[test]
    #[ignore = "requires installed ffmpeg and ffprobe"]
    fn dual_output_uses_preview_paths_and_preserves_files_on_failure() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let source = root.join("Sunday recording.mkv");
        let ffmpeg = crate::installed_tool("ffmpeg").unwrap();
        let fixture = crate::tool_command(&ffmpeg)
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
                "sine=frequency=440:duration=1",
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
        let before = fs::read(&source).unwrap();
        let request: Request = serde_json::from_value(serde_json::json!({
            "source": source, "timestamp": "2026-12-06_10-30-00", "presetName": "Sunday",
            "config": {
                "videoEnabled": true, "video": { "format": "mp4", "deinterlace": "bwdif", "height": 128, "upscale": "lanczos" },
                "audioEnabled": true, "audio": { "format": "wav", "bitrate": 192, "sampleRate": 48000, "bitDepth": 24, "channels": "mono" },
                "track": { "enabled": true, "codec": "aac", "bitrate": 192, "sampleRate": 0, "bitDepth": 0, "channels": "source" },
                "paths": { "destination": "$SOURCE_PATH/Exports", "videoFolder": "Video", "audioFolder": "Audio", "videoName": "$SOURCE_FULL_NAME" }
            }
        })).unwrap();
        let (preview, mut jobs) = workbench_plan::plan(&request).unwrap();
        assert_eq!(
            preview.outputs[0].path,
            root.join("Exports/Video/Sunday recording.mkv.mp4")
        );
        assert_eq!(
            preview.outputs[1].path,
            root.join("Exports/Audio/Sunday recording.mkv.wav")
        );
        assert!(jobs[0].output_args.iter().any(|argument| argument
            == "bwdif=mode=send_frame:deint=interlaced,scale=-2:128:flags=lanczos"));
        check_encoders(&jobs).unwrap();
        let flag = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let tasks = jobs
                .iter()
                .map(|job| scope.spawn(|| execute(job, None, &flag, |_| {})))
                .collect::<Vec<_>>();
            for task in tasks {
                assert!(task.join().unwrap().unwrap());
            }
        });
        let info = crate::media_probe::read(&preview.outputs[0].path).unwrap();
        assert_eq!(info.video.unwrap().height, Some(128));
        assert_eq!(info.audio.unwrap().codec_name.as_deref(), Some("aac"));
        let info = crate::media_probe::read(&preview.outputs[1].path).unwrap();
        assert_eq!(info.audio.unwrap().codec_name.as_deref(), Some("pcm_s24le"));
        let job = &mut jobs[0];
        let old = fs::read(&job.output.path).unwrap();
        let stamp = file_stamp(&job.output.path, &job.source).unwrap().unwrap();
        flag.store(true, Ordering::Release);
        assert!(!execute(job, Some(&stamp), &flag, |_| {}).unwrap());
        flag.store(false, Ordering::Release);
        job.output_args
            .extend(["-c:v".into(), "invalid-encoder".into()]);
        assert!(execute(job, Some(&stamp), &flag, |_| {}).is_err());
        assert_eq!(fs::read(&job.output.path).unwrap(), old);
        assert_eq!(fs::read(&job.source).unwrap(), before);
    }
}

fn ffmpeg_error(path: &Path) -> String {
    let detail = (|| {
        let mut file = fs::File::open(path)?;
        let start = file.metadata()?.len().saturating_sub(4096);
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        file.take(4096).read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(String::from_utf8_lossy(&bytes).trim().to_owned())
    })()
    .unwrap_or_default();
    if detail.is_empty() {
        "FFmpeg could not export this output.".into()
    } else {
        format!("FFmpeg could not export this output.\n{detail}")
    }
}
