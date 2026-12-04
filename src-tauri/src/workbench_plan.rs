use crate::{
    export_settings::{pair, ExportSettings, Format},
    media_probe::{self, MediaInfo, Stream},
    output_paths::{self, Paths, Variables},
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub source: PathBuf,
    pub config: Config,
    pub preset_name: String,
    pub timestamp: String,
    pub output_folder: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub video_enabled: bool,
    pub audio_enabled: bool,
    pub video: ExportSettings,
    pub audio: AudioFile,
    pub track: Track,
    pub paths: Paths,
}

#[derive(Deserialize)]
pub struct AudioFile {
    pub format: Format,
    #[serde(flatten)]
    options: AudioOptions,
}

#[derive(Deserialize)]
pub struct Track {
    enabled: bool,
    codec: String,
    #[serde(flatten)]
    options: AudioOptions,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AudioOptions {
    bitrate: u16,
    sample_rate: u32,
    channels: String,
    bit_depth: u8,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    kind: &'static str,
    pub path: PathBuf,
    details: String,
}

pub struct PlannedJob {
    pub output: Output,
    pub root: PathBuf,
    pub source: PathBuf,
    pub duration: Option<f64>,
    pub input_args: Vec<String>,
    pub output_args: Vec<String>,
    pub extension: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub outputs: Vec<Output>,
    variables: Variables,
    video_extension: String,
    audio_extension: String,
}

pub fn plan(request: &Request) -> Result<(Preview, Vec<PlannedJob>), String> {
    let source = request
        .source
        .canonicalize()
        .map_err(|error| format!("Could not open source: {error}"))?;
    if !request.source.is_absolute() {
        return Err("Choose an absolute source path.".into());
    }
    let info = media_probe::read(&source)?;
    prepare(request, &source, &info)
}

fn prepare(
    request: &Request,
    source: &Path,
    info: &MediaInfo,
) -> Result<(Preview, Vec<PlannedJob>), String> {
    let config = &request.config;
    if !config.video_enabled && !config.audio_enabled {
        return Err("Enable video or separate audio before exporting.".into());
    }
    let mut jobs = Vec::new();
    let mut variables = source_variables(request, source, info)?;
    for name in [
        "CONTAINER",
        "CODEC",
        "RESOLUTION",
        "WIDTH",
        "HEIGHT",
        "FRAMERATE",
        "CRF",
        "PRESET",
        "ENCODER",
        "UPSCALER",
        "DEINTERLACE",
        "DI",
        "VIDEO_AUDIO_CODEC",
        "VIDEO_AUDIO_BITRATE",
        "VIDEO_AUDIO_SAMPLE_RATE",
        "VIDEO_AUDIO_CHANNELS",
        "VIDEO_AUDIO_BIT_DEPTH",
        "AUDIO_FORMAT",
        "AUDIO_BITRATE",
        "AUDIO_SAMPLE_RATE",
        "AUDIO_CHANNELS",
        "AUDIO_BIT_DEPTH",
    ] {
        variables.insert(name.into(), String::new());
    }
    let video = config
        .video_enabled
        .then(|| video_streams(source, info, config))
        .transpose()?;
    let audio = config
        .audio_enabled
        .then(|| audio_stream(info, &config.audio))
        .transpose()?;
    if let Some((extension, _, args)) = &video {
        put_video_variables(&mut variables, info, config, extension, args);
    }
    if let Some((extension, args)) = &audio {
        variables.insert("AUDIO_FORMAT".into(), extension.clone());
        put_audio_variables(
            &mut variables,
            "AUDIO",
            &config.audio.options,
            info.audio.as_ref(),
            config.audio.format == Format::Source,
            args,
        );
    }
    let mut push = |separate_audio: bool, extension: &str, input_args, output_args| {
        let (root, path) = output_paths::target(
            source,
            &config.paths,
            &variables,
            separate_audio,
            extension,
            request.output_folder.as_deref(),
        )?;
        let kind = if separate_audio { "audio" } else { "video" };
        jobs.push(PlannedJob {
            output: Output {
                kind,
                path,
                details: output_details(extension, separate_audio, &variables),
            },
            root,
            source: source.to_owned(),
            duration: info.duration,
            input_args,
            output_args,
            extension: extension.into(),
        });
        Ok::<_, String>(())
    };
    let video_extension = match video {
        Some((ext, input, output)) => {
            push(false, &ext, input, output)?;
            ext
        }
        None => String::new(),
    };
    let audio_extension = match audio {
        Some((ext, args)) => {
            push(true, &ext, Vec::new(), args)?;
            ext
        }
        None => String::new(),
    };
    let outputs = jobs
        .iter()
        .map(|job| job.output.clone())
        .collect::<Vec<_>>();
    if outputs.len() == 2 && outputs[0].path == outputs[1].path {
        return Err("Video and audio need different output paths.".into());
    }
    Ok((
        Preview {
            outputs,
            variables,
            video_extension,
            audio_extension,
        },
        jobs,
    ))
}

fn output_details(extension: &str, separate_audio: bool, vars: &Variables) -> String {
    let get = |key: &str| vars.get(key).map(String::as_str).unwrap_or_default();
    let mut details = vec![extension.to_ascii_uppercase()];
    let mut add = |value: &str, prefix: &str, suffix: &str| {
        if !value.is_empty() {
            details.push(format!("{prefix}{value}{suffix}"));
        }
    };
    if separate_audio {
        add(get("AUDIO_BITRATE").trim_end_matches('k'), "", " kbps");
        add(get("AUDIO_SAMPLE_RATE"), "", " Hz");
        add(get("AUDIO_CHANNELS"), "Channels: ", "");
    } else {
        add(&get("CODEC").to_ascii_uppercase(), "", "");
        add(&get("RESOLUTION").replace('x', "×"), "", "");
        let rate = get("FRAMERATE");
        let fps = rate.split_once('-').and_then(|(n, d)| {
            let divisor = d.parse::<f64>().ok()?;
            (divisor > 0.0).then_some(n.parse::<f64>().ok()? / divisor)
        });
        let rate = fps.map_or_else(
            || rate.to_owned(),
            |fps| {
                format!("{fps:.3}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned()
            },
        );
        add(&rate, "", " fps");
        add(get("CRF"), "CRF ", "");
    }
    let mut summary = details.join(" · ");
    let audio = get("VIDEO_AUDIO_CODEC");
    if !separate_audio && !audio.is_empty() {
        summary.push_str(&format!("\nAudio: {}", audio.to_ascii_uppercase()));
        let bitrate = get("VIDEO_AUDIO_BITRATE").trim_end_matches('k');
        if !bitrate.is_empty() {
            summary.push_str(&format!(" · {bitrate} kbps"));
        }
    }
    summary
}

fn video_streams(
    source: &Path,
    info: &MediaInfo,
    config: &Config,
) -> Result<(String, Vec<String>, Vec<String>), String> {
    let video = info
        .video
        .as_ref()
        .ok_or("This recording has no video. Disable video output or choose another recording.")?;
    if config.video.format == Format::Source {
        let extension = source
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if ![
            "mp4", "mkv", "mov", "webm", "avi", "mxf", "ts", "mpeg", "mpg", "ogv", "flv", "3gp",
        ]
        .contains(&extension.as_str())
        {
            return Err(
                "Cannot copy to this source container. Select a video container explicitly.".into(),
            );
        }
        let mut args = vec!["-map".into(), "0:V:0".into()];
        if config.track.enabled {
            pair(&mut args, "-map", "0:a:0?");
        }
        pair(&mut args, "-c", "copy");
        return Ok((extension, Vec::new(), args));
    }
    let mut args = config
        .video
        .video_only_args(video.width.zip(video.height))?;
    if let Some(audio) = info.audio.as_ref().filter(|_| config.track.enabled) {
        let chosen = &config.track.codec;
        let allowed: &[&str] = match config.video.format {
            Format::Mp4 => &["aac", "copy"],
            Format::Mkv => &["aac", "opus", "flac", "pcm", "copy"],
            Format::Mov => &["aac", "pcm", "copy"],
            Format::Webm => &["opus", "copy"],
            _ => &[],
        };
        if !allowed.contains(&chosen.as_str()) {
            return Err("Choose a compatible audio track codec for this video container.".into());
        }
        if chosen == "copy" && !can_copy_track(config.video.format, codec_name(audio)) {
            return Err("This container cannot copy the source audio. Choose an audio codec or turn the Audio track off.".into());
        }
        pair(&mut args, "-map", "0:a:0");
        audio_args(&mut args, chosen, &config.track.options, audio, false)?;
    }
    Ok((
        config.video.format.extension().into(),
        config.video.input_args()?,
        args,
    ))
}

fn can_copy_track(format: Format, codec: &str) -> bool {
    match format {
        Format::Webm => matches!(codec, "opus" | "vorbis"),
        Format::Mp4 => matches!(
            codec,
            "aac" | "mp3" | "ac3" | "eac3" | "alac" | "opus" | "flac"
        ),
        Format::Mov => matches!(codec, "aac" | "mp3" | "ac3" | "alac") || codec.starts_with("pcm_"),
        Format::Mkv => !codec.is_empty(),
        _ => false,
    }
}

fn audio_stream(info: &MediaInfo, audio: &AudioFile) -> Result<(String, Vec<String>), String> {
    use Format::*;
    let stream = info.audio.as_ref().ok_or(
        "This recording has no audio. Turn off separate audio output or choose another recording.",
    )?;
    let mut args = vec!["-map".into(), "0:a:0".into(), "-vn".into()];
    let (extension, encoder) = match audio.format {
        Source => (match codec_name(stream) {
            "aac" | "alac" => "m4a", "mp3" => "mp3", "flac" => "flac", "opus" => "opus", "vorbis" => "ogg", "ac3" => "ac3", "eac3" => "eac3",
            "pcm_s16be" | "pcm_s24be" | "pcm_s32be" => "aiff",
            codec if codec.starts_with("pcm_") => "wav",
            _ => return Err("No audio-only copy format is available for this source codec. Choose an audio format.".into()),
        }, "copy"),
        Mp3 => ("mp3", "mp3"), Wav => ("wav", "pcm"), M4a => ("m4a", "aac"), Ogg => ("ogg", "vorbis"),
        Opus => ("opus", "opus"), Flac => ("flac", "flac"), Aiff => ("aiff", "pcm"),
        _ => return Err("Choose a separate audio format.".into()),
    };
    audio_args(
        &mut args,
        encoder,
        &audio.options,
        stream,
        audio.format == Aiff,
    )?;
    Ok((extension.into(), args))
}

fn audio_args(
    args: &mut Vec<String>,
    codec: &str,
    options: &AudioOptions,
    stream: &Stream,
    big_endian: bool,
) -> Result<(), String> {
    let bits = if options.bit_depth == 0 {
        stream_depth(stream).unwrap_or(16)
    } else {
        options.bit_depth
    };
    let encoder = match (codec, big_endian, bits) {
        ("mp3", _, _) => "libmp3lame",
        ("opus", _, _) => "libopus",
        ("vorbis", _, _) => "libvorbis",
        ("pcm", false, 16) => "pcm_s16le",
        ("pcm", false, 24) => "pcm_s24le",
        ("pcm", false, 32) => "pcm_s32le",
        ("pcm", true, 16) => "pcm_s16be",
        ("pcm", true, 24) => "pcm_s24be",
        ("pcm", true, 32) => "pcm_s32be",
        ("aac" | "flac" | "copy", _, _) => codec,
        _ => return Err("Choose a supported bit depth for this audio format.".into()),
    };
    pair(args, "-c:a", encoder);
    if codec == "copy" {
        return Ok(());
    }
    if matches!(codec, "aac" | "opus" | "mp3" | "vorbis") {
        let bitrate = match options.bitrate {
            0 => stream
                .bit_rate
                .as_deref()
                .and_then(|value| value.parse::<u32>().ok())
                .filter(|&value| value > 0)
                .ok_or("Source audio bitrate is unavailable. Choose a bitrate in the preset.")?,
            rate @ 16..=1536 => u32::from(rate) * 1000,
            _ => return Err("Choose an audio bitrate between 16 and 1536 kbps.".into()),
        };
        pair(args, "-b:a", format!("{}k", f64::from(bitrate) / 1000.0));
    }
    if codec == "flac" {
        match bits {
            16 => pair(args, "-sample_fmt", "s16"),
            24 => {
                pair(args, "-sample_fmt", "s32");
                pair(args, "-bits_per_raw_sample", 24);
            }
            _ => {
                return Err(
                    "FLAC export supports 16-bit or 24-bit. Choose an explicit bit depth.".into(),
                )
            }
        }
    }
    match options.sample_rate {
        0 => {}
        rate @ 8000..=384000 => pair(args, "-ar", rate),
        _ => return Err("Choose a sample rate from 8000 to 384000 Hz.".into()),
    }
    let layout = options.channels.trim();
    if layout != "source" {
        if !matches!(
            layout,
            "mono"
                | "stereo"
                | "2.1"
                | "3.0"
                | "4.0"
                | "quad"
                | "5.0"
                | "5.1"
                | "5.1(side)"
                | "6.1"
                | "7.1"
                | "7.1(wide)"
        ) {
            return Err("Choose a supported channel layout, such as mono, stereo, or 5.1.".into());
        }
        pair(args, "-channel_layout", layout);
    }
    Ok(())
}

fn stream_depth(stream: &Stream) -> Option<u8> {
    stream
        .bits_per_raw_sample
        .as_deref()
        .and_then(|v| v.parse().ok())
        .or(stream.bits_per_sample)
        .filter(|v| *v != 0)
}

fn codec_name(stream: &Stream) -> &str {
    stream.codec_name.as_deref().unwrap_or("")
}

fn source_variables(
    request: &Request,
    source: &Path,
    info: &MediaInfo,
) -> Result<Variables, String> {
    let source_path = source
        .parent()
        .and_then(Path::to_str)
        .ok_or("The source folder is not a supported path.")?;
    let source_path = format!(
        "{}{}",
        source_path.trim_end_matches(std::path::MAIN_SEPARATOR),
        std::path::MAIN_SEPARATOR
    );
    let timestamp = &request.timestamp;
    if timestamp.len() != 19
        || !timestamp.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 | 13 | 16 => b == b'-',
            10 => b == b'_',
            _ => b.is_ascii_digit(),
        })
    {
        return Err("Could not format the export date.".into());
    }
    let video = info.video.as_ref();
    let audio = info.audio.as_ref();
    let size = video
        .and_then(|stream| stream.width.zip(stream.height))
        .map(|(w, h)| format!("{w}x{h}"))
        .unwrap_or_default();
    let duration = info
        .duration
        .map(|t| format!("{}m{}s", t as u64 / 60, t as u64 % 60))
        .unwrap_or_default();
    Ok([
        ("SOURCE_PATH", source_path),
        (
            "SOURCE_NAME",
            source
                .file_stem()
                .and_then(|v| v.to_str())
                .ok_or("The source filename is not supported.")?
                .into(),
        ),
        (
            "SOURCE_FULL_NAME",
            source
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .into(),
        ),
        (
            "SOURCE_EXTENSION",
            source
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .into(),
        ),
        ("SOURCE_RESOLUTION", size),
        (
            "SOURCE_FRAMERATE",
            video.map(frame_rate).unwrap_or_default(),
        ),
        (
            "SOURCE_VIDEO_CODEC",
            video.map(codec_name).unwrap_or_default().into(),
        ),
        (
            "SOURCE_AUDIO_CODEC",
            audio.map(codec_name).unwrap_or_default().into(),
        ),
        ("SOURCE_DURATION", duration),
        (
            "SOURCE_SCAN",
            video
                .and_then(|s| s.field_order.as_deref())
                .unwrap_or_default()
                .into(),
        ),
        ("DATE", timestamp[..10].into()),
        ("TIME", timestamp[11..].into()),
        ("DATETIME", timestamp.clone()),
        ("YEAR", timestamp[..4].into()),
        ("MONTH", timestamp[5..7].into()),
        ("DAY", timestamp[8..10].into()),
        ("PRESET_NAME", request.preset_name.clone()),
    ]
    .into_iter()
    .map(|(name, value)| (name.into(), value))
    .collect())
}

