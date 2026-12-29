//! Omni Convert — a small GTK4 front-end for common image, audio and text conversions.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};
use std::thread;
use std::time::Duration;

use gtk::gdk::DragAction;
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Button, CssProvider, DropDown, DropTarget, FileDialog,
    FileFilter, HeaderBar, Image, Label, Orientation, Spinner, Stack, StackSwitcher, StringList,
    gio, glib,
};

use omni_convert::convert::{self, Tools, convert_file};
use omni_convert::formats::{self, Format, Media};

const APP_ID: &str = "io.github.vuurees.OmniConvert";

const CSS: &str = r#"
.page { padding: 26px 30px 20px 30px; }
.hero-title { font-size: 26px; font-weight: 800; }
.hero-subtitle { opacity: 0.72; }

.drop-zone {
    padding: 0;
    border: 2px dashed alpha(@theme_fg_color, 0.22);
    border-radius: 16px;
    background-color: alpha(@theme_fg_color, 0.025);
    background-image: none;
    box-shadow: none;
    min-height: 176px;
}
.drop-zone:hover {
    border-color: @theme_selected_bg_color;
    background-color: alpha(@theme_selected_bg_color, 0.07);
}
.drop-zone-content { padding: 26px 24px; }
.drop-title { font-size: 17px; font-weight: 700; }
.drop-subtitle { opacity: 0.68; }

.section-label { font-size: 12px; font-weight: 700; opacity: 0.65; }
.status { opacity: 0.82; }
.status.error { color: @error_color; opacity: 1; }
.status.success { color: @success_color; opacity: 1; }
.tool-status { font-size: 12px; opacity: 0.62; }
.tool-status.warning { color: @warning_color; opacity: 1; }
.convert-button { padding: 10px 20px; font-weight: 700; }
.footer { font-size: 12px; opacity: 0.52; padding: 8px 0 12px 0; }
"#;

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| install_css());
    app.connect_activate(build_ui);
    app.run()
}

fn install_css() {
    let provider = CssProvider::new();
    provider.load_from_data(CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_ui(app: &Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }

    let tools = Tools::detect();
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Omni Convert")
        .default_width(820)
        .default_height(680)
        .build();

    let stack = Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .hexpand(true)
        .vexpand(true)
        .build();
    let switcher = StackSwitcher::builder().stack(&stack).build();
    let header = HeaderBar::builder().title_widget(&switcher).build();
    let brand = Label::new(Some("Omni Convert"));
    brand.add_css_class("title");
    header.pack_start(&brand);
    window.set_titlebar(Some(&header));

    let images = build_page(Media::Image, &tools, &window);
    let audio = build_page(Media::Audio, &tools, &window);
    let text = build_page(Media::Text, &tools, &window);

    stack.add_titled(&images.root, Some("images"), "Images");
    stack.add_titled(&audio.root, Some("audio"), "Audio");
    stack.add_titled(&text.root, Some("text"), "Text");

    let content = gtk::Box::new(Orientation::Vertical, 0);
    content.append(&stack);
    let footer = Label::new(Some("All conversions run locally on this machine."));
    footer.add_css_class("footer");
    content.append(&footer);
    window.set_child(Some(&content));
    window.present();
}

fn media_icon(media: Media) -> &'static str {
    match media {
        Media::Image => "image-x-generic-symbolic",
        Media::Audio => "audio-x-generic-symbolic",
        Media::Text => "text-x-generic-symbolic",
    }
}

fn media_title(media: Media) -> &'static str {
    match media {
        Media::Image => "Images",
        Media::Audio => "Audio",
        Media::Text => "Text & data",
    }
}

fn media_description(media: Media) -> &'static str {
    match media {
        Media::Image => {
            "Any image ImageMagick can read. Outputs PNG, JPEG, WebP, GIF, BMP, TIFF, ICO, AVIF or HEIC."
        }
        Media::Audio => {
            "Transcode with FFmpeg. Outputs MP3, WAV, FLAC, OGG Vorbis, Opus, M4A or AAC."
        }
        Media::Text => {
            "Documents through Pandoc: TXT, Markdown, HTML, DOCX, ODT, RTF, EPUB and PDF. \
             Structured data is converted locally: JSON, YAML, TOML, CSV and TSV."
        }
    }
}

