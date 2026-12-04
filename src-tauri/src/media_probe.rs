use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Deserialize, Serialize)]
pub struct Stream {
    #[serde(skip_serializing)]
    codec_type: String,
    pub codec_name: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub field_order: Option<String>,
    pub avg_frame_rate: Option<String>,
    pub sample_rate: Option<String>,
    pub bit_rate: Option<String>,
    pub channels: Option<u8>,
    pub bits_per_raw_sample: Option<String>,
    pub bits_per_sample: Option<u8>,
    #[serde(default, skip_serializing)]
    disposition: Disposition,
}

#[derive(Default, Deserialize)]
struct Disposition {
    #[serde(default)]
    attached_pic: u8,
}

#[derive(Serialize)]
pub struct MediaInfo {
    pub video: Option<Stream>,
    pub audio: Option<Stream>,
    pub duration: Option<f64>,
    pub format_name: Option<String>,
}

#[derive(Deserialize)]
struct ProbeOutput {
    streams: Vec<Stream>,
    format: Option<ProbeFormat>,
}

#[derive(Deserialize)]
struct ProbeFormat {
    duration: Option<String>,
    format_name: Option<String>,
}

fn parse(bytes: &[u8]) -> Result<MediaInfo, String> {
    let probe: ProbeOutput = serde_json::from_slice(bytes)
        .map_err(|err| format!("Could not read media details: {err}"))?;
    let duration = probe
        .format
        .as_ref()
        .and_then(|format| format.duration.as_deref())
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0);
    let mut info = MediaInfo {
        video: None,
        audio: None,
        duration,
        format_name: probe.format.and_then(|format| format.format_name),
    };
    for stream in probe.streams {
        match stream.codec_type.as_str() {
            "video" if stream.disposition.attached_pic == 0 && info.video.is_none() => {
                info.video = Some(stream)
            }
            "audio" if info.audio.is_none() => info.audio = Some(stream),
            _ => {}
        }
    }
    if info.video.is_none() && info.audio.is_none() {
        return Err("No playable video or audio stream found.".into());
    }
    Ok(info)
}

pub fn read(source: &Path) -> Result<MediaInfo, String> {
    if !source.is_absolute() || !source.is_file() {
        return Err("Choose an existing local media file.".into());
    }
    let ffprobe = super::installed_tool("ffprobe")?;
    let probe = super::tool_command(&ffprobe)
        .args([
            "-v", "error", "-protocol_whitelist", "file", "-show_entries",
            "stream=codec_type,codec_name,width,height,field_order,avg_frame_rate,sample_rate,bit_rate,channels,bits_per_raw_sample,bits_per_sample:stream_disposition=attached_pic:format=duration,format_name",
            "-of", "json", "-i",
        ])
        .arg(source)
        .output()
        .map_err(|err| format!("Could not run ffprobe: {err}"))?;
    if !probe.status.success() {
        return Err("Could not read the selected media file.".into());
    }
    parse(&probe.stdout)
}

#[tauri::command]
pub async fn probe_media(source: PathBuf) -> Result<MediaInfo, String> {
    tauri::async_runtime::spawn_blocking(move || read(&source))
        .await
        .map_err(|err| format!("Media inspection stopped: {err}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_stream_details_and_ignores_cover_art() {
        let info = parse(br#"{"streams":[
            {"codec_type":"video","codec_name":"mjpeg","disposition":{"attached_pic":1}},
            {"codec_type":"video","codec_name":"h264","width":1920,"height":1080,"field_order":"tt"},
            {"codec_type":"audio","codec_name":"aac","bit_rate":"128000"}],"format":{"duration":"33.25","format_name":"matroska,webm"}}"#).unwrap();
        let video = info.video.unwrap();
        assert_eq!(video.width, Some(1920));
        assert_eq!(video.field_order.as_deref(), Some("tt"));
        let audio = info.audio.unwrap();
        assert_eq!(audio.codec_name.as_deref(), Some("aac"));
        assert_eq!(audio.bit_rate.as_deref(), Some("128000"));
        assert_eq!(info.duration, Some(33.25));
        assert_eq!(info.format_name.as_deref(), Some("matroska,webm"));
    }
}
