//! Media categories and the format lists the GUI offers.

use std::path::Path;

/// The three conversion families.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    Image,
    Audio,
    Text,
}

/// How a text input is handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFamily {
    /// Documents such as Markdown, HTML, DOCX and PDF.
    Document,
    /// Structured data such as JSON, YAML, TOML, CSV and TSV.
    Data,
}

/// One output choice. `ext` is used for the save-dialog suggestion and for dispatch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub label: &'static str,
    pub ext: &'static str,
}

pub const IMAGE_FORMATS: &[Format] = &[
    Format {
        label: "PNG",
        ext: "png",
    },
    Format {
        label: "JPEG",
        ext: "jpg",
    },
    Format {
        label: "WebP",
        ext: "webp",
    },
    Format {
        label: "GIF",
        ext: "gif",
    },
    Format {
        label: "BMP",
        ext: "bmp",
    },
    Format {
        label: "TIFF",
        ext: "tiff",
    },
    Format {
        label: "ICO",
        ext: "ico",
    },
    Format {
        label: "AVIF",
        ext: "avif",
    },
    Format {
        label: "HEIC",
        ext: "heic",
    },
];

pub const AUDIO_FORMATS: &[Format] = &[
    Format {
        label: "MP3",
        ext: "mp3",
    },
    Format {
        label: "WAV",
        ext: "wav",
    },
    Format {
        label: "FLAC",
        ext: "flac",
    },
    Format {
        label: "OGG Vorbis",
        ext: "ogg",
    },
    Format {
        label: "Opus",
        ext: "opus",
    },
    Format {
        label: "M4A (AAC)",
        ext: "m4a",
    },
    Format {
        label: "AAC",
        ext: "aac",
    },
];

pub const DOCUMENT_FORMATS: &[Format] = &[
    Format {
        label: "Plain text (TXT)",
        ext: "txt",
    },
    Format {
        label: "Markdown (MD)",
        ext: "md",
    },
    Format {
        label: "HTML",
        ext: "html",
    },
    Format {
        label: "Word (DOCX)",
        ext: "docx",
    },
    Format {
        label: "OpenDocument (ODT)",
        ext: "odt",
    },
    Format {
        label: "Rich Text (RTF)",
        ext: "rtf",
    },
    Format {
        label: "EPUB",
        ext: "epub",
    },
    Format {
        label: "PDF",
        ext: "pdf",
    },
];

pub const DATA_FORMATS: &[Format] = &[
    Format {
        label: "JSON",
        ext: "json",
    },
    Format {
        label: "YAML",
        ext: "yaml",
    },
    Format {
        label: "TOML",
        ext: "toml",
    },
    Format {
        label: "CSV",
        ext: "csv",
    },
    Format {
        label: "TSV",
        ext: "tsv",
    },
];

const IMAGE_INPUTS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "ico", "avif", "heic", "heif",
    "svg", "pdf", "ppm", "pgm", "pbm", "pnm", "tga", "qoi", "exr", "hdr", "jp2", "jxl",
];

const AUDIO_INPUTS: &[&str] = &[
    "mp3", "wav", "wave", "flac", "ogg", "oga", "opus", "m4a", "aac", "aiff", "aif", "aifc", "wma",
    "mka", "ape", "mp4", "m4b", "mov", "mkv", "webm", "3gp", "amr",
];

const DOCUMENT_INPUTS: &[&str] = &[
    "txt", "md", "markdown", "html", "htm", "docx", "odt", "rtf", "epub", "pdf",
];

const DATA_INPUTS: &[&str] = &["json", "yaml", "yml", "toml", "csv", "tsv"];

/// Lower-cased extension without the dot, if there is one.
pub fn ext_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
}

/// Which text pipeline a file belongs to. `None` means the extension is not recognised.
pub fn text_family(path: &Path) -> Option<TextFamily> {
    let ext = ext_lower(path)?;
    if DOCUMENT_INPUTS.contains(&ext.as_str()) {
        Some(TextFamily::Document)
    } else if DATA_INPUTS.contains(&ext.as_str()) {
        Some(TextFamily::Data)
    } else {
        None
    }
}

/// Output choices for a document input. PDF output is offered only when a PDF engine exists, and
/// PDF input never offers PDF output because `pdftotext` cannot preserve a page layout.
pub fn document_output_formats(input_ext: &str, pdf_enabled: bool) -> Vec<Format> {
    DOCUMENT_FORMATS
        .iter()
        .copied()
        .filter(|format| format.ext != "pdf" || (pdf_enabled && input_ext != "pdf"))
        .collect()
}

/// Output choices for a structured-data input. TOML cannot represent a top-level array, so CSV/TSV
/// inputs do not offer it; TOML inputs do not offer CSV/TSV because their root is a table.
pub fn data_output_formats(input_ext: &str) -> Vec<Format> {
    DATA_FORMATS
        .iter()
        .copied()
        .filter(|format| match input_ext {
            "csv" | "tsv" => format.ext != "toml",
            "toml" => format.ext != "csv" && format.ext != "tsv",
            _ => true,
        })
        .collect()
}

/// All text extensions accepted by the text tab, for the file chooser's filter.
pub fn text_input_suffixes() -> Vec<&'static str> {
    let mut suffixes = DOCUMENT_INPUTS.to_vec();
    suffixes.extend_from_slice(DATA_INPUTS);
    suffixes
}

/// Image extensions accepted by the image tab.
pub fn image_input_suffixes() -> &'static [&'static str] {
    IMAGE_INPUTS
}

/// Audio and audio-container extensions accepted by the audio tab.
pub fn audio_input_suffixes() -> &'static [&'static str] {
    AUDIO_INPUTS
}

/// Find a format by extension in a list.
pub fn by_ext<'a>(formats: &'a [Format], ext: &str) -> Option<&'a Format> {
    formats.iter().find(|format| format.ext == ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_families_are_separated() {
        assert_eq!(
            text_family(Path::new("notes.md")),
            Some(TextFamily::Document)
        );
        assert_eq!(text_family(Path::new("data.YML")), Some(TextFamily::Data));
        assert_eq!(text_family(Path::new("archive.zip")), None);
    }

    #[test]
    fn pdf_rules_are_respected() {
        let from_pdf = document_output_formats("pdf", true);
        assert!(from_pdf.iter().all(|format| format.ext != "pdf"));
        let no_engine = document_output_formats("md", false);
        assert!(no_engine.iter().all(|format| format.ext != "pdf"));
        let with_engine = document_output_formats("md", true);
        assert!(with_engine.iter().any(|format| format.ext == "pdf"));
    }

    #[test]
    fn data_rules_match_the_limits() {
        let from_csv = data_output_formats("csv");
        assert!(from_csv.iter().all(|format| format.ext != "toml"));
        let from_toml = data_output_formats("toml");
        assert!(
            from_toml
                .iter()
                .all(|format| format.ext != "csv" && format.ext != "tsv")
        );
        let from_json = data_output_formats("json");
        assert!(from_json.iter().any(|format| format.ext == "toml"));
    }
}
