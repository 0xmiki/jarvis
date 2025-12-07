use anyhow::Result;
use std::path::PathBuf;
use std::fs;

use crate::tts::helper::{
    load_text_to_speech, load_voice_style, timer, write_wav_file, sanitize_filename, play_audio_buffer,
};

pub fn synthesize_speech(text: &str) -> Result<()> {
    // --- 1. Set parameters --- //
    let total_step = 7;
    let speed = 1.05;
    let n_test = 1;
    let voice_style_paths = vec!["assets/voice_styles/F2.json".to_string()];
    let text_list = vec![text.to_string()];
    let save_dir = "results";
    let batch = false;

    let bsz = voice_style_paths.len();

    // --- 2. Load TTS components --- //
    let mut text_to_speech = load_text_to_speech("assets/onnx", false)?;

    // --- 3. Load voice styles --- //
    let style = load_voice_style(&voice_style_paths, true)?;

    // --- 4. Synthesize speech --- //
    fs::create_dir_all(save_dir)?;

    for n in 0..n_test {
        println!("\n[{}/{}] Starting synthesis...", n + 1, n_test);

        let (wav, duration): (Vec<f32>, Vec<f32>) = if batch {
            timer("Generating speech from text", || {
                text_to_speech.batch(&text_list, &style, total_step, speed)
            })?
        } else {
            let (w, d) = timer("Generating speech from text", || {
                text_to_speech.call(&text_list[0], &style, total_step, speed, 0.3)
            })?;
            (w, vec![d])
        };

        // Save outputs
        for i in 0..bsz {
            let fname = format!("{}_{}.wav", sanitize_filename(&text_list[i], 20), n + 1);
            let wav_slice = if batch {
                let wav_len = wav.len() / bsz;
                let actual_len = (text_to_speech.sample_rate as f32 * duration[i]) as usize;
                let wav_start = i * wav_len;
                let wav_end = wav_start + actual_len.min(wav_len);
                &wav[wav_start..wav_end]
            } else {
                // For non-batch mode, wav is a single concatenated audio
                let actual_len = (text_to_speech.sample_rate as f32 * duration[0]) as usize;
                &wav[..actual_len.min(wav.len())]
            };

            let output_path = PathBuf::from(save_dir).join(&fname);
            write_wav_file(&output_path, wav_slice, text_to_speech.sample_rate)?;
            println!("Saved: {}", output_path.display());
            play_audio_buffer(wav_slice, text_to_speech.sample_rate)?;
        }
    }

    Ok(())
}