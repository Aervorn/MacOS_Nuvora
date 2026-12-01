//! Fichiers importés dans un canvas (étape 6a), sur des dossiers temporaires.

use std::fs;

use nuvora_core::{CanvasDocument, CanvasEdit, ItemKind};
use nuvora_storage::media::{self, image_size, import_data, import_files, import_recording, pdf_page_count};

/// PNG minimal : signature et en-tête IHDR (assez pour lire sa taille)
fn tiny_png(width: u32, height: u32) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend(13u32.to_be_bytes());
    png.extend(b"IHDR");
    png.extend(width.to_be_bytes());
    png.extend(height.to_be_bytes());
    png.extend([8, 6, 0, 0, 0]);
    png.extend([0; 4]); // CRC (non vérifié)
    png
}

/// JPEG minimal avec une orientation EXIF (6 : photo prise en portrait, à tourner d'un quart de tour)
fn tiny_jpeg(width: u16, height: u16, orientation: u16) -> Vec<u8> {
    let mut tiff = b"II*\0".to_vec();
    tiff.extend(8u32.to_le_bytes());
    tiff.extend(1u16.to_le_bytes()); // une entrée
    tiff.extend(0x0112u16.to_le_bytes()); // Orientation
    tiff.extend(3u16.to_le_bytes()); // SHORT
    tiff.extend(1u32.to_le_bytes());
    tiff.extend(orientation.to_le_bytes());
    tiff.extend([0, 0]);
    tiff.extend(0u32.to_le_bytes()); // pas d'IFD suivant
    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend(tiff);

    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
    jpeg.extend(((app1.len() + 2) as u16).to_be_bytes());
    jpeg.extend(app1);
    // SOF0 : précision, hauteur, largeur, une composante
    jpeg.extend([0xFF, 0xC0, 0x00, 0x0B, 0x08]);
    jpeg.extend(height.to_be_bytes());
    jpeg.extend(width.to_be_bytes());
    jpeg.extend([0x01, 0x01, 0x11, 0x00]);
    jpeg.extend([0xFF, 0xD9]);
    jpeg
}

/// PDF minimal de `pages` pages, avec sa table des objets
fn tiny_pdf(pages: usize) -> Vec<u8> {
    let kids: Vec<String> = (0..pages).map(|i| format!("{} 0 R", i + 3)).collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{}] /Count {pages} >>", kids.join(" ")),
    ];
    for _ in 0..pages {
        objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".into());
    }
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", i + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for offset in offsets {
        pdf.extend(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    pdf
}

#[test]
fn imported_files_are_copied_and_described() {
    let elsewhere = tempfile::tempdir().unwrap();
    let canvas = tempfile::tempdir().unwrap();
    let assets = canvas.path().join("assets");
    let photo = elsewhere.path().join("Vacances.PNG");
    let doc = elsewhere.path().join("Devis.pdf");
    let film = elsewhere.path().join("film.mov");
    let folder = elsewhere.path().join("Dossier");
    fs::write(&photo, tiny_png(1200, 800)).unwrap();
    fs::write(&doc, tiny_pdf(3)).unwrap();
    fs::write(&film, b"video").unwrap();
    fs::create_dir(&folder).unwrap();
    let missing = elsewhere.path().join("disparu.txt");

    let (files, failed) = import_files(&assets, &[photo.clone(), folder, doc, film, missing]);
    assert_eq!(files.len(), 3);
    assert_eq!(failed.len(), 1);
    assert!(photo.exists(), "l'original reste où il est");

    let image = &files[0];
    assert_eq!(image.kind, ItemKind::Image);
    assert!(image.asset.ends_with(".png") && image.asset.len() == 40, "{}", image.asset);
    assert_eq!(image.original_name.as_deref(), Some("Vacances.PNG"));
    assert_eq!((image.media.pixel_width, image.media.pixel_height), (Some(1200.0), Some(800.0)));
    assert_eq!(fs::read(assets.join(&image.asset)).unwrap(), tiny_png(1200, 800));
    // 360 de large pour 1 200 pixels, proportions gardées
    let size = image.card_size();
    assert_eq!((size.width, size.height), (360.0, 240.0));

    assert_eq!(files[1].kind, ItemKind::Document);
    assert_eq!(files[1].media.page_count, Some(3));
    assert_eq!(files[2].kind, ItemKind::Video);
    assert_eq!(files[2].media.file_size, Some(5));
    // Pas de fichier temporaire oublié
    assert_eq!(fs::read_dir(&assets).unwrap().count(), 3);
}

