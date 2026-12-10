//! Export d'un canvas en PDF ou en PNG. La page prépare à part tout ce qu'il faut exporter, à la taille voulue
//! (`src/features/canvas/export/`) ; WebKit en fait ici un PDF d'une seule page (`createPDF` : texte vectoriel).
//! Pour le PNG, ce PDF est converti par `sips`, l'outil d'images de macOS : un point du PDF donne un pixel.

use std::path::Path;

/// Écrit dans `path` la zone `width` × `height` (points de la page, depuis son coin haut gauche)
#[tauri::command]
pub async fn canvas_export_image(window: tauri::WebviewWindow, path: String, png: bool, width: f64, height: f64) -> Result<(), String> {
    if !(width >= 1.0 && height >= 1.0 && width.is_finite() && height.is_finite()) {
        return Err("zone à exporter vide".into());
    }
    let pdf = capture_pdf(&window, width, height)?;
    tauri::async_runtime::spawn_blocking(move || {
        let data = pdf.recv_timeout(std::time::Duration::from_secs(60)).map_err(|_| "WebKit n'a pas rendu le canvas".to_string())??;
        if png {
            write_png(&data, Path::new(&path))
        } else {
            std::fs::write(&path, data).map_err(|e| format!("écriture impossible : {e}"))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

type Pdf = std::sync::mpsc::Receiver<Result<Vec<u8>, String>>;

/// Demande à WebKit le PDF de la zone ; le résultat arrive plus tard, sur le fil principal
#[cfg(target_os = "macos")]
fn capture_pdf(window: &tauri::WebviewWindow, width: f64, height: f64) -> Result<Pdf, String> {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::{NSData, NSError};
    use objc2_web_kit::{WKPDFConfiguration, WKWebView};

    let (sender, receiver) = std::sync::mpsc::channel();
    window
        .with_webview(move |webview| {
            let Some(mtm) = MainThreadMarker::new() else { return };
            // SAFETY : `inner` est la WKWebView de la fenêtre, et ce bloc s'exécute sur le fil principal
            unsafe {
                let view: &WKWebView = &*webview.inner().cast();
                let configuration = WKPDFConfiguration::new(mtm);
                configuration.setRect(CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width, height } });
                let done = RcBlock::new(move |data: *mut NSData, error: *mut NSError| {
                    let result = match data.as_ref() {
                        Some(data) => Ok(data.to_vec()),
                        None => Err(error.as_ref().map(|e| e.localizedDescription().to_string()).unwrap_or_else(|| "export impossible".into())),
                    };
                    let _ = sender.send(result);
                });
                view.createPDFWithConfiguration_completionHandler(Some(&configuration), &done);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(receiver)
}

#[cfg(not(target_os = "macos"))]
fn capture_pdf(_window: &tauri::WebviewWindow, _width: f64, _height: f64) -> Result<Pdf, String> {
    Err("l'export n'existe que sur macOS".into())
}

fn write_png(pdf: &[u8], target: &Path) -> Result<(), String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let source = std::env::temp_dir().join(format!("nuvora-export-{}-{nanos}.pdf", std::process::id()));
    std::fs::write(&source, pdf).map_err(|e| format!("écriture impossible : {e}"))?;
    let output = std::process::Command::new("/usr/bin/sips")
        .args(["-s", "format", "png"])
        .arg(&source)
        .arg("--out")
        .arg(target)
        .output();
    let _ = std::fs::remove_file(&source);
    match output {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!("conversion en PNG impossible : {}", String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => Err(format!("conversion en PNG impossible : {e}")),
    }
}
