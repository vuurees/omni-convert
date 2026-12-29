# Omni Convert

A small native GTK4 GUI for converting the image, audio, and text files people actually exchange. It is a local front-end for the tools that do each job well — ImageMagick, FFmpeg, Pandoc, Typst, and Poppler — with one drag-and-drop window and a clear result line.

![Omni Convert converting a PNG to a JPEG](docs/screenshot.png)

## What it converts

| Family | Inputs | Outputs |
|---|---|---|
| **Images** | Anything ImageMagick can read: PNG, JPEG, WebP, GIF, BMP, TIFF, ICO, AVIF, HEIC, SVG, PDF, PPM, TGA and more | PNG, JPEG, WebP, GIF, BMP, TIFF, ICO, AVIF, HEIC |
| **Audio** | The first audio stream of anything FFmpeg can read: MP3, WAV, FLAC, OGG, Opus, M4A/AAC, AIFF, WMA and more | MP3, WAV, FLAC, OGG Vorbis, Opus, M4A (AAC), AAC |
| **Documents** | TXT, Markdown, HTML, DOCX, ODT, RTF, EPUB, PDF | TXT, Markdown, HTML, DOCX, ODT, RTF, EPUB, PDF |
| **Structured data** | JSON, YAML, TOML, CSV, TSV | JSON, YAML, TOML, CSV, TSV |

For text files, the window updates the output choices from the chosen file. For example, a CSV input offers JSON, YAML, CSV and TSV but not TOML; PDF input never offers PDF output.

## Behaviour worth knowing

- **Images.** Multi-frame GIF/WebP/TIFF and multi-page PDF inputs keep their pages for GIF, WebP and TIFF outputs; other targets take the first frame. JPEG/WebP quality is 90, AVIF/HEIC quality 80, PNG uses maximum compression, and ICO is emitted at 16–256 px. AVIF and HEIC need ImageMagick's AV1/HEIF delegates; if they are absent the app reports the converter error.
- **Audio.** The first audio stream is selected; metadata is copied when the container supports it. MP3 uses VBR quality 2, FLAC/WAV are lossless, OGG Vorbis quality 5, Opus 128 kbps, and M4A/AAC 192 kbps.
- **Documents.** Pandoc converts between the listed formats. PDF input is read through `pdftotext`; it extracts text only and does not preserve page layout. PDF output needs a PDF engine — Typst is preferred, and `xelatex`, `pdflatex` or `lualatex` also work.
- **Structured data.** JSON, YAML, TOML, CSV and TSV are converted inside the app; no external tool is needed. CSV/TSV output needs an object or an array of objects. TOML output needs a top-level table. For example, an array of objects can be written as JSON/YAML/CSV but not directly as TOML. The app reports these limits instead of changing the shape silently.
- **Missing tools.** The app checks `PATH` when the window opens. A missing tool disables its conversions and explains what to install; the status line at the bottom of each page shows what was found. Structured-data conversion works without any external tool.
- **Single file at a time.** There is no batch queue, OCR, speech-to-text, text-to-speech, or video output. There is no network access and nothing is uploaded.

## Requirements

- Linux with **GTK 4.10 or newer** and Rust **1.92 or newer** (the GTK bindings require it). Development headers are needed to build, not to run.
- `pkg-config` and a C compiler.
- Runtime tools, by feature:

| Tool | Used for | Arch package | Debian / Ubuntu package |
|---|---|---|---|
| ImageMagick | images | `imagemagick` | `imagemagick` |
| FFmpeg | audio | `ffmpeg` | `ffmpeg` |
| Pandoc 3+ (3.1.11+ for Typst PDF) | documents | `pandoc-cli` | `pandoc` |
| Typst (or a TeX engine) | PDF output | `typst` | install Typst separately |
| Poppler (`pdftotext`) | PDF input | `poppler` | `poppler-utils` |

Arch example:

```sh
sudo pacman -S --needed gtk4 imagemagick ffmpeg pandoc-cli typst poppler
```

Debian / Ubuntu example:

```sh
sudo apt install libgtk-4-dev build-essential pkg-config imagemagick ffmpeg pandoc poppler-utils
# Typst: install the release from https://typst.app, or `cargo install typst-cli`
```

Install the Rust toolchain with [rustup](https://rustup.rs) if your distribution packages an older compiler. The app is Linux-first; GTK4 and the conversion tools also exist on macOS and Windows, but those platforms are not tested here.

## Build and run

```sh
git clone https://github.com/vuurees/omni-convert.git
cd omni-convert
cargo build --release
./target/release/omni-convert
```

On a running desktop, drop a file onto the window or click the drop area, choose an output format, click **Convert…**, and pick a save location. The suggested name keeps the input stem and changes the extension.

## Tests

```sh
cargo test
```

The suite has ten engine unit tests plus four end-to-end checks for images, audio, documents and structured data (14 total). Image/audio/document checks need ImageMagick, FFmpeg and Pandoc respectively; when a tool is not on `PATH` that check prints `SKIPPED` and the rest of the suite still passes. PDF checks run only when both Pandoc and a PDF engine (plus `pdftotext` for the return trip) are present.

The integration suite was run here with all tools available, including Typst; the GUI was also exercised by hand through file selection, format choice, saving and a PNG → JPEG conversion.

## Code map

| File | Role |
|---|---|
| `src/main.rs` | GTK4 window, tabs, drop areas, file dialogs, background conversion |
| `src/formats.rs` | media categories, format lists, when each output is offered |
| `src/convert.rs` | tool discovery and the ImageMagick / FFmpeg / Pandoc dispatchers |
| `src/data.rs` | built-in JSON, YAML, TOML, CSV and TSV conversion |
| `tests/conversions.rs` | end-to-end checks that skip cleanly when tools are absent |

The format lists are ordinary constants in `src/formats.rs`; adding a row and a conversion arm is the intended way to extend the app.

## Credits

Built with [gtk-rs](https://gtk-rs.org). Conversion is delegated to [ImageMagick](https://imagemagick.org), [FFmpeg](https://ffmpeg.org), [Pandoc](https://pandoc.org), [Typst](https://typst.app) and [Poppler](https://poppler.freedesktop.org).
