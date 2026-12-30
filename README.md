# Omni Convert

A small native desktop converter for images, audio and text, written in [Blood](https://github.com/anomalyco/blood). The window is drawn by Blood's own `ui` toolkit; conversion is delegated to the tools that do each job well, and structured data is converted in Blood itself.

![Omni Convert converting sunset.png to sunset.jpg](docs/screenshot.png)

![Omni Convert converting JSON to YAML](docs/screenshot-data.png)

Everything runs locally. Nothing is uploaded and the app makes no network calls.

## What it converts

| Family | Inputs | Outputs |
|---|---|---|
| **Images** | Anything ImageMagick can read: PNG, JPEG, WebP, GIF, BMP, TIFF, ICO, AVIF, HEIC, SVG, PDF, PPM, TGA and more | PNG, JPEG, WebP, GIF, BMP, TIFF, ICO, AVIF, HEIC |
| **Audio** | The first audio stream of anything FFmpeg can read: MP3, WAV, FLAC, OGG, Opus, M4A/AAC, AIFF, WMA and more | MP3, WAV, FLAC, OGG Vorbis, Opus, M4A (AAC), AAC |
| **Documents** | TXT, Markdown, HTML, DOCX, ODT, RTF, EPUB, PDF | TXT, Markdown, HTML, DOCX, ODT, RTF, EPUB, PDF |
| **Structured data** | JSON, YAML, TOML, CSV, TSV | JSON, YAML, TOML, CSV, TSV |

The **Text & data** tab updates its output choices from the chosen file. A CSV input offers JSON, YAML, CSV and TSV but not TOML; a TOML input offers JSON, YAML and TOML; PDF input never offers PDF output.

## Behaviour worth knowing

- **Images.** Multi-frame GIF/WebP/TIFF and multi-page PDF inputs keep their pages for GIF, WebP and TIFF outputs; other targets take the first frame. JPEG/WebP quality is 90, AVIF/HEIC quality 80, PNG uses maximum compression, and ICO is emitted at 16–256 px.
- **Audio.** The first audio stream is selected; metadata is copied when the container supports it. MP3 uses VBR quality 2, FLAC/WAV are lossless, OGG Vorbis quality 5, Opus 128 kbps, and M4A/AAC 192 kbps.
- **Documents.** Pandoc converts between the listed formats. PDF input is read through `pdftotext`; it extracts text only and does not preserve page layout. PDF output needs a PDF engine — Typst is preferred, and `xelatex`, `pdflatex` or `lualatex` also work.
- **Structured data.** JSON, YAML, TOML, CSV and TSV are converted in Blood using Blood's `yaml`, `toml`, `csv` and `std.json` packages. CSV/TSV output needs an object or an array of objects. TOML output needs a top-level table. For example, an array of objects can be written as JSON/YAML/CSV but not as a top-level TOML array.
- **File pickers.** Browse and Save use `zenity` on Linux. You can also type an input path directly; Save still uses the file picker. A missing `zenity` is reported in the status line and disables Convert.
- **Missing tools.** The app checks `PATH` when it starts. A missing converter or file-picker tool is named at the bottom of the window; the affected feature is disabled. Structured-data conversion needs no external converter.
- **Conversion is synchronous.** The window paints “Converting to …” first, then waits for the external tool. Large files can pause the window until the tool finishes.
- **Single file at a time.** There is no batch queue, drag-and-drop, OCR, speech-to-text, text-to-speech, or video output. Blood's Linux UI toolkit has no desktop file-drop integration yet, so the app uses the file picker and a typed-path field.

## Requirements

- **Linux** with a Vulkan driver and **Blood 0.0.26** installed and on `PATH`. The app was built and tested against Blood's `v0.0.26` source tag; macOS and Windows are untested.
- Blood's UI build dependencies: **Clang 19 or newer**, and development headers for **Wayland, XCB, xkbcommon, FreeType, HarfBuzz, Fontconfig** and D-Bus. A C compiler and `pkg-config` are part of the usual setup.
- `git`, `curl` and `unzip` are needed by the build script on a fresh checkout.
- Runtime tools, by feature:

| Tool | Used for | Arch package | Debian / Ubuntu package |
|---|---|---|---|
| ImageMagick | images | `imagemagick` | `imagemagick` |
| FFmpeg | audio | `ffmpeg` | `ffmpeg` |
| Pandoc 3+ (3.1.11+ for Typst PDF) | documents | `pandoc-cli` | `pandoc` |
| Typst (or a TeX engine) | PDF output | `typst` | install Typst separately |
| Poppler (`pdftotext`) | PDF input | `poppler` | `poppler-utils` |
| zenity | file pickers | `zenity` | `zenity` |

Arch example:

```sh
sudo pacman -S --needed clang wayland libxcb libxkbcommon freetype2 harfbuzz \
  fontconfig dbus vulkan-icd-loader zenity imagemagick ffmpeg pandoc-cli typst \
  poppler git curl unzip
```

Debian / Ubuntu example:

```sh
sudo apt install clang libwayland-dev libxcb1-dev libxkbcommon-dev \
  libfreetype-dev libharfbuzz-dev libfontconfig-dev libdbus-1-dev \
  vulkan-tools mesa-vulkan-drivers zenity imagemagick ffmpeg pandoc \
  poppler-utils git curl unzip
# Typst: install the release from https://typst.app, or `cargo install typst-cli`
```

Install Blood 0.0.26 itself following the [Blood repository](https://github.com/anomalyco/blood). The build script below handles the Blood source checkout and wgpu-native.

## Build and run

The Blood UI toolkit is still pre-1.0. This package is therefore built as a workspace member of a pinned Blood source checkout rather than as an independent package. `scripts/build.sh` does the bookkeeping:

```sh
export PATH="/path/to/blood/bin:$PATH"     # the Blood 0.0.26 compiler
./scripts/build.sh
./omni-convert
```

On the first run the script:

1. clones Blood `v0.0.26` into `.tools/blood` if it is not there;
2. downloads wgpu-native v29 into `.tools/wgpu-native` and writes a `BLOOD_CC` wrapper;
3. copies this package into `.tools/blood/apps/omni`;
4. runs `blood build omni.main` and writes `./omni-convert`.

To reuse an existing Blood checkout:

```sh
BLOOD_REPO=/path/to/blood ./scripts/build.sh
```

The script overwrites `apps/omni` in that checkout, so point it at a dedicated checkout (the default `.tools/blood` is ignored by git).

Other overrides: `BLOOD_BIN` (the compiler executable), `CLANG_BIN` (Clang wrapper target), and `WGPU_NATIVE_PREFIX` (an unpacked wgpu-native v29 tree). The build script is Linux-only; it downloads the Linux wgpu-native release.

Run the checks and tests:

```sh
./scripts/build.sh check
./scripts/build.sh test
```

The test action copies the package to the same pinned checkout and runs `blood test apps/omni`. The suite has eight tests: seven for structured data and one that exercises image, audio, document and data conversion. Tool-dependent parts skip when the relevant tool is absent; the data tests always run.

## Using the window

1. On the **Images**, **Audio** or **Text & data** tab, click **Browse…** or type an input path.
2. Choose an output format. On the text tab the list is refreshed from the file extension.
3. Click **Convert…**, choose where to save, and wait for the green result line.

The bottom status line reports which tools were found. Missing tools disable only the conversions that need them.

## Code map

| File | Role |
|---|---|
| `package.blood` | Blood package manifest; local workspace dependencies on `ui`, `yaml`, `toml` and `csv` |
| `main.blood` | Window, tabs, state, messages, the custom format picker and conversion orchestration |
| `formats.blood` | format tables, extension detection, text output rules and default output names |
| `convert.blood` | tool discovery, process helpers, zenity pickers and ImageMagick / FFmpeg / Pandoc dispatch |
| `data.blood` | JSON, YAML, TOML, CSV and TSV conversion |
| `data_tests.blood` | structured-data tests |
| `convert_tests.blood` | end-to-end converter test with tool-availability skips |
| `scripts/build.sh` | pinned-checkout build/test harness |
| `docs/` | screenshots used by this README |

The converter choices are ordinary functions in `formats.blood` and `data.blood`; adding a format means adding a label/extension pair and the conversion arm.

## History

The first version of this repository was a Rust + GTK4 app. The current `main` is the Blood rewrite; the earlier implementation remains at the tag [`rust-version`](https://github.com/vuurees/omni-convert/tree/rust-version).

## Credits

Built with [Blood](https://github.com/anomalyco/blood). Conversion is delegated to [ImageMagick](https://imagemagick.org), [FFmpeg](https://ffmpeg.org), [Pandoc](https://pandoc.org), [Typst](https://typst.app) and [Poppler](https://poppler.freedesktop.org); structured-data support uses Blood's `yaml`, `toml`, `csv` and `std.json` packages. File pickers use GTK's [zenity](https://gitlab.gnome.org/GNOME/zenity).
