use serde::Deserialize;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Source,
    Mp4,
    Mkv,
    Mov,
    Webm,
    Mp3,
    Wav,
    Flac,
    M4a,
    Ogg,
    Opus,
    Aiff,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Mp4 => "mp4",
            Self::Mkv => "mkv",
            Self::Mov => "mov",
            Self::Webm => "webm",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::M4a => "m4a",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
            Self::Aiff => "aiff",
        }
    }

    pub fn is_video(self) -> bool {
        matches!(self, Self::Mp4 | Self::Mkv | Self::Mov | Self::Webm)
    }
}

#[derive(Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ExportSettings {
    pub format: Format,
    pub codec: String,
    pub quality: u8,
    pub speed: String,
    pub height: Option<u16>,
    pub width: Option<u16>,
    pub framerate: String,
    pub deinterlace: String,
    pub only_interlaced: bool,
    pub hardware: String,
    vaapi_device: String,
    pub upscale: String,
    #[cfg(test)]
    sample_rate: u32,
    #[cfg(test)]
    channels: u8,
    #[cfg(test)]
    bit_depth: u8,
    #[cfg(test)]
    bitrate: u16,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            format: Format::Mp4,
            codec: "libx264".into(),
            quality: 23,
            speed: "medium".into(),
            height: None,
            width: None,
            framerate: "source".into(),
            deinterlace: "off".into(),
            only_interlaced: true,
            hardware: "none".into(),
            vaapi_device: "/dev/dri/renderD128".into(),
            upscale: "bicubic".into(),
            #[cfg(test)]
            sample_rate: 48000,
            #[cfg(test)]
            channels: 2,
            #[cfg(test)]
            bit_depth: 16,
            #[cfg(test)]
            bitrate: 192,
        }
    }
}

fn encoders_for_os(os: &str) -> &'static [&'static str] {
    match os {
        "macos" => &["videotoolbox"],
        "windows" => &["nvenc", "amf", "qsv"],
        "linux" => &["nvenc", "amf", "qsv", "vaapi"],
        _ => &[],
    }
}

#[tauri::command]
pub fn hardware_encoders() -> &'static [&'static str] {
    encoders_for_os(std::env::consts::OS)
}

pub fn pair(args: &mut Vec<String>, key: &str, value: impl ToString) {
    args.extend([key.to_string(), value.to_string()]);
}