#[test]
fn a_portrait_photo_is_taller_than_wide() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("photo.jpg");
    fs::write(&path, tiny_jpeg(4032, 3024, 6)).unwrap();
    assert_eq!(image_size(&path), Some((3024.0, 4032.0)));
    fs::write(&path, tiny_jpeg(4032, 3024, 1)).unwrap();
    assert_eq!(image_size(&path), Some((4032.0, 3024.0)));
    assert_eq!(pdf_page_count(&path), None);
}

#[test]
fn pasted_data_keeps_its_name_only_when_it_means_something() {
    let dir = tempfile::tempdir().unwrap();
    let pasted = import_data(dir.path(), "image.png", &tiny_png(10, 20)).unwrap();
    assert_eq!(pasted.original_name, None);
    assert_eq!(pasted.kind, ItemKind::Image);
    let named = import_data(dir.path(), "Plan cuisine.pdf", &tiny_pdf(1)).unwrap();
    assert_eq!(named.original_name.as_deref(), Some("Plan cuisine.pdf"));
    assert_eq!(named.media.page_count, Some(1));
    // Sans extension (ou avec une extension étrange) : « .bin », comme en Swift
    assert!(import_data(dir.path(), "notes", b"x").unwrap().asset.ends_with(".bin"));
    assert!(import_data(dir.path(), "a.p/n?g", b"x").unwrap().asset.ends_with(".bin"));
}

#[test]
fn imported_files_land_in_the_container_under_them_and_video_takes_its_shape() {
    let dir = tempfile::tempdir().unwrap();
    let mut doc = CanvasDocument::default();
    doc.apply(&CanvasEdit::AddContainer { frame: nuvora_core::Rect::new(0.0, 0.0, 600.0, 400.0), title: "Photos".into() });
    let container = doc.items[0].id;

    fs::write(dir.path().join("a.png"), tiny_png(100, 100)).unwrap();
    fs::write(dir.path().join("b.mp4"), b"v").unwrap();
    let (files, _) = import_files(&dir.path().join("assets"), &[dir.path().join("a.png"), dir.path().join("b.mp4")]);
    let positions = media::import_positions(200.0, 200.0, files.len());
    assert_eq!(positions, [(200.0, 200.0), (228.0, 228.0)]);
    let created: Vec<_> =
        files.iter().zip(positions).map(|(f, (x, y))| doc.apply(&f.edit(x, y)).created_item.unwrap()).collect();

    let image = doc.item(created[0]).unwrap();
    assert_eq!(image.parent_id, Some(container));
    assert_eq!((image.frame.width, image.frame.height), (100.0, 100.0)); // petite image : pas agrandie
    assert_eq!(image.media.as_ref().unwrap().file_size, Some(tiny_png(100, 100).len() as i64));

    // La page a lu la vidéo : 1 920 × 1 080, 12 s ; la carte garde sa largeur et prend les proportions
    let video = created[1];
    let outcome = doc.apply(&CanvasEdit::SetMedia { id: video, duration: Some(12.0), pixel_width: Some(1080.0), pixel_height: Some(1920.0) });
    assert!(outcome.changed);
    let item = doc.item(video).unwrap();
    assert_eq!(item.media.as_ref().unwrap().duration, Some(12.0));
    // (comme en Swift : 360 × 360 / 203, la taille d'affichage étant arrondie)
    assert_eq!((item.frame.width, item.frame.height), (360.0, 638.0));
    assert!(CanvasEdit::SetMedia { id: video, duration: None, pixel_width: None, pixel_height: None }.is_silent());

    // Renommer un fichier change son nom d'origine, pas son texte
    doc.apply(&CanvasEdit::Rename { id: created[0], name: "Façade".into() });
    assert_eq!(doc.item(created[0]).unwrap().original_name.as_deref(), Some("Façade"));
    doc.apply(&CanvasEdit::Rename { id: container, name: "Album".into() });
    assert_eq!(doc.item(container).unwrap().text, "Album");
}