fn drop_title(media: Media) -> &'static str {
    match media {
        Media::Image => "Drop an image here",
        Media::Audio => "Drop audio here",
        Media::Text => "Drop a text file here",
    }
}

fn input_dialog_title(media: Media) -> &'static str {
    match media {
        Media::Image => "Choose an image",
        Media::Audio => "Choose audio",
        Media::Text => "Choose a text file",
    }
}

fn input_filter_name(media: Media) -> &'static str {
    match media {
        Media::Image => "Supported images",
        Media::Audio => "Supported audio",
        Media::Text => "Supported text files",
    }
}

fn input_suffixes(media: Media) -> Vec<String> {
    let suffixes: Vec<&str> = match media {
        Media::Image => formats::image_input_suffixes().to_vec(),
        Media::Audio => formats::audio_input_suffixes().to_vec(),
        Media::Text => formats::text_input_suffixes(),
    };
    suffixes.into_iter().map(ToOwned::to_owned).collect()
}

fn tool_status(media: Media, tools: &Tools) -> (String, bool) {
    match media {
        Media::Image => {
            if tools.image_ready() {
                ("ImageMagick is available.".to_string(), true)
            } else {
                (
                    "ImageMagick was not found on PATH — install it to convert images.".to_string(),
                    false,
                )
            }
        }
        Media::Audio => {
            if tools.audio_ready() {
                ("FFmpeg is available.".to_string(), true)
            } else {
                (
                    "FFmpeg was not found on PATH — install it to convert audio.".to_string(),
                    false,
                )
            }
        }
        Media::Text => {
            let pandoc = if tools.pandoc.is_some() {
                "Pandoc found"
            } else {
                "Pandoc missing"
            };
            let pdf_writer = match tools.pdf_engine {
                Some(engine) => format!("PDF writer: {engine}"),
                None => "PDF writer: none".to_string(),
            };
            let pdf_reader = if tools.pdftotext.is_some() {
                "PDF text: found"
            } else {
                "PDF text: missing"
            };
            let ok =
                tools.pandoc.is_some() && tools.pdftotext.is_some() && tools.pdf_engine.is_some();
            (
                format!("{pandoc} · {pdf_writer} · {pdf_reader} · structured data: built in"),
                ok,
            )
        }
    }
}

#[derive(Clone)]
struct Page {
    media: Media,
    tools: Tools,
    input: Rc<RefCell<Option<PathBuf>>>,
    formats: Rc<RefCell<Vec<Format>>>,
    ready: Rc<Cell<bool>>,
    busy: Rc<Cell<bool>>,
    root: gtk::Box,
    zone: Button,
    zone_title: Label,
    zone_subtitle: Label,
    format_dropdown: DropDown,
    convert: Button,
    spinner: Spinner,
    status: Label,
}

#[derive(Clone, Copy)]
enum StatusKind {
    Info,
    Success,
    Error,
}

