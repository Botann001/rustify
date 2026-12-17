use rodio::source::SeekError;
use rodio::Source;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const MAX_DECODE_ERRORS: usize = 8;

/// File wrapper implementing `symphonia::core::io::MediaSource` with accurate `byte_len()`
/// and optional byte offset (used to skip zero-length ID3v2 headers that trigger an
/// `out of bounds` bug in Symphonia 0.5's ID3v2 reader).
struct OffsetFileSource {
    file: File,
    offset: u64,
    len: u64,
}

impl OffsetFileSource {
    fn open(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| format!("Failed opening audio file: {e}"))?;
        let total_len = file
            .metadata()
            .map_err(|e| format!("Failed reading file metadata: {e}"))?
            .len();

        let mut offset = 0u64;
        if total_len >= 10 {
            let mut hdr = [0u8; 10];
            if file.read_exact(&mut hdr).is_ok() {
                // Skip empty ID3v2 header ("ID3" + flags + synchsafe size == 0)
                if &hdr[0..3] == b"ID3" && hdr[6..10] == [0, 0, 0, 0] {
                    offset = 10;
                }
            }
            file.seek(SeekFrom::Start(offset))
                .map_err(|e| format!("Seek error: {e}"))?;
        }

        Ok(Self {
            file,
            offset,
            len: total_len.saturating_sub(offset),
        })
    }
}

impl Read for OffsetFileSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf)
    }
}

impl Seek for OffsetFileSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let target = match pos {
            SeekFrom::Start(n) => self.offset.saturating_add(n),
            SeekFrom::End(n) => {
                let end = (self.offset + self.len) as i64 + n;
                end.max(self.offset as i64) as u64
            }
            SeekFrom::Current(n) => {
                let cur = self.file.stream_position()? as i64 + n;
                cur.max(self.offset as i64) as u64
            }
        };
        let actual = self.file.seek(SeekFrom::Start(target))?;
        Ok(actual.saturating_sub(self.offset))
    }
}

impl MediaSource for OffsetFileSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

/// Direct Symphonia-backed `rodio::Source<Item = f32>` that preserves `byte_len()` for
/// M4A/MP4 containers and skips empty ID3v2 tags on MP3 streams.
pub struct SymphoniaFileSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    channels: u16,
    sample_rate: u32,
    total_duration: Option<Duration>,
    samples: Vec<f32>,
    sample_pos: usize,
}

impl SymphoniaFileSource {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let path_ref = path.as_ref();
        let source = OffsetFileSource::open(path_ref)?;

        let mut hint = Hint::new();
        if let Some(ext) = path_ref.extension().and_then(|e| e.to_str()) {
            hint.with_extension(&ext.to_lowercase());
        }

        let mss = MediaSourceStream::new(Box::new(source) as Box<dyn MediaSource>, Default::default());

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| format!("Unsupported or invalid audio format: {e}"))?;

        let format = probed.format;
        let track = format
            .default_track()
            .filter(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .or_else(|| {
                format
                    .tracks()
                    .iter()
                    .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            })
            .ok_or_else(|| "No playable audio track found in file".to_string())?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();

        let total_duration = codec_params
            .time_base
            .zip(codec_params.n_frames)
            .map(|(tb, frames)| {
                let t = tb.calc_time(frames);
                let nanos = (t.frac.clamp(0.0, 0.999_999_999) * 1_000_000_000.0) as u32;
                Duration::new(t.seconds, nanos)
            });

        let decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| format!("Failed creating audio codec decoder: {e}"))?;

        let mut src = Self {
            format,
            decoder,
            track_id,
            channels: codec_params
                .channels
                .map(|c| c.count() as u16)
                .unwrap_or(2)
                .max(1),
            sample_rate: codec_params.sample_rate.unwrap_or(44100).max(8000),
            total_duration,
            samples: Vec::new(),
            sample_pos: 0,
        };

        if !src.decode_next_packet() {
            return Err("Audio stream contained no decodable audio frames".to_string());
        }

        Ok(src)
    }

    fn decode_next_packet(&mut self) -> bool {
        let mut consecutive_errors = 0usize;
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(_) => return false,
            };

            if packet.track_id() != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    let spec = *decoded.spec();
                    let frames = decoded.frames();
                    if frames == 0 {
                        continue;
                    }
                    self.channels = (spec.channels.count() as u16).max(1);
                    self.sample_rate = spec.rate.max(8000);

                    let mut sample_buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                    sample_buf.copy_interleaved_ref(decoded);
                    self.samples.clear();
                    self.samples.extend_from_slice(sample_buf.samples());
                    self.sample_pos = 0;
                    return true;
                }
                Err(SymphoniaError::DecodeError(_)) => {
                    consecutive_errors += 1;
                    if consecutive_errors >= MAX_DECODE_ERRORS {
                        return false;
                    }
                }
                Err(SymphoniaError::ResetRequired) => {
                    self.decoder.reset();
                }
                Err(_) => return false,
            }
        }
    }
}

impl Iterator for SymphoniaFileSource {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.sample_pos >= self.samples.len() {
            if !self.decode_next_packet() {
                return None;
            }
        }
        let sample = self.samples[self.sample_pos];
        self.sample_pos += 1;
        Some(sample)
    }
}

impl Source for SymphoniaFileSource {
    #[inline]
    fn current_frame_len(&self) -> Option<usize> {
        let rem = self.samples.len().saturating_sub(self.sample_pos);
        if rem > 0 {
            Some(rem)
        } else {
            None
        }
    }

    #[inline]
    fn channels(&self) -> u16 {
        self.channels
    }

    #[inline]
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        self.total_duration
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let secs = pos.as_secs();
        let frac = pos.subsec_nanos() as f64 / 1_000_000_000.0;
        let time = symphonia::core::units::Time::new(secs, frac);

        self.format
            .seek(
                SeekMode::Coarse,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track_id),
                },
            )
            .map_err(|_| SeekError::NotSupported {
                underlying_source: "SymphoniaFileSource",
            })?;

        self.decoder.reset();
        self.samples.clear();
        self.sample_pos = 0;
        Ok(())
    }
}