impl ExportSettings {
    pub fn input_args(&self) -> Result<Vec<String>, String> {
        let mut args = Vec::new();
        if self.format.is_video() && self.codec != "copy" && self.hardware == "vaapi" {
            if !cfg!(target_os = "linux")
                || !self
                    .vaapi_device
                    .strip_prefix("/dev/dri/renderD")
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err("Choose a valid Linux VAAPI render device.".into());
            }
            pair(&mut args, "-vaapi_device", &self.vaapi_device);
        }
        Ok(args)
    }

    #[cfg(test)]
    pub fn output_args(&self) -> Result<Vec<String>, String> {
        if !self.format.is_video() {
            return self.audio_args();
        }
        let mut args = self.video_only_args(None)?;
        pair(&mut args, "-map", "0:a:0?");
        if self.codec == "copy" {
            pair(&mut args, "-c", "copy");
        } else {
            pair(
                &mut args,
                "-c:a",
                if self.format == Format::Webm {
                    "libopus"
                } else {
                    "aac"
                },
            );
        }
        Ok(args)
    }

    pub fn video_only_args(&self, source: Option<(u32, u32)>) -> Result<Vec<String>, String> {
        use Format::*;
        match (self.codec.as_str(), self.format) {
            ("libx264" | "libx265", Mp4 | Mkv | Mov)
            | ("libvp9" | "libsvtav1", Webm | Mkv | Mp4)
            | ("copy", Mp4 | Mkv | Mov | Webm) => {}
            _ => return Err("Choose a compatible video codec and container.".into()),
        }
        let mut args = vec!["-map".into(), "0:V:0".into()];
        if self.codec == "copy" {
            pair(&mut args, "-c:v", "copy");
        } else {
            self.video_encode_args(&mut args, source)?;
        }
        if matches!(self.format, Mp4 | Mov) {
            pair(&mut args, "-movflags", "+faststart");
        }
        Ok(args)
    }

    fn video_encode_args(
        &self,
        args: &mut Vec<String>,
        source: Option<(u32, u32)>,
    ) -> Result<(), String> {
        let max_quality = if matches!(self.codec.as_str(), "libvp9" | "libsvtav1") {
            63
        } else {
            51
        };
        let speed = [
            "ultrafast",
            "superfast",
            "veryfast",
            "faster",
            "fast",
            "medium",
            "slow",
            "slower",
            "veryslow",
        ]
        .iter()
        .position(|&value| value == self.speed);
        let Some(speed) = speed.filter(|_| self.quality <= max_quality) else {
            return Err(format!(
                "Choose a valid speed and quality from 0 to {max_quality}."
            ));
        };
        let quality = self.quality;
        let hw = self.hardware.as_str();
        if hw == "none" {
            let encoder = if self.codec == "libvp9" {
                "libvpx-vp9"
            } else {
                &self.codec
            };
            pair(args, "-c:v", encoder);
            pair(args, "-crf", quality);
            match self.codec.as_str() {
                "libvp9" => {
                    pair(args, "-b:v", 0);
                    pair(args, "-cpu-used", 8 - speed);
                }
                "libsvtav1" => pair(args, "-preset", 12 - speed),
                _ => pair(args, "-preset", &self.speed),
            }
        } else {
            let family = match self.codec.as_str() {
                "libx264" => "h264",
                "libx265" => "hevc",
                _ => return Err("Hardware encoding requires H.264 or H.265.".into()),
            };
            self.hardware_args(args, family, speed)?;
        }
        self.filter_args(args, source)?;
        if hw != "vaapi" {
            pair(args, "-pix_fmt", "yuv420p");
        }
        Ok(())
    }

    fn hardware_args(
        &self,
        args: &mut Vec<String>,
        family: &str,
        speed: usize,
    ) -> Result<(), String> {
        let hw = self.hardware.as_str();
        if !hardware_encoders().contains(&hw) {
            return Err("This hardware encoder is not supported on this platform. Choose another encoder in the preset.".into());
        }
        let quality = self.quality;
        match hw {
            "nvenc" => {
                pair(args, "-cq", quality);
                pair(
                    args,
                    "-preset",
                    format!("p{}", [1, 1, 2, 3, 4, 5, 6, 7, 7][speed]),
                );
            }
            "amf" => {
                pair(args, "-rc", "cqp");
                pair(args, "-qp_i", quality);
                pair(args, "-qp_p", quality);
            }
            "qsv" => {
                pair(args, "-global_quality", quality.max(1));
                pair(args, "-preset", &self.speed);
            }
            "videotoolbox" => pair(args, "-q:v", 100 - u32::from(quality) * 100 / 51),
            "vaapi" => pair(args, "-qp", quality),
            _ => return Err("This hardware encoder is not supported on this platform.".into()),
        }
        pair(args, "-c:v", format!("{family}_{hw}"));
        Ok(())
    }

    fn filter_args(
        &self,
        args: &mut Vec<String>,
        source: Option<(u32, u32)>,
    ) -> Result<(), String> {
        let mut filters = Vec::new();
        match self.deinterlace.as_str() {
            "off" => {}
            algorithm @ ("yadif" | "bwdif" | "estdif") => {
                let frames = if self.only_interlaced {
                    "interlaced"
                } else {
                    "all"
                };
                filters.push(format!("{algorithm}=mode=send_frame:deint={frames}"));
            }
            _ => return Err("Choose a supported deinterlacing algorithm.".into()),
        }
        let dimension = |n| (2..=16384).contains(&n) && n % 2 == 0;
        let scale = match (self.width, self.height) {
            (Some(w), Some(h)) if dimension(w) && dimension(h) => Some(format!("scale={w}:{h}")),
            (None, Some(h)) if dimension(h) => Some(format!("scale=-2:{h}")),
            (None, None) => None,
            _ => return Err("Use even dimensions between 2 and 16384 pixels.".into()),
        };
        if let Some(mut scale) = scale {
            if source.is_some_and(|(w, h)| {
                self.width.is_some_and(|width| u32::from(width) > w)
                    || self.height.is_some_and(|height| u32::from(height) > h)
            }) {
                let method = match self.upscale.as_str() {
                    "bicubic" | "lanczos" | "spline" | "bilinear" | "neighbor" => &self.upscale,
                    _ => return Err("Choose an available FFmpeg upscaling method.".into()),
                };
                scale.push_str(&format!(":flags={method}"));
            }
            filters.push(scale);
        }
        if self.hardware == "vaapi" {
            filters.extend(["format=nv12".into(), "hwupload".into()]);
        }
        if !filters.is_empty() {
            pair(args, "-vf", filters.join(","));
        }
        let fps = match self.framerate.as_str() {
            "source" => return Ok(()),
            "23.976" => "24000/1001",
            "29.97" => "30000/1001",
            "59.94" => "60000/1001",
            fps if valid_frame_rate(fps) => fps,
            _ => {
                return Err(
                    "Use a positive frame rate up to 1000, such as 48 or 24000/1001.".into(),
                )
            }
        };
        pair(args, "-r", fps);
        Ok(())
    }

    #[cfg(test)]
    fn audio_args(&self) -> Result<Vec<String>, String> {
        use Format::*;
        let codec = match (self.format, self.bit_depth) {
            (Mp3, _) => "libmp3lame",
            (M4a, _) => "aac",
            (Ogg, _) => "libvorbis",
            (Opus, _) => "libopus",
            (Flac, _) => "flac",
            (Wav, 16) => "pcm_s16le",
            (Wav, 24) => "pcm_s24le",
            (Wav, 32) => "pcm_f32le",
            (Aiff, 16) => "pcm_s16be",
            (Aiff, 24) => "pcm_s24be",
            (Aiff, 32) => "pcm_s32be",
            _ => return Err("Choose a supported audio format and bit depth.".into()),
        };
        if ![22050, 44100, 48000, 96000, 192000].contains(&self.sample_rate)
            || ![1, 2].contains(&self.channels)
        {
            return Err("Choose a supported sample rate and channel count.".into());
        }
        let mut args = vec!["-map".into(), "0:a:0".into(), "-vn".into()];
        pair(&mut args, "-c:a", codec);
        if matches!(self.format, Mp3 | M4a | Ogg | Opus) {
            if !(32..=320).contains(&self.bitrate) {
                return Err("Choose a bitrate between 32 and 320 kbps.".into());
            }
            pair(&mut args, "-b:a", format!("{}k", self.bitrate));
        }
        pair(&mut args, "-ar", self.sample_rate);
        pair(&mut args, "-ac", self.channels);
        Ok(args)
    }
}