fn build_page(media: Media, tools: &Tools, window: &ApplicationWindow) -> Page {
    let page = gtk::Box::new(Orientation::Vertical, 18);
    page.add_css_class("page");
    page.set_hexpand(true);
    page.set_vexpand(true);

    let hero_icon = Image::from_icon_name(media_icon(media));
    hero_icon.set_pixel_size(40);
    let hero_title = Label::new(Some(media_title(media)));
    hero_title.add_css_class("hero-title");
    hero_title.set_halign(gtk::Align::Start);
    let hero_subtitle = Label::new(Some(media_description(media)));
    hero_subtitle.add_css_class("hero-subtitle");
    hero_subtitle.set_wrap(true);
    hero_subtitle.set_xalign(0.0);
    hero_subtitle.set_halign(gtk::Align::Start);
    let hero_text = gtk::Box::new(Orientation::Vertical, 4);
    hero_text.append(&hero_title);
    hero_text.append(&hero_subtitle);
    let hero = gtk::Box::new(Orientation::Horizontal, 14);
    hero.append(&hero_icon);
    hero.append(&hero_text);
    page.append(&hero);

    let zone_icon = Image::from_icon_name("document-open-symbolic");
    zone_icon.set_pixel_size(32);
    let zone_title = Label::new(Some(drop_title(media)));
    zone_title.add_css_class("drop-title");
    zone_title.set_wrap(true);
    zone_title.set_justify(gtk::Justification::Center);
    let zone_subtitle = Label::new(Some("or click to choose a file"));
    zone_subtitle.add_css_class("drop-subtitle");
    let zone_content = gtk::Box::new(Orientation::Vertical, 6);
    zone_content.add_css_class("drop-zone-content");
    zone_content.set_halign(gtk::Align::Center);
    zone_content.set_valign(gtk::Align::Center);
    zone_content.set_hexpand(true);
    zone_content.append(&zone_icon);
    zone_content.append(&zone_title);
    zone_content.append(&zone_subtitle);
    let zone = Button::builder().has_frame(false).hexpand(true).build();
    zone.set_child(Some(&zone_content));
    zone.add_css_class("drop-zone");
    zone.set_tooltip_text(Some("Drop a file here, or click to choose one."));
    page.append(&zone);

    let initial_formats: Vec<Format> = match media {
        Media::Image => formats::IMAGE_FORMATS.to_vec(),
        Media::Audio => formats::AUDIO_FORMATS.to_vec(),
        Media::Text => Vec::new(),
    };
    let labels: Vec<&str> = if initial_formats.is_empty() {
        vec!["Choose a file first"]
    } else {
        initial_formats.iter().map(|format| format.label).collect()
    };
    let model = StringList::new(&labels);
    let format_dropdown = DropDown::builder().model(&model).hexpand(true).build();
    format_dropdown.set_sensitive(!initial_formats.is_empty());

    let format_label = Label::new(Some("Convert to"));
    format_label.add_css_class("section-label");
    let convert = Button::with_label("Convert…");
    convert.add_css_class("suggested-action");
    convert.add_css_class("convert-button");
    convert.set_halign(gtk::Align::End);
    convert.set_sensitive(false);

    let format_row = gtk::Box::new(Orientation::Horizontal, 12);
    format_row.set_valign(gtk::Align::Center);
    format_row.append(&format_label);
    format_row.append(&format_dropdown);
    format_row.append(&convert);
    page.append(&format_row);

    let spinner = Spinner::new();
    spinner.set_visible(false);
    let status = Label::new(None);
    status.add_css_class("status");
    status.set_hexpand(true);
    status.set_wrap(true);
    status.set_xalign(0.0);
    status.set_selectable(true);
    let status_row = gtk::Box::new(Orientation::Horizontal, 10);
    status_row.append(&spinner);
    status_row.append(&status);
    page.append(&status_row);

    let spacer = gtk::Box::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    page.append(&spacer);

    let (tools_text, all_present) = tool_status(media, tools);
    let tools_label = Label::new(Some(&tools_text));
    tools_label.add_css_class("tool-status");
    if !all_present {
        tools_label.add_css_class("warning");
    }
    tools_label.set_wrap(true);
    tools_label.set_xalign(0.0);
    page.append(&tools_label);

    let page = Page {
        media,
        tools: tools.clone(),
        input: Rc::new(RefCell::new(None)),
        formats: Rc::new(RefCell::new(initial_formats)),
        ready: Rc::new(Cell::new(false)),
        busy: Rc::new(Cell::new(false)),
        root: page,
        zone,
        zone_title,
        zone_subtitle,
        format_dropdown,
        convert,
        spinner,
        status,
    };

    {
        let page_for_click = page.clone();
        let window_for_click = window.clone();
        page.zone.connect_clicked(move |_| {
            open_input_dialog(&window_for_click, &page_for_click);
        });
    }

    {
        let drop_target = DropTarget::new(gtk::gdk::FileList::static_type(), DragAction::COPY);
        let page_for_drop = page.clone();
        drop_target.connect_drop(move |_, value, _, _| {
            let Ok(files) = value.get::<gtk::gdk::FileList>() else {
                return false;
            };
            let Some(file) = files.files().first().cloned() else {
                return false;
            };
            let Some(path) = file.path() else {
                return false;
            };
            page_for_drop.apply_input(&path);
            true
        });
        page.zone.add_controller(drop_target);
    }

    {
        let page_for_convert = page.clone();
        let window_for_convert = window.clone();
        page.convert.connect_clicked(move |_| {
            open_save_dialog(&window_for_convert, &page_for_convert);
        });
    }

    page
}

