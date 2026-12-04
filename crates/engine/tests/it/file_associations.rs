//! The photos Luz opens are the photos its installers say it opens: the Windows registrations name
//! exactly the extensions the import reads (`luz_engine::import::EXTENSIONS`), the macOS bundle and
//! the Linux desktop entry offer the common photo types, and the formats an extension stands for
//! really import. Raw containers Luz cannot decode are shown by their embedded preview; those have
//! their own fixtures in the engine's unit tests (`folder_import_picks_up_undecodable_raw_containers…`).

use std::path::Path;

use luz_codecs::{ChromaSubsampling, EncodeImage, EncodeMeta, Samples, TiffCompression, encode_jpeg, encode_png, encode_tiff, encode_webp_lossless};
use luz_engine::Session;
use luz_engine::import::{EXTENSIONS, is_supported};
use serde_json::json;

fn packaging(path: &str) -> String {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging").join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

/// Every extension named by the rows `<prefix>.ext<suffix>` of the installer, sorted.
fn registered(wxs: &str, prefix: &str, suffix: &str) -> Vec<String> {
    let mut found: Vec<String> = wxs
        .split(prefix)
        .skip(1)
        .filter_map(|rest| {
            let (ext, _) = rest.split_once(suffix)?;
            (!ext.is_empty() && ext.chars().all(|c| c.is_ascii_alphanumeric())).then(|| ext.to_string())
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn the_windows_installer_registers_every_extension_luz_imports_and_nothing_else() {
    let wxs = packaging("windows/luz.wxs");
    let mut expected: Vec<String> = EXTENSIONS.iter().map(|e| e.to_string()).collect();
    expected.sort();
    assert_eq!(registered(&wxs, "Software\\Classes\\.", "\\OpenWithProgids"), expected, "Open with list");
    let caps = registered(&wxs, "Software\\Luz\\Capabilities\\FileAssociations\" Name=\".", "\"");
    assert_eq!(caps, expected, "Default apps list");
}

#[test]
fn every_extension_luz_lists_is_recognised_in_any_case() {
    for ext in EXTENSIONS {
        assert!(is_supported(Path::new(&format!("DSC0001.{ext}"))), ".{ext}");
        assert!(is_supported(Path::new(&format!("DSC0001.{}", ext.to_uppercase()))), ".{}", ext.to_uppercase());
    }
    for ext in ["txt", "pdf", "xmp", "docx"] {
        assert!(!is_supported(Path::new(&format!("notes.{ext}"))), ".{ext} is not a photo");
    }
}

#[test]
fn the_macos_bundle_and_the_desktop_entry_offer_the_common_photo_types() {
    let plist = packaging("macos/Info.plist.in");
    for uti in ["public.jpeg", "public.png", "public.tiff", "public.heic", "org.webmproject.webp", "public.camera-raw-image"] {
        assert!(plist.contains(&format!("<string>{uti}</string>")), "Info.plist.in: {uti}");
    }
    let desktop = packaging("linux/dev.danielmiguelt.Luz.desktop");
    let line = desktop.lines().find_map(|l| l.strip_prefix("MimeType=")).expect("MimeType=");
    for mime in ["image/jpeg", "image/png", "image/tiff", "image/webp", "image/heic", "image/x-adobe-dng"] {
        assert!(line.split(';').any(|m| m == mime), "desktop entry: {mime}");
    }
    // The MIME package declares no type of its own: these all belong to shared-mime-info.
    assert!(!packaging("linux/dev.danielmiguelt.Luz.mime.xml").contains("<mime-type"));
}

/// A small gradient, three channels.
fn pixels() -> Vec<u8> {
    (0..48 * 32).flat_map(|i| [(i % 251) as u8, (i / 7 % 251) as u8, 120]).collect()
}

#[test]
fn every_photo_format_luz_decodes_imports_under_each_of_its_extensions() {
    let px = pixels();
    let img = EncodeImage::new(48, 32, 3, Samples::U8(&px));
    let meta = EncodeMeta::default();
    let jpeg = encode_jpeg(&img, 90, ChromaSubsampling::S444, &meta).unwrap();
    let png = encode_png(&img, &meta).unwrap();
    let tiff = encode_tiff(&img, TiffCompression::Deflate, &meta).unwrap();
    let webp = encode_webp_lossless(&img, &meta).unwrap();
    let files: [(&str, &Vec<u8>); 6] = [("a.jpg", &jpeg), ("b.JPEG", &jpeg), ("c.png", &png), ("d.tif", &tiff), ("e.TIFF", &tiff), ("f.webp", &webp)];

    let dir = std::env::temp_dir().join(format!("luz-assoc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (i, (name, bytes)) in files.iter().enumerate() {
        // Different bytes per file so none is skipped as a duplicate of another.
        let mut copy = (*bytes).clone();
        copy.extend_from_slice(&[i as u8; 4]);
        std::fs::write(dir.join(name), copy).unwrap();
    }
    let mut s = Session::new().with_fs();
    let r = s.execute("library.import", &json!({"paths": [dir.to_string_lossy()]})).unwrap();
    let count = |key: &str| r[key].as_array().map_or(0, Vec::len);
    assert_eq!(r["scanned"], 6, "{r}");
    assert_eq!(count("imported"), 6, "{r}");
    assert_eq!(count("failed"), 0, "{r}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_file_of_any_supported_extension_is_refused_without_a_crash() {
    let dir = std::env::temp_dir().join(format!("luz-assoc-junk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for ext in EXTENSIONS {
        std::fs::write(dir.join(format!("junk.{ext}")), b"this is not a photo").unwrap();
    }
    let mut s = Session::new().with_fs();
    let r = s.execute("library.import", &json!({"paths": [dir.to_string_lossy()]}));
    // Either the whole call reports the damaged files as failed or it returns an error; never a panic.
    if let Ok(r) = r {
        assert_eq!(r["imported"].as_array().map_or(0, Vec::len), 0, "{r}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