fn valid_frame_rate(fps: &str) -> bool {
    if fps.is_empty()
        || fps.len() > 24
        || !fps
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.' || byte == b'/')
    {
        return false;
    }
    let valid = |rate: f64| rate.is_finite() && rate > 0.0 && rate <= 1000.0;
    if let Some((a, b)) = fps.split_once('/') {
        return a
            .parse::<u32>()
            .ok()
            .zip(b.parse::<u32>().ok())
            .is_some_and(|(a, b)| b > 0 && valid(f64::from(a) / f64::from(b)));
    }
    fps.parse::<f64>().is_ok_and(valid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_only_platform_compatible_hardware_encoders() {
        assert_eq!(encoders_for_os("macos"), &["videotoolbox"]);
        assert_eq!(encoders_for_os("windows"), &["nvenc", "amf", "qsv"]);
        assert_eq!(encoders_for_os("linux"), &["nvenc", "amf", "qsv", "vaapi"]);
        assert!(encoders_for_os("other").is_empty());
    }

    #[test]
    fn rejects_incompatible_or_invalid_settings() {
        let mut settings = ExportSettings {
            format: Format::Webm,
            ..Default::default()
        };
        assert!(settings.output_args().unwrap_err().contains("compatible"));
        settings.codec = "libvp9".into();
        settings.height = Some(63);
        assert!(settings
            .output_args()
            .unwrap_err()
            .contains("even dimensions"));
    }

    #[test]
    fn copy_skips_encoding_options() {
        let settings = ExportSettings {
            codec: "copy".into(),
            height: Some(480),
            hardware: "vaapi".into(),
            ..Default::default()
        };
        assert!(settings.input_args().unwrap().is_empty());
        let args = settings.output_args().unwrap();
        assert!(args.windows(2).any(|pair| pair == ["-c", "copy"]));
        assert!(!args.iter().any(|arg| arg == "-vf"));
    }
}