impl Page {
    fn set_status(&self, text: &str, kind: StatusKind) {
        self.status.remove_css_class("error");
        self.status.remove_css_class("success");
        match kind {
            StatusKind::Error => self.status.add_css_class("error"),
            StatusKind::Success => self.status.add_css_class("success"),
            StatusKind::Info => {}
        }
        self.status.set_text(text);
    }

    fn selected_format(&self) -> Option<Format> {
        self.formats
            .borrow()
            .get(self.format_dropdown.selected() as usize)
            .copied()
    }

    fn set_format_list(&self, formats: Vec<Format>) {
        if formats.is_empty() {
            let model = StringList::new(&["No output formats"]);
            self.format_dropdown.set_model(Some(&model));
            self.format_dropdown.set_selected(0);
            self.format_dropdown.set_sensitive(false);
        } else {
            let labels: Vec<&str> = formats.iter().map(|format| format.label).collect();
            let model = StringList::new(&labels);
            self.format_dropdown.set_model(Some(&model));
            self.format_dropdown.set_selected(0);
            self.format_dropdown.set_sensitive(!self.busy.get());
        }
        *self.formats.borrow_mut() = formats;
        self.convert.set_sensitive(self.can_convert());
    }

    fn can_convert(&self) -> bool {
        !self.busy.get()
            && self.ready.get()
            && self.input.borrow().is_some()
            && !self.formats.borrow().is_empty()
    }

    fn set_busy(&self, busy: bool) {
        self.busy.set(busy);
        self.spinner.set_visible(busy);
        if busy {
            self.spinner.start();
        } else {
            self.spinner.stop();
        }
        self.zone.set_sensitive(!busy);
        self.format_dropdown
            .set_sensitive(!busy && !self.formats.borrow().is_empty());
        self.convert.set_sensitive(self.can_convert());
    }

    fn apply_input(&self, path: &Path) {
        if !path.is_file() {
            self.set_status("That is not a regular file.", StatusKind::Error);
            return;
        }

        *self.input.borrow_mut() = Some(path.to_path_buf());
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        self.zone_title.set_text(&name);
        self.zone_subtitle.set_text(&path.display().to_string());
        self.zone
            .set_tooltip_text(Some(&path.display().to_string()));

        let mut ready = false;
        let mut outputs: Vec<Format> = Vec::new();
        let mut error: Option<String> = None;

        match self.media {
            Media::Image => {
                ready = self.tools.image_ready();
                if !ready {
                    error = Some(
                        "ImageMagick was not found on PATH — install it to convert images."
                            .to_string(),
                    );
                }
            }
            Media::Audio => {
                ready = self.tools.audio_ready();
                if !ready {
                    error = Some(
                        "FFmpeg was not found on PATH — install it to convert audio.".to_string(),
                    );
                }
            }
            Media::Text => {
                match convert::text_outputs(path, &self.tools) {
                    Ok(text_outputs) => {
                        outputs = text_outputs;
                        ready = !outputs.is_empty();
                    }
                    Err(message) => error = Some(message),
                }
                self.set_format_list(outputs);
            }
        }

        self.ready.set(ready && !self.formats.borrow().is_empty());
        if let Some(message) = error {
            self.set_status(&message, StatusKind::Error);
        } else {
            self.set_status("", StatusKind::Info);
        }
        self.format_dropdown
            .set_sensitive(!self.busy.get() && !self.formats.borrow().is_empty());
        self.convert.set_sensitive(self.can_convert());
    }

