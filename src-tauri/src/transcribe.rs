//! Transcription des notes vocales (étape 7, porté de `Transcriber` en Swift) : framework Speech de macOS,
//! uniquement sur le Mac (`requiresOnDeviceRecognition`), jamais envoyée à un serveur.
//!
//! Appelé sur un fil d'arrière-plan (`spawn_blocking`) : la reconnaissance rend son résultat sur sa propre file
//! (`NSOperationQueue`), que ce fil attend.
//!
//! Les textes des autorisations (`NSSpeechRecognitionUsageDescription`) sont dans `src-tauri/Info.plist`, que Tauri
//! intègre aussi au binaire de `tauri dev`. Hors macOS, `transcribe` répond que la reconnaissance est indisponible.

use std::path::Path;
#[cfg(target_os = "macos")]
use std::sync::mpsc;
#[cfg(target_os = "macos")]
use std::sync::Mutex;
#[cfg(target_os = "macos")]
use std::time::Duration;

#[cfg(target_os = "macos")]
use block2::RcBlock;
#[cfg(target_os = "macos")]
use objc2::AnyThread;
#[cfg(target_os = "macos")]
use objc2_foundation::{NSError, NSLocale, NSOperationQueue, NSString, NSURL};
#[cfg(target_os = "macos")]
use objc2_speech::{
    SFSpeechRecognitionResult, SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus, SFSpeechURLRecognitionRequest,
};

/// Pourquoi la transcription n'a pas abouti (la page affiche le message correspondant)
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub enum TranscriptionError {
    /// Reconnaissance vocale refusée dans Réglages Système
    Denied,
    /// Pas de reconnaissance pour cette langue, ou indisponible pour le moment
    Unavailable,
    /// La langue n'est pas téléchargée pour fonctionner sur le Mac (dictée)
    OnDeviceUnsupported,
    /// Aucune parole reconnue
    Empty,
    /// Autre erreur de macOS
    Failed(String),
}

impl TranscriptionError {
    /// Code envoyé à la page : `denied`, `unavailable`, `onDeviceUnsupported`, `empty`, sinon le message de macOS
    pub fn code(&self) -> String {
        match self {
            Self::Denied => "denied".into(),
            Self::Unavailable => "unavailable".into(),
            Self::OnDeviceUnsupported => "onDeviceUnsupported".into(),
            Self::Empty => "empty".into(),
            Self::Failed(message) => message.clone(),
        }
    }
}

/// Le temps de répondre à la demande d'autorisation de macOS
#[cfg(target_os = "macos")]
const AUTHORIZATION_WAIT: Duration = Duration::from_secs(300);
/// Au-delà, la transcription est abandonnée (une note d'une heure se transcrit en quelques minutes)
#[cfg(target_os = "macos")]
const RECOGNITION_WAIT: Duration = Duration::from_secs(30 * 60);

#[cfg(target_os = "macos")]
fn authorize() -> bool {
    let status = unsafe { SFSpeechRecognizer::authorizationStatus() };
    if status == SFSpeechRecognizerAuthorizationStatus::Authorized {
        return true;
    }
    if status != SFSpeechRecognizerAuthorizationStatus::NotDetermined {
        return false;
    }
    let (sender, receiver) = mpsc::channel();
    let sender = Mutex::new(Some(sender));
    let handler = RcBlock::new(move |status: SFSpeechRecognizerAuthorizationStatus| {
        if let Some(sender) = sender.lock().ok().and_then(|mut s| s.take()) {
            let _ = sender.send(status == SFSpeechRecognizerAuthorizationStatus::Authorized);
        }
    });
    unsafe { SFSpeechRecognizer::requestAuthorization(&handler) };
    receiver.recv_timeout(AUTHORIZATION_WAIT).unwrap_or(false)
}

/// Transcrit un fichier audio. `locale` : identifiant comme `fr-FR`, ou `None` pour la langue de macOS.
#[cfg(target_os = "macos")]
pub fn transcribe(path: &Path, locale: Option<&str>) -> Result<String, TranscriptionError> {
    if !authorize() {
        return Err(TranscriptionError::Denied);
    }
    let recognizer = match locale {
        Some(id) => {
            let locale = NSLocale::localeWithLocaleIdentifier(&NSString::from_str(id));
            unsafe { SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale) }
        }
        None => unsafe { SFSpeechRecognizer::init(SFSpeechRecognizer::alloc()) },
    };
    let recognizer = recognizer.ok_or(TranscriptionError::Unavailable)?;
    if !unsafe { recognizer.isAvailable() } {
        return Err(TranscriptionError::Unavailable);
    }
    if !unsafe { recognizer.supportsOnDeviceRecognition() } {
        return Err(TranscriptionError::OnDeviceUnsupported);
    }
    // Les résultats arrivent sur cette file, pas sur celle de la fenêtre
    let queue = NSOperationQueue::new();
    unsafe { recognizer.setQueue(&queue) };

    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let request = unsafe { SFSpeechURLRecognitionRequest::initWithURL(SFSpeechURLRecognitionRequest::alloc(), &url) };
    unsafe {
        request.setRequiresOnDeviceRecognition(true);
        request.setShouldReportPartialResults(false);
        request.setAddsPunctuation(true);
    }

    // La reconnaissance peut rappeler plusieurs fois : seule la première réponse compte
    let (sender, receiver) = mpsc::channel::<Result<String, TranscriptionError>>();
    let sender = Mutex::new(Some(sender));
    let handler = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
        let outcome = if let Some(result) = unsafe { result.as_ref() } {
            if !unsafe { result.isFinal() } {
                return;
            }
            Ok(unsafe { result.bestTranscription().formattedString() }.to_string())
        } else if let Some(error) = unsafe { error.as_ref() } {
            Err(TranscriptionError::Failed(error.localizedDescription().to_string()))
        } else {
            return;
        };
        if let Some(sender) = sender.lock().ok().and_then(|mut s| s.take()) {
            let _ = sender.send(outcome);
        }
    });
    let task = unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &handler) };
    let outcome = receiver.recv_timeout(RECOGNITION_WAIT);
    if outcome.is_err() {
        unsafe { task.cancel() };
    }
    let text = outcome.map_err(|_| TranscriptionError::Failed("délai dépassé".into()))??;
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(TranscriptionError::Empty);
    }
    Ok(text)
}

/// Hors macOS : pas de reconnaissance vocale
#[cfg(not(target_os = "macos"))]
pub fn transcribe(_path: &Path, _locale: Option<&str>) -> Result<String, TranscriptionError> {
    Err(TranscriptionError::Unavailable)
}
