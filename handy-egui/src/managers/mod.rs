pub mod stub_audio;
pub mod stub_model;
pub mod stub_history;

pub use stub_audio::StubAudioManager;
pub use stub_model::StubModelManager;
pub use stub_history::StubHistoryManager;

pub trait AudioManagerTrait: Send + Sync {
    fn get_microphones(&self) -> Vec<MicDevice>;
    fn get_output_devices(&self) -> Vec<String>;
    fn play_test_sound(&self);
    // Returns 16 mock levels for waveform display
    fn current_levels(&self) -> Vec<f32>;
}

pub trait ModelManagerTrait: Send + Sync {
    fn get_models(&self) -> Vec<ModelInfo>;
    fn is_model_loaded(&self) -> bool;
    fn select_model(&self, id: &str);
    fn delete_model(&self, id: &str);
    // Blocking call, called from spawn_thread.
    // The progress callback returns a boolean: true to continue downloading, false to cancel/abort.
    fn download_model(&self, id: &str, progress: Box<dyn Fn(f32) -> bool + Send>) -> Result<(), String>;
    fn unload_model(&self);
}

pub trait HistoryManagerTrait: Send + Sync {
    fn get_entries(&self) -> Vec<HistoryEntry>;
    fn delete_entry(&self, id: u64);
}

#[derive(Clone, Debug)]
pub struct MicDevice {
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub size_gb: f32,
    pub description: String,
    pub is_downloaded: bool,
    pub is_recommended: bool,
}

#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub id: u64,
    pub transcription: String,
    pub timestamp: std::time::SystemTime,
}
