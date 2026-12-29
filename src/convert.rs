//! Tool discovery and the conversion dispatcher.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::data;
use crate::formats::{self, Format, Media, TextFamily};

/// External tools discovered from `PATH` when the window opens.
#[derive(Clone, Debug)]
pub struct Tools {
    pub magick: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub pandoc: Option<PathBuf>,
    /// `None` means the PDF writer is unavailable, not that PDF input is unavailable.
    pub pdf_engine: Option<&'static str>,
    pub pdftotext: Option<PathBuf>,
}

impl Tools {
    pub fn detect() -> Self {
        let magick = which("magick").or_else(|| which("convert"));
        let pdf_engine = ["typst", "xelatex", "pdflatex", "lualatex"]
            .into_iter()
            .find(|engine| which(engine).is_some());
        Self {
            magick,
            ffmpeg: which("ffmpeg"),
            pandoc: which("pandoc"),
            pdf_engine,
            pdftotext: which("pdftotext"),
        }
    }

    pub fn image_ready(&self) -> bool {
        self.magick.is_some()
    }

    pub fn audio_ready(&self) -> bool {
        self.ffmpeg.is_some()
    }
}

fn which(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Which output formats the text tab offers for `path`, and why an input is refused.
pub fn text_outputs(path: &Path, tools: &Tools) -> Result<Vec<Format>, String> {
    let ext =
        formats::ext_lower(path).ok_or_else(|| "the input has no file extension".to_string())?;
    match formats::text_family(path) {
        Some(TextFamily::Data) => Ok(formats::data_output_formats(&ext)),
        Some(TextFamily::Document) => {
            if tools.pandoc.is_none() {
                return Err(
                    "Pandoc was not found on PATH — install it to convert documents.".to_string(),
                );
            }
            if ext == "pdf" && tools.pdftotext.is_none() {
                return Err(
                    "pdftotext was not found — install Poppler (poppler-utils) to read PDF text."
                        .to_string(),
                );
            }
            Ok(formats::document_output_formats(
                &ext,
                tools.pdf_engine.is_some(),
            ))
        }
        None => Err(format!(
            "Unsupported text input '.{ext}'. Use a document or a structured-data format."
        )),
    }
}

/// Convert one file. The caller has already chosen a path whose extension matches `format`.
pub fn convert_file(
    media: Media,
    input: &Path,
    output: &Path,
    format: Format,
    tools: &Tools,
) -> Result<(), String> {
    if input == output {
        return Err("input and output are the same file".to_string());
    }
    match media {
        Media::Image => convert_image(input, output, format, tools),
        Media::Audio => convert_audio(input, output, format, tools),
        Media::Text => convert_text(input, output, format, tools),
    }
}

fn convert_image(input: &Path, output: &Path, format: Format, tools: &Tools) -> Result<(), String> {
    let magick = tools.magick.as_ref().ok_or_else(|| {
        "ImageMagick was not found. Install ImageMagick and reopen the window.".to_string()
    })?;

    let input_ext = formats::ext_lower(input).unwrap_or_default();
    // A multi-frame input would otherwise write a numbered sequence for a single-frame target.
    // GIF, WebP and TIFF can carry the sequence; the other targets cannot.
    let multi_input = matches!(input_ext.as_str(), "gif" | "webp" | "pdf" | "tif" | "tiff");
    let multi_output = matches!(format.ext, "gif" | "webp" | "tiff");
    let first_frame = multi_input && !multi_output;

    let mut source = OsString::from(input.as_os_str());
    if first_frame {
        source.push("[0]");
    }

    let mut cmd = Command::new(magick);
    if input_ext == "pdf" || input_ext == "svg" {
        cmd.arg("-density").arg("150");
    }
    cmd.arg(source).arg("-auto-orient");

    match format.ext {
        "jpg" => {
            cmd.args(["-quality", "90"]);
        }
        "webp" => {
            cmd.args(["-quality", "90"]);
        }
        "avif" | "heic" => {
            cmd.args(["-quality", "80"]);
        }
        "png" => {
            cmd.args(["-define", "png:compression-level=9"]);
        }
        "ico" => {
            cmd.args(["-define", "icon:auto-resize=256,128,64,48,32,16"]);
        }
        "tiff" => {
            cmd.args(["-compress", "LZW"]);
        }
        _ => {}
    }
    cmd.arg(output);

    run_command(&mut cmd, "ImageMagick")?;
    ensure_written(output)
}

fn convert_audio(input: &Path, output: &Path, format: Format, tools: &Tools) -> Result<(), String> {
    let ffmpeg = tools
        .ffmpeg
        .as_ref()
        .ok_or_else(|| "FFmpeg was not found. Install FFmpeg and reopen the window.".to_string())?;

    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-nostdin", "-y", "-i"])
        .arg(input)
        .args(["-map", "0:a:0", "-vn", "-map_metadata", "0"]);

    match format.ext {
        "mp3" => {
            cmd.args(["-codec:a", "libmp3lame", "-q:a", "2", "-id3v2_version", "3"]);
        }
        "wav" => {
            cmd.args(["-codec:a", "pcm_s16le"]);
        }
        "flac" => {
            cmd.args(["-codec:a", "flac"]);
        }
        "ogg" => {
            cmd.args(["-codec:a", "libvorbis", "-q:a", "5"]);
        }
        "opus" => {
            cmd.args(["-codec:a", "libopus", "-b:a", "128k"]);
        }
        "m4a" => {
            cmd.args(["-codec:a", "aac", "-b:a", "192k"]);
        }
        "aac" => {
            cmd.args(["-codec:a", "aac", "-b:a", "192k", "-f", "adts"]);
        }
        other => return Err(format!("audio output '.{other}' is not implemented")),
    }

    cmd.arg(output);
    run_command(&mut cmd, "FFmpeg")?;
    ensure_written(output)
}

fn convert_text(input: &Path, output: &Path, format: Format, tools: &Tools) -> Result<(), String> {
    let input_ext =
        formats::ext_lower(input).ok_or_else(|| "the input has no file extension".to_string())?;
    let input_family = formats::text_family(input)
        .ok_or_else(|| format!("unsupported text input '.{input_ext}'"))?;
    let output_family = if formats::by_ext(formats::DATA_FORMATS, format.ext).is_some() {
        TextFamily::Data
    } else if formats::by_ext(formats::DOCUMENT_FORMATS, format.ext).is_some() {
        TextFamily::Document
    } else {
        return Err(format!("unsupported text output '.{}'", format.ext));
    };

    if input_family != output_family {
        return Err(
            "choose an output from the same text group (documents or structured data)".to_string(),
        );
    }

    match input_family {
        TextFamily::Data => data::convert_file(input, output, &input_ext, format.ext),
        TextFamily::Document => convert_document(input, output, &input_ext, format.ext, tools),
    }
}

fn convert_document(
    input: &Path,
    output: &Path,
    input_ext: &str,
    output_ext: &str,
    tools: &Tools,
) -> Result<(), String> {
    let pandoc = tools.pandoc.as_ref().ok_or_else(|| {
        "Pandoc was not found. Install Pandoc and reopen the window for document conversion."
            .to_string()
    })?;

    if input_ext == "pdf" {
        if output_ext == "pdf" {
            return Err("PDF to PDF is not a conversion; choose another output".to_string());
        }
        let pdftotext = tools.pdftotext.as_ref().ok_or_else(|| {
            "pdftotext was not found. Install Poppler (poppler-utils) to read PDF text.".to_string()
        })?;

        if output_ext == "txt" {
            let mut cmd = Command::new(pdftotext);
            cmd.args(["-layout", "-enc", "UTF-8"])
                .arg(input)
                .arg(output);
            run_command(&mut cmd, "pdftotext")?;
            return ensure_written(output);
        }

        let temp = temp_path("txt");
        let mut extract = Command::new(pdftotext);
        extract
            .args(["-layout", "-enc", "UTF-8"])
            .arg(input)
            .arg(&temp);
        let result = run_command(&mut extract, "pdftotext")
            .and_then(|()| ensure_written(&temp))
            .and_then(|()| run_pandoc(pandoc, &temp, output, output_ext, tools));
        let _ = fs::remove_file(&temp);
        return result;
    }

    run_pandoc(pandoc, input, output, output_ext, tools)
}

fn run_pandoc(
    pandoc: &Path,
    input: &Path,
    output: &Path,
    output_ext: &str,
    tools: &Tools,
) -> Result<(), String> {
    let mut cmd = Command::new(pandoc);
    cmd.arg(input).arg("-o").arg(output);

    if output_ext == "html" {
        cmd.arg("--standalone");
    }
    if output_ext == "pdf" {
        let engine = tools.pdf_engine.ok_or_else(|| {
            "PDF output needs a PDF engine. Install typst (recommended) or a TeX engine such as xelatex.".to_string()
        })?;
        cmd.arg(format!("--pdf-engine={engine}"));
        cmd.arg("--standalone");
    }
    if matches!(output_ext, "txt" | "md") {
        cmd.arg("--wrap=none");
    }

    run_command(&mut cmd, "Pandoc")?;
    ensure_written(output)
}

fn temp_path(ext: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    env::temp_dir().join(format!("omni-convert-{}-{stamp}.{ext}", std::process::id()))
}

fn ensure_written(path: &Path) -> Result<(), String> {
    if path.is_file() {
        Ok(())
    } else {
        Err(format!(
            "the converter reported success but {} was not written",
            path.display()
        ))
    }
}

fn run_command(cmd: &mut Command, program: &str) -> Result<(), String> {
    let output = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => format!("{program} was not found on PATH."),
            _ => format!("could not run {program}: {error}"),
        })?;

    if output.status.success() {
        return Ok(());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let detail = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    let detail = if detail.is_empty() {
        format!("it exited with status {}", output.status)
    } else {
        format!("…{}", tail(detail, 1600))
    };
    Err(format!("{program} failed: {detail}"))
}

