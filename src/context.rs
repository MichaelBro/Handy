use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::Sender;
use enigo::Enigo;

use crate::events::AppEvent;
use crate::managers::audio::AudioRecordingManager;
use crate::managers::history::HistoryManager;
use crate::managers::transcription::TranscriptionManager;
use crate::transcription_coordinator::TranscriptionCoordinator;
use handy_core::settings::AppSettings;

#[derive(Clone)]
pub struct HandyContext {
    pub audio_manager: Arc<AudioRecordingManager>,
    pub transcription_manager: Arc<TranscriptionManager>,
    pub history_manager: Arc<HistoryManager>,
    pub event_tx: Sender<AppEvent>,
    pub enigo: Arc<Mutex<Enigo>>,
    pub settings: Arc<Mutex<AppSettings>>,
    pub coordinator: Arc<TranscriptionCoordinator>,
}