    fn start_conversion(&self, input: PathBuf, output: PathBuf, format: Format) {
        if self.busy.get() {
            return;
        }
        self.set_busy(true);
        self.set_status(
            &format!("Converting to {} …", format.label),
            StatusKind::Info,
        );

        let media = self.media;
        let tools = self.tools.clone();
        let input_for_thread = input.clone();
        let output_for_thread = output.clone();
        let (sender, receiver) = mpsc::channel();

        thread::spawn(move || {
            let result = convert_file(media, &input_for_thread, &output_for_thread, format, &tools);
            let _ = sender.send(result);
        });

        let page = self.clone();
        let output_for_message = output.clone();
        glib::timeout_add_local(Duration::from_millis(80), move || {
            match receiver.try_recv() {
                Ok(Ok(())) => {
                    page.set_busy(false);
                    page.set_status(
                        &format!("Saved to {}", output_for_message.display()),
                        StatusKind::Success,
                    );
                    glib::ControlFlow::Break
                }
                Ok(Err(message)) => {
                    page.set_busy(false);
                    page.set_status(&format!("Conversion failed: {message}"), StatusKind::Error);
                    glib::ControlFlow::Break
                }
                Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                Err(TryRecvError::Disconnected) => {
                    page.set_busy(false);
                    page.set_status(
                        "The conversion worker stopped unexpectedly.",
                        StatusKind::Error,
                    );
                    glib::ControlFlow::Break
                }
            }
        });
    }
}

fn file_filters(media: Media) -> (gio::ListStore, FileFilter) {
    let supported = FileFilter::new();
    supported.set_name(Some(input_filter_name(media)));
    for suffix in input_suffixes(media) {
        supported.add_suffix(&suffix);
    }
    let all = FileFilter::new();
    all.set_name(Some("All files"));

    let store = gio::ListStore::new::<FileFilter>();
    store.append(&supported);
    store.append(&all);
    (store, supported)
}

fn open_input_dialog(window: &ApplicationWindow, page: &Page) {
    let dialog = FileDialog::builder()
        .title(input_dialog_title(page.media))
        .modal(true)
        .build();
    let (filters, supported) = file_filters(page.media);
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&supported));

    let page = page.clone();
    let dialog_keep = dialog.clone();
    let filters_keep = filters.clone();
    let supported_keep = supported.clone();
    dialog.open(Some(window), None::<&gio::Cancellable>, move |result| {
        let _keep_dialog = &dialog_keep;
        let _keep_filters = &filters_keep;
        let _keep_supported = &supported_keep;
        if let Ok(file) = result {
            match file.path() {
                Some(path) => page.apply_input(&path),
                None => page.set_status("The chosen file is not a local file.", StatusKind::Error),
            }
        }
    });
}

fn open_save_dialog(window: &ApplicationWindow, page: &Page) {
    let Some(input) = page.input.borrow().clone() else {
        page.set_status("Choose an input file first.", StatusKind::Error);
        return;
    };
    let Some(format) = page.selected_format() else {
        page.set_status(
            "No output format is available for this input.",
            StatusKind::Error,
        );
        return;
    };

    let stem = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("converted");
    let initial_name = format!("{stem}.{}", format.ext);

    let filter = FileFilter::new();
    filter.set_name(Some(&format!("{} file", format.label)));
    filter.add_suffix(format.ext);
    let filters = gio::ListStore::new::<FileFilter>();
    filters.append(&filter);

    let dialog = FileDialog::builder()
        .title("Save converted file")
        .modal(true)
        .initial_name(initial_name.as_str())
        .build();
    if let Some(parent) = input.parent() {
        dialog.set_initial_folder(Some(&gio::File::for_path(parent)));
    }
    dialog.set_filters(Some(&filters));
    dialog.set_default_filter(Some(&filter));

    let page = page.clone();
    let dialog_keep = dialog.clone();
    let filters_keep = filters.clone();
    let filter_keep = filter.clone();
    dialog.save(Some(window), None::<&gio::Cancellable>, move |result| {
        let _keep_dialog = &dialog_keep;
        let _keep_filters = &filters_keep;
        let _keep_filter = &filter_keep;
        let Ok(file) = result else {
            return;
        };
        let Some(mut output) = file.path() else {
            page.set_status("The chosen output is not a local file.", StatusKind::Error);
            return;
        };
        if output
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case(format.ext))
            != Some(true)
        {
            output.set_extension(format.ext);
        }
        if output == input {
            page.set_status(
                "The output would overwrite the input file; choose another name.",
                StatusKind::Error,
            );
            return;
        }
        page.start_conversion(input.clone(), output, format);
    });
}
