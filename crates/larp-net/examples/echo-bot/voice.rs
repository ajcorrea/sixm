//! The greeting as voice frames, laid out as the game sends them
//! (mods/sixm/src/voice.rs): a 0x61 marker, 160 companded 8 kHz samples, then
//! a 0x62 marker and an Opus packet of the 16 kHz, 20 ms frame.

use larp_net::proto::{MAX_OPUS_VOICE, OPUS_VOICE_MARKER};
use opus_pure::{Application, OpusEncoder};

const RATE: u32 = 16000;
const SAMPLES: usize = 320;
const MARKER: u8 = 0x61;

/// The greeting it says to its player, recorded at 16 kHz.
pub const GREETING: &[u8] = include_bytes!("greeting.wav");

/// 16-bit mono PCM `wav` at 16 kHz as voice frames, 20 ms each.
pub fn frames(wav: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let pcm = samples(wav)?;
    let mut codec = OpusEncoder::new(RATE as i32, 1, Application::Voip).map_err(|e| format!("opus: {e:?}"))?;
    codec.bitrate_bps = 24_000;
    let mut out = Vec::new();
    for chunk in pcm.chunks(SAMPLES) {
        let mut frame = [0.0f32; SAMPLES];
        frame[..chunk.len()].copy_from_slice(chunk);
        let mut f = Vec::with_capacity(1 + SAMPLES / 2 + 1 + MAX_OPUS_VOICE);
        f.push(MARKER);
        f.extend(frame.chunks_exact(2).map(|p| compand((p[0] + p[1]) * 0.5)));
        let mut packet = [0; MAX_OPUS_VOICE];
        if let Ok(n) = codec.encode(&frame, SAMPLES, &mut packet)
            && n > 0
        {
            f.push(OPUS_VOICE_MARKER);
            f.extend_from_slice(&packet[..n]);
        }
        out.push(f);
    }
    Ok(out)
}

fn compand(sample: f32) -> u8 {
    let x = if sample.is_finite() { sample.clamp(-1.0, 1.0) } else { 0.0 };
    (128.0 + 127.0 * x.signum() * (255.0 * x.abs()).ln_1p() / 256.0_f32.ln()).round() as u8
}

/// The samples of a plain 16-bit mono WAV at 16 kHz, from -1 to 1.
fn samples(wav: &[u8]) -> Result<Vec<f32>, String> {
    let u16_at = |i: usize| wav.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |i: usize| wav.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if wav.get(..4) != Some(b"RIFF") || wav.get(8..12) != Some(b"WAVE") {
        return Err("not a WAV file".into());
    }
    let (mut at, mut format) = (12, None);
    while let (Some(id), Some(len)) = (wav.get(at..at + 4), u32_at(at + 4)) {
        let body = at + 8;
        let len = len as usize;
        match id {
            b"fmt " => format = Some((u16_at(body), u16_at(body + 2), u32_at(body + 4), u16_at(body + 14))),
            b"data" => {
                if format != Some((Some(1), Some(1), Some(RATE), Some(16))) {
                    return Err("the greeting must be 16-bit mono PCM at 16 kHz".into());
                }
                // espeak leaves the size unset (0 or too big) when it writes to a pipe.
                let end = if len == 0 { wav.len() } else { (body + len).min(wav.len()) };
                let data = wav.get(body..end).ok_or("no samples")?;
                return Ok(data.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect());
            }
            _ => {}
        }
        at = body + len + (len & 1);
    }
    Err("no samples".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_greeting_is_frames_players_can_play() {
        let frames = super::frames(super::GREETING).unwrap();
        assert!(frames.len() > 100, "{} frames", frames.len());
        for f in &frames {
            let (legacy, opus) = larp_net::proto::voice_extension(f).expect("legacy and Opus parts");
            assert_eq!(legacy.len(), larp_net::proto::LEGACY_VOICE_LEN);
            assert!(!opus.is_empty());
        }
    }
}
