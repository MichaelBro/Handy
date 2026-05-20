use super::{AudioManagerTrait, MicDevice};
use std::time::SystemTime;

pub struct StubAudioManager {
    mics: Vec<MicDevice>,
    outputs: Vec<String>,
}

impl Default for StubAudioManager {
    fn default() -> Self {
        Self::new()
    }
}

impl StubAudioManager {
    pub fn new() -> Self {
        Self {
            mics: vec![
                MicDevice { name: "System Default Microphone".to_string() },
                MicDevice { name: "Built-in Microphone (Realtek)".to_string() },
                MicDevice { name: "Yeti Stereo Microphone".to_string() },
                MicDevice { name: "Virtual Cable (VB-Audio)".to_string() },
            ],
            outputs: vec![
                "System Default Speaker".to_string(),
                "Speakers (Realtek Audio)".to_string(),
                "Headphones (Yeti Stereo Microphone)".to_string(),
            ],
        }
    }
}

impl AudioManagerTrait for StubAudioManager {
    fn get_microphones(&self) -> Vec<MicDevice> {
        self.mics.clone()
    }

    fn get_output_devices(&self) -> Vec<String> {
        self.outputs.clone()
    }

    fn play_test_sound(&self) {
        tracing::info!("StubAudioManager: Playing mock test sound");
    }

    fn current_levels(&self) -> Vec<f32> {
        // Return 16 levels that animate dynamically based on system time
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        
        (0..16)
            .map(|i| {
                // Combine sine waves with different frequencies for a natural look
                let t = (now as f32) / 200.0;
                ((t + (i as f32) * 0.7).sin() * 0.4 
                    + (t * 2.3 + (i as f32) * 1.5).cos() * 0.2 
                    + 0.5)
                    .clamp(0.0, 1.0)
            })
            .collect()
    }
}
