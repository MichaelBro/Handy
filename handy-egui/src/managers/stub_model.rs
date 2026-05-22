use super::{ModelInfo, ModelManagerTrait};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone)]
pub struct StubModelManager {
    models: Arc<Mutex<Vec<ModelInfo>>>,
    loaded_model: Arc<Mutex<Option<String>>>,
}

impl Default for StubModelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl StubModelManager {
    pub fn new() -> Self {
        Self {
            models: Arc::new(Mutex::new(vec![
                ModelInfo {
                    id: "tiny".to_string(),
                    name: "Whisper Tiny".to_string(),
                    size_gb: 0.075,
                    description: "Fastest, lowest accuracy, minimal memory footprint (~75 MB)".to_string(),
                    is_downloaded: true,
                    is_recommended: false,
                },
                ModelInfo {
                    id: "base".to_string(),
                    name: "Whisper Base".to_string(),
                    size_gb: 0.14,
                    description: "Fast and lightweight, recommended for basic speech (~140 MB)".to_string(),
                    is_downloaded: true,
                    is_recommended: true,
                },
                ModelInfo {
                    id: "small".to_string(),
                    name: "Whisper Small".to_string(),
                    size_gb: 0.46,
                    description: "Balanced speed and accuracy, standard choice (~460 MB)".to_string(),
                    is_downloaded: false,
                    is_recommended: false,
                },
                ModelInfo {
                    id: "medium".to_string(),
                    name: "Whisper Medium".to_string(),
                    size_gb: 1.5,
                    description: "High accuracy, moderate resource usage (~1.5 GB)".to_string(),
                    is_downloaded: false,
                    is_recommended: false,
                },
                ModelInfo {
                    id: "large-v3".to_string(),
                    name: "Whisper Large-v3".to_string(),
                    size_gb: 2.9,
                    description: "Maximum accuracy, supports translation, heavy (~2.9 GB)".to_string(),
                    is_downloaded: false,
                    is_recommended: false,
                },
            ])),
            loaded_model: Arc::new(Mutex::new(Some("base".to_string()))),
        }
    }
}

impl ModelManagerTrait for StubModelManager {
    fn get_models(&self) -> Vec<ModelInfo> {
        self.models.lock().unwrap().clone()
    }

    fn is_model_loaded(&self) -> bool {
        self.loaded_model.lock().unwrap().is_some()
    }

    fn select_model(&self, id: &str) {
        let mut loaded = self.loaded_model.lock().unwrap();
        *loaded = Some(id.to_string());
        tracing::info!("StubModelManager: Loaded model '{}'", id);
    }

    fn delete_model(&self, id: &str) {
        let mut models = self.models.lock().unwrap();
        if let Some(m) = models.iter_mut().find(|m| m.id == id) {
            m.is_downloaded = false;
        }
        let mut loaded = self.loaded_model.lock().unwrap();
        if Some(id.to_string()) == *loaded {
            *loaded = None;
        }
        tracing::info!("StubModelManager: Deleted model '{}'", id);
    }

    fn download_model(&self, id: &str, progress: Box<dyn Fn(f32) -> bool + Send>) -> Result<(), String> {
        tracing::info!("StubModelManager: Starting simulated download for model '{}'", id);
        
        // Check if model ID exists
        let exists = {
            let models = self.models.lock().unwrap();
            models.iter().any(|m| m.id == id)
        };
        if !exists {
            return Err(format!("Model '{}' not found", id));
        }

        // Simulate 4-second download (40 steps, 100ms each)
        for i in 1..=40 {
            let p = i as f32 / 40.0;
            if !progress(p) {
                tracing::info!("StubModelManager: Download cancelled/aborted early for model '{}'", id);
                return Err("Cancelled".to_string());
            }
            thread::sleep(Duration::from_millis(100));
        }

        // Mark model as downloaded
        {
            let mut models = self.models.lock().unwrap();
            if let Some(m) = models.iter_mut().find(|m| m.id == id) {
                m.is_downloaded = true;
            }
        }

        tracing::info!("StubModelManager: Finished simulated download for model '{}'", id);
        Ok(())
    }

    fn unload_model(&self) {
        let mut loaded = self.loaded_model.lock().unwrap();
        *loaded = None;
        tracing::info!("StubModelManager: Unloaded model");
    }
}
