//! End-to-end checks of the native tools. A check is skipped (with a message) when the tool is absent
//! from PATH, so the suite still runs on machines that only have the local data converters.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use omni_convert::convert::{Tools, convert_file};
use omni_convert::formats::{AUDIO_FORMATS, DOCUMENT_FORMATS, IMAGE_FORMATS, Media, by_ext};

static SEQ: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let path = env::temp_dir().join(format!(
            "omni-convert-test-{}-{label}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test directory");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn format<'a>(
    formats: &'a [omni_convert::formats::Format],
    ext: &str,
) -> &'a omni_convert::formats::Format {
    by_ext(formats, ext).expect("format in list")
}

fn command_ok(command: &mut Command) -> bool {
    command
        .stdin(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn image_conversion_runs_when_imagemagick_is_available() {
    let tools = Tools::detect();
    let Some(magick) = tools.magick.as_ref() else {
        eprintln!("SKIPPED: ImageMagick is not on PATH");
        return;
    };
    let dir = TempDir::new("image");
    let input = dir.path().join("input.png");
    assert!(command_ok(
        Command::new(magick)
            .args(["-size", "16x16", "gradient:red-blue"])
            .arg(&input)
    ));

    for ext in ["jpg", "webp", "ico"] {
        let output = dir.path().join(format!("output.{ext}"));
        convert_file(
            Media::Image,
            &input,
            &output,
            *format(IMAGE_FORMATS, ext),
            &tools,
        )
        .unwrap_or_else(|error| panic!("convert to {ext}: {error}"));
        assert!(output.is_file(), "missing {ext} output");
        assert!(
            fs::metadata(&output).unwrap().len() > 0,
            "empty {ext} output"
        );
    }
}

#[test]
fn audio_conversion_runs_when_ffmpeg_is_available() {
    let tools = Tools::detect();
    let Some(ffmpeg) = tools.ffmpeg.as_ref() else {
        eprintln!("SKIPPED: FFmpeg is not on PATH");
        return;
    };
    let dir = TempDir::new("audio");
    let input = dir.path().join("input.wav");
    assert!(command_ok(
        Command::new(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i"])
            .arg("sine=frequency=440:duration=0.2")
            .args(["-c:a", "pcm_s16le"])
            .arg(&input)
    ));

    for ext in ["mp3", "opus", "flac"] {
        let output = dir.path().join(format!("output.{ext}"));
        convert_file(
            Media::Audio,
            &input,
            &output,
            *format(AUDIO_FORMATS, ext),
            &tools,
        )
        .unwrap_or_else(|error| panic!("convert to {ext}: {error}"));
        assert!(output.is_file(), "missing {ext} output");
        assert!(
            fs::metadata(&output).unwrap().len() > 0,
            "empty {ext} output"
        );
        assert!(
            command_ok(
                Command::new(ffmpeg)
                    .args(["-hide_banner", "-loglevel", "error", "-i"])
                    .arg(&output)
                    .args(["-f", "null", "-"])
            ),
            "ffmpeg could not decode its own {ext} output"
        );
    }
}

#[test]
fn document_conversion_runs_when_pandoc_is_available() {
    let tools = Tools::detect();
    if tools.pandoc.is_none() {
        eprintln!("SKIPPED: Pandoc is not on PATH");
        return;
    }
    let dir = TempDir::new("document");
    let markdown = dir.path().join("notes.md");
    fs::write(&markdown, "# Omni Convert\n\nA **small** converter.\n").unwrap();

    let html = dir.path().join("notes.html");
    convert_file(
        Media::Text,
        &markdown,
        &html,
        *format(DOCUMENT_FORMATS, "html"),
        &tools,
    )
    .unwrap();
    let html_text = fs::read_to_string(&html).unwrap();
    assert!(html_text.contains("<h1"), "HTML output lost the heading");
    assert!(html_text.contains("Omni Convert"));

    let docx = dir.path().join("notes.docx");
    convert_file(
        Media::Text,
        &markdown,
        &docx,
        *format(DOCUMENT_FORMATS, "docx"),
        &tools,
    )
    .unwrap();
    assert!(
        fs::metadata(&docx).unwrap().len() > 1000,
        "DOCX output looks empty"
    );

    // PDF output needs a PDF engine; input comes back through Poppler when that is installed.
    if tools.pdf_engine.is_some() && tools.pdftotext.is_some() {
        let pdf = dir.path().join("notes.pdf");
        convert_file(
            Media::Text,
            &markdown,
            &pdf,
            *format(DOCUMENT_FORMATS, "pdf"),
            &tools,
        )
        .unwrap();
        let bytes = fs::read(&pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF"), "output is not a PDF");

        let text = dir.path().join("notes.txt");
        convert_file(
            Media::Text,
            &pdf,
            &text,
            *format(DOCUMENT_FORMATS, "txt"),
            &tools,
        )
        .unwrap();
        let extracted = fs::read_to_string(&text).unwrap();
        assert!(
            extracted.contains("Omni Convert"),
            "PDF text was not extracted"
        );
    }
}

#[test]
fn data_conversion_file_dispatch_works_without_external_tools() {
    let dir = TempDir::new("data");
    let json = dir.path().join("people.json");
    fs::write(
        &json,
        r#"[{"name":"Ada","age":36},{"name":"Grace","age":85}]"#,
    )
    .unwrap();
    let yaml = dir.path().join("people.yaml");
    convert_file(
        Media::Text,
        &json,
        &yaml,
        *format(omni_convert::formats::DATA_FORMATS, "yaml"),
        &Tools::detect(),
    )
    .unwrap();
    let text = fs::read_to_string(&yaml).unwrap();
    assert!(text.contains("name: Ada"));
}