fn frame_rate(stream: &Stream) -> String {
    let rate = stream.avg_frame_rate.as_deref().unwrap_or("");
    if rate == "0/0" {
        String::new()
    } else {
        rate.replace('/', "-")
    }
}

fn put_audio_variables(
    vars: &mut Variables,
    prefix: &str,
    settings: &AudioOptions,
    stream: Option<&Stream>,
    copy: bool,
    args: &[String],
) {
    let source_rate = stream
        .and_then(|s| s.sample_rate.clone())
        .unwrap_or_default();
    let source_depth = stream
        .and_then(stream_depth)
        .map(|bits| bits.to_string())
        .unwrap_or_default();
    let source_channels = stream
        .and_then(|s| s.channels)
        .map(|n| n.to_string())
        .unwrap_or_default();
    for (name, value) in [
        (
            "BITRATE",
            args.windows(2)
                .find(|pair| pair[0] == "-b:a")
                .map(|pair| pair[1].clone())
                .unwrap_or_default(),
        ),
        (
            "SAMPLE_RATE",
            if copy || settings.sample_rate == 0 {
                source_rate
            } else {
                settings.sample_rate.to_string()
            },
        ),
        (
            "CHANNELS",
            if copy || settings.channels == "source" {
                source_channels
            } else {
                settings.channels.clone()
            },
        ),
        (
            "BIT_DEPTH",
            if copy || settings.bit_depth == 0 {
                source_depth
            } else {
                settings.bit_depth.to_string()
            },
        ),
    ] {
        vars.insert(format!("{prefix}_{name}"), value);
    }
}

