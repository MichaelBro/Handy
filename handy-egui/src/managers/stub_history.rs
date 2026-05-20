use super::{HistoryEntry, HistoryManagerTrait};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

#[derive(Clone)]
pub struct StubHistoryManager {
    entries: Arc<Mutex<Vec<HistoryEntry>>>,
}

impl Default for StubHistoryManager {
    fn default() -> Self {
        Self::new()
    }
}

impl StubHistoryManager {
    pub fn new() -> Self {
        let now = SystemTime::now();
        Self {
            entries: Arc::new(Mutex::new(vec![
                HistoryEntry {
                    id: 1,
                    transcription: "Hey Bob, let's reschedule our synchronisation meeting to next Tuesday at 2pm if that works for you.".to_string(),
                    timestamp: now - Duration::from_secs(60 * 3), // 3 mins ago
                },
                HistoryEntry {
                    id: 2,
                    transcription: "Remember to purchase organic milk, whole grain bread, and some green apples from the supermarket tonight.".to_string(),
                    timestamp: now - Duration::from_secs(60 * 25), // 25 mins ago
                },
                HistoryEntry {
                    id: 3,
                    transcription: "How do I implement custom voice activity detection using the Silero VAD v4 model in a Rust environment?".to_string(),
                    timestamp: now - Duration::from_secs(3600 * 2), // 2 hours ago
                },
                HistoryEntry {
                    id: 4,
                    transcription: "To fix the layout bugs on Windows, let's make sure logical sizes are correctly calculated when scale factors like one hundred and fifty percent are applied.".to_string(),
                    timestamp: now - Duration::from_secs(3600 * 5), // 5 hours ago
                },
                HistoryEntry {
                    id: 5,
                    transcription: "Draft reply: Thank you for your inquiry, we are currently reviewing the pull request and will get back to you shortly.".to_string(),
                    timestamp: now - Duration::from_secs(3600 * 24), // 1 day ago
                },
                HistoryEntry {
                    id: 6,
                    transcription: "I should look into the performance characteristics of different Whisper models, specifically comparing Small and Medium variants.".to_string(),
                    timestamp: now - Duration::from_secs(3600 * 24 * 2), // 2 days ago
                },
                HistoryEntry {
                    id: 7,
                    transcription: "Meeting minutes: We decided to defer the rodio audio playback implementation in the history pane until phase five.".to_string(),
                    timestamp: now - Duration::from_secs(3600 * 24 * 3), // 3 days ago
                },
            ])),
        }
    }
}

impl HistoryManagerTrait for StubHistoryManager {
    fn get_entries(&self) -> Vec<HistoryEntry> {
        self.entries.lock().unwrap().clone()
    }

    fn delete_entry(&self, id: u64) {
        let mut entries = self.entries.lock().unwrap();
        entries.retain(|e| e.id != id);
        tracing::info!("StubHistoryManager: Deleted history entry ID {}", id);
    }
}
