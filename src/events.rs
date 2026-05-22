#[derive(Debug, Clone, serde::Serialize)]
pub struct RecordingErrorEvent {
    pub error_type: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    TranscriptionComplete(String),
    RecordingError(RecordingErrorEvent),
    PasteError,
    DownloadProgress { model_id: String, progress: f32 },
    SetTrayState(crate::tray::TrayState),
    SetOverlayState(crate::overlay::OverlayState),
    UpdateLevels(Vec<f32>),
    CancelOperation,
    HistoryUpdate(crate::managers::history::HistoryUpdatePayload),
    ModelStateChanged,
    ModelStateEvent(crate::managers::transcription::ModelStateEvent),
}