fn put_video_variables(
    vars: &mut Variables,
    info: &MediaInfo,
    config: &Config,
    extension: &str,
    args: &[String],
) {
    let video = &config.video;
    let original = video.format == Format::Source;
    let source = info.video.as_ref().expect("validated by video_streams");
    let height = if original {
        None
    } else {
        video.height.map(u32::from)
    }
    .or(source.height);
    let width = if original {
        source.width
    } else if let Some(width) = video.width {
        Some(u32::from(width))
    } else {
        source
            .width
            .zip(source.height)
            .zip(height)
            .filter(|((_, old_h), _)| *old_h != 0)
            .map(|((old_w, old_h), new_h)| {
                ((f64::from(old_w) * f64::from(new_h) / f64::from(old_h) / 2.0).round() as u32) * 2
            })
    };
    let resolution = width
        .zip(height)
        .map(|(w, h)| format!("{w}x{h}"))
        .unwrap_or_default();
    let deinterlace = !original && video.deinterlace != "off";
    let upsizing = width.zip(source.width).is_some_and(|(new, old)| new > old)
        || height
            .zip(source.height)
            .is_some_and(|(new, old)| new > old);
    let copied_audio = original || config.track.codec == "copy";
    let conditional = |enabled, value: String| if enabled { value } else { String::new() };
    for (key, value) in [
        ("CONTAINER", extension.into()),
        (
            "CODEC",
            if original {
                codec_name(source)
            } else {
                match video.codec.as_str() {
                    "libx264" => "h264",
                    "libx265" => "h265",
                    "libvp9" => "vp9",
                    "libsvtav1" => "av1",
                    other => other,
                }
            }
            .into(),
        ),
        ("RESOLUTION", resolution),
        ("WIDTH", width.map(|w| w.to_string()).unwrap_or_default()),
        ("HEIGHT", height.map(|h| h.to_string()).unwrap_or_default()),
        (
            "FRAMERATE",
            if original || video.framerate == "source" {
                frame_rate(source)
            } else {
                video.framerate.replace('/', "-")
            },
        ),
        ("CRF", conditional(!original, video.quality.to_string())),
        ("PRESET", conditional(!original, video.speed.clone())),
        ("ENCODER", conditional(!original, video.hardware.clone())),
        (
            "DEINTERLACE",
            conditional(deinterlace, video.deinterlace.clone()),
        ),
        (
            "DI",
            conditional(
                deinterlace
                    && (!video.only_interlaced
                        || source
                            .field_order
                            .as_deref()
                            .is_some_and(|field| ["tt", "bb", "tb", "bt"].contains(&field))),
                "DI".into(),
            ),
        ),
        (
            "UPSCALER",
            conditional(!original && upsizing, video.upscale.clone()),
        ),
        (
            "VIDEO_AUDIO_CODEC",
            conditional(
                config.track.enabled && info.audio.is_some(),
                if copied_audio {
                    info.audio
                        .as_ref()
                        .map(codec_name)
                        .unwrap_or_default()
                        .into()
                } else {
                    config.track.codec.clone()
                },
            ),
        ),
    ] {
        vars.insert(key.into(), value);
    }
    if config.track.enabled {
        put_audio_variables(
            vars,
            "VIDEO_AUDIO",
            &config.track.options,
            info.audio.as_ref(),
            copied_audio,
            args,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_details_use_resolved_values_and_omit_missing_settings() {
        let vars = [
            ("CODEC", "h264"),
            ("RESOLUTION", "1920x1080"),
            ("FRAMERATE", "30000-1001"),
            ("AUDIO_BITRATE", "128k"),
        ]
        .into_iter()
        .map(|(key, value)| (key.into(), value.into()))
        .collect();
        assert_eq!(
            output_details("mp4", false, &vars),
            "MP4 · H264 · 1920×1080 · 29.97 fps"
        );
        assert_eq!(output_details("mp3", true, &vars), "MP3 · 128 kbps");
    }

    #[test]
    fn matches_reported_audio_bitrate_only_for_lossy_encoding() {
        let stream = serde_json::from_str(r#"{"codec_type":"audio","bit_rate":"127123"}"#).unwrap();
        let missing = serde_json::from_str(r#"{"codec_type":"audio"}"#).unwrap();
        let options = AudioOptions {
            bitrate: 0,
            sample_rate: 0,
            channels: "source".into(),
            bit_depth: 0,
        };
        let mut args = Vec::new();
        audio_args(&mut args, "aac", &options, &stream, false).unwrap();
        assert_eq!(args, ["-c:a", "aac", "-b:a", "127.123k"]);
        let mut vars = Variables::new();
        put_audio_variables(&mut vars, "AUDIO", &options, Some(&stream), false, &args);
        assert_eq!(vars["AUDIO_BITRATE"], "127.123k");
        assert!(audio_args(&mut Vec::new(), "mp3", &options, &missing, false).is_err());
        for codec in ["flac", "pcm", "copy"] {
            let mut args = Vec::new();
            audio_args(&mut args, codec, &options, &missing, false).unwrap();
            assert!(!args.iter().any(|arg| arg == "-b:a"));
        }
    }
}