fn tail(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        text.to_string()
    } else {
        text.chars().skip(count - max_chars).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(pandoc: bool, engine: bool, pdftotext: bool) -> Tools {
        Tools {
            magick: None,
            ffmpeg: None,
            pandoc: pandoc.then(|| PathBuf::from("/usr/bin/pandoc")),
            pdf_engine: engine.then_some("typst"),
            pdftotext: pdftotext.then(|| PathBuf::from("/usr/bin/pdftotext")),
        }
    }

    #[test]
    fn document_outputs_follow_the_available_engine() {
        let all = text_outputs(Path::new("notes.md"), &tools(true, true, true)).unwrap();
        assert!(all.iter().any(|format| format.ext == "pdf"));
        let no_engine = text_outputs(Path::new("notes.md"), &tools(true, false, true)).unwrap();
        assert!(no_engine.iter().all(|format| format.ext != "pdf"));
        let pdf_input = text_outputs(Path::new("paper.pdf"), &tools(true, true, true)).unwrap();
        assert!(pdf_input.iter().all(|format| format.ext != "pdf"));
    }

    #[test]
    fn missing_document_tools_are_explained() {
        assert!(text_outputs(Path::new("notes.md"), &tools(false, true, true)).is_err());
        assert!(text_outputs(Path::new("paper.pdf"), &tools(true, true, false)).is_err());
    }

    #[test]
    fn data_outputs_need_no_external_tools() {
        let json = text_outputs(Path::new("data.json"), &tools(false, false, false)).unwrap();
        assert!(json.iter().any(|format| format.ext == "toml"));
        let csv = text_outputs(Path::new("table.csv"), &tools(false, false, false)).unwrap();
        assert!(csv.iter().all(|format| format.ext != "toml"));
    }
}