#[test]
fn names_from_headers_are_decoded() {
    assert_eq!(media::percent_decode("Fa%C3%A7ade%20nord.jpg"), "Façade nord.jpg");
    assert_eq!(media::percent_decode("100%25"), "100%");
    assert_eq!(media::percent_decode("50%"), "50%");
    assert_eq!(media::percent_decode("%zz"), "%zz");
}

#[test]
fn a_macos_icon_is_square_at_its_largest_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("App.icns");
    let mut icns = b"icns".to_vec();
    let entries: [(&[u8; 4], usize); 3] = [(b"ic07", 20), (b"ic09", 30), (b"TOC ", 12)];
    let total = 8 + entries.iter().map(|(_, l)| l).sum::<usize>();
    icns.extend((total as u32).to_be_bytes());
    for (kind, length) in entries {
        icns.extend(kind);
        icns.extend((length as u32).to_be_bytes());
        icns.extend(vec![0; length - 8]);
    }
    fs::write(&path, &icns).unwrap();
    assert_eq!(image_size(&path), Some((512.0, 512.0)));
    let (files, _) = import_files(&dir.path().join("assets"), &[path]);
    assert_eq!((files[0].kind, files[0].card_size().width, files[0].card_size().height), (ItemKind::Image, 360.0, 360.0));
}

#[test]
fn a_recording_becomes_a_voice_note_with_its_duration() {
    let dir = tempfile::tempdir().unwrap();
    let file = import_recording(dir.path(), b"\0\0\0\x18ftypM4A ", 12.5).unwrap();
    assert!(file.asset.ends_with(".m4a"));
    assert_eq!(file.kind, ItemKind::Voice);
    assert_eq!(file.original_name, None);
    assert_eq!(file.media.duration, Some(12.5));
    assert_eq!(file.card_size().width, 300.0);
    assert!(dir.path().join(&file.asset).exists());
    assert!(import_recording(dir.path(), b"", 3.0).is_err());

    // Posée sur le canvas, puis complétée par la page (forme d'onde) et par macOS (transcription)
    let mut doc = CanvasDocument::default();
    let id = doc.apply(&file.edit(0.0, 0.0)).created_item.unwrap();
    let samples: Vec<f32> = (0..8000).map(|i| ((i as f32) / 100.0).sin() * (i as f32 / 8000.0)).collect();
    let waveform = CanvasEdit::SetWaveform { id, samples };
    assert!(waveform.is_silent());
    doc.apply(&waveform);
    let bars = doc.item(id).unwrap().waveform.clone().unwrap();
    assert_eq!(bars.len(), 64);
    assert!(bars.iter().all(|b| (0.06..=1.0).contains(b)));
    assert!(bars[60] > bars[3]);

    doc.apply(&CanvasEdit::SetTranscript { id, transcript: "  Bonjour Nuvora. ".into() });
    assert_eq!(doc.item(id).unwrap().transcript.as_deref(), Some("Bonjour Nuvora."));
    // Une forme d'onde ou une transcription ne va qu'à une note vocale
    let note = doc.apply(&CanvasEdit::AddNote { frame: nuvora_core::Rect::new(500.0, 0.0, 200.0, 100.0), text: "x".into() });
    let note = note.created_item.unwrap();
    assert!(!doc.apply(&CanvasEdit::SetTranscript { id: note, transcript: "non".into() }).changed);
}
