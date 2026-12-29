//! The window: the account list with live codes, adding accounts (screen
//! scan, picture, setup key, transfer codes, backups), editing, the lock
//! screen, settings and the quick search window opened by the hotkey.
//! The footer with the auto-update toggle, the "What would make this
//! better?" link and the version is required on every factory app.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{Key, vec2};

use crate::backup::{self, BackupError};
use crate::i18n::{self, Lang, fill};
use crate::import::{self, ManualForm};
use crate::keys::{self, Hotkey};
use crate::otp::{self, Algorithm, Kind, Parsed, Token};
use crate::shots::Shots;
use crate::theme::{self, Icon};
use crate::vault::{self, Account, VaultData};
use crate::winsys::{self, Event, hello};

const WIDTH: f32 = 440.0;
const HEIGHT: f32 = 640.0;
/// The quick search window the hotkey opens.
const QUICK_SIZE: [f32; 2] = [400.0, 460.0];
/// How many scenes screenshot mode captures (see `show_scene`).
const SHOT_SCENES: usize = 4;
/// A copied code leaves the clipboard after this long.
const CLIPBOARD_SECONDS: u64 = 30;
/// The app's Microsoft Store ID, for the "Rate it on the Store" line (src/rate.rs).
const STORE_ID: &str = "XPFBGXDN547P7K";
/// Wrong PINs allowed before the app makes you wait.
const FREE_ATTEMPTS: u32 = 5;
/// The lock-after choices, in minutes.
const LOCK_CHOICES: [u32; 4] = [1, 5, 15, 60];

/// The app's own icon for the title bar and taskbar, drawn by
/// `assets/make-icon.ps1`. Without it the window shows egui's logo.
fn window_icon() -> egui::IconData {
    egui::IconData {
        rgba: include_bytes!("../assets/icon-64.rgba").to_vec(),
        width: 64,
        height: 64,
    }
}

pub fn run(args: Vec<String>) -> eframe::Result<()> {
    if !args.iter().any(|a| a == "--shots") && winsys::already_running() {
        return Ok(());
    }
    let viewport = egui::ViewportBuilder::default()
        .with_title(winsys::WINDOW_TITLE)
        .with_inner_size([WIDTH, HEIGHT])
        .with_min_inner_size([380.0, 440.0])
        .with_icon(window_icon());
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        winsys::WINDOW_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&args, &cc.egui_ctx)))),
    )
}

/// Work done off the UI thread, reported back here.
enum Done {
    /// QR texts found, and how many screens could be read.
    Scan(Vec<String>, usize),
    Picture(Result<Vec<String>, String>),
    BackupSaved(Result<PathBuf, String>),
    BackupOpened(Result<Vec<Parsed>, BackupError>),
    Hello(hello::Outcome),
    HelloAvailable(bool),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Busy {
    Scanning,
    Reading,
    Saving,
    Opening,
    Hello,
}

/// Where the accounts being reviewed came from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
    Screen,
    Picture,
    Backup,
    TransferScreen,
    Transfer,
}

impl Source {
    /// "Accounts found in ...: {n}. Choose which to add."
    fn found_text(self) -> &'static str {
        let t = i18n::t();
        match self {
            Source::Screen => t.found_screen,
            Source::Picture => t.found_picture,
            Source::Backup => t.found_backup,
            Source::TransferScreen => t.found_transfer_screen,
            Source::Transfer => t.found_transfer,
        }
    }
}

struct ReviewItem {
    parsed: Parsed,
    include: bool,
    duplicate: bool,
}

enum Page {
    List,
    Add { error: Option<String> },
    Manual { form: ManualForm, more: bool, error: Option<String> },
    Review { items: Vec<ReviewItem>, source: Source, note: Option<String> },
    Edit { id: u64, issuer: String, name: String, confirm_delete: bool },
    Qr { id: u64 },
    Settings,
    SetPin { pin: String, again: String, error: Option<String> },
    Export { password: String, again: String, error: Option<String>, saved: Option<PathBuf> },
    Import { bytes: Vec<u8>, file_name: String, password: String, error: Option<String> },
}

/// A short message at the top of the list.
struct Notice {
    text: String,
    good: bool,
    until: Instant,
}

pub struct App {
    settings: crate::settings::Settings,
    lang: Lang,
    /// The "Rate it on the Store" line (src/rate.rs).
    rate: crate::rate::RatePrompt,
    version: String,
    shots: Option<Shots>,
    feedback: crate::feedback::Feedback,

    vault: VaultData,
    /// The saved accounts could not be opened (moved aside to this file).
    vault_problem: Option<PathBuf>,
    page: Page,
    goto: Option<Page>,
    search: String,
    focus_search: bool,
    /// Keyboard selection in the filtered list.
    selected: usize,
    copied: Option<(u64, Instant)>,
    notice: Option<Notice>,

    locked: bool,
    pin_entry: String,
    lock_error: Option<String>,
    failed_attempts: u32,
    retry_at: Option<Instant>,
    hello_available: Option<bool>,
    /// The automatic Windows Hello prompt has been shown for this lock.
    hello_prompted: bool,
    last_activity: Instant,

    /// The small search-and-copy window opened by the hotkey.
    quick: bool,
    quick_hide_after: bool,
    leave_quick_after_copy: bool,
    /// The window was showing on the last frame (not in the tray).
    window_was_visible: bool,
    normal_size: Option<egui::Vec2>,
    capturing_hotkey: bool,
    hotkey_message: Option<String>,
    registered_hotkey: Option<Option<Hotkey>>,
    registered_tray: Option<bool>,

    events: Arc<Mutex<Vec<Event>>>,
    done_tx: Sender<Done>,
    done_rx: Receiver<Done>,
    busy: Option<Busy>,
    /// Screenshot mode: a fixed clock so the scenes are the same each run.
    demo_time: Option<f64>,
}

impl App {
    fn new(args: &[String], ctx: &egui::Context) -> Self {
        theme::apply(ctx);
        let shots = Shots::from_args(args);
        let settings = crate::settings::load();
        // Screenshots are always in English.
        let lang = if shots.is_some() { crate::shots::lang_from_args(args).unwrap_or(Lang::En) } else { settings.language.unwrap_or_else(Lang::system) };
        i18n::set_current(lang);
        theme::install_fonts(ctx, &[lang, Lang::system()]);
        // For checking both looks without changing Windows' setting.
        if let Some(theme) = crate::shots::theme_from_args(args) {
            ctx.set_theme(theme);
        }
        let live = shots.is_none();
        let (vault, problem) = if live { vault::load() } else { (VaultData::default(), None) };
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let events: Arc<Mutex<Vec<Event>>> = Default::default();
        if live {
            let queue = events.clone();
            let repaint = ctx.clone();
            winsys::start(move |ev| {
                if ev == Event::TrayQuit {
                    // Accounts and settings are saved as they change, so
                    // nothing is lost by leaving here.
                    std::process::exit(0);
                }
                if matches!(ev, Event::Hotkey | Event::TrayShow) {
                    winsys::show_main_window();
                }
                queue.lock().unwrap().push(ev);
                repaint.request_repaint();
            });
            let tx = done_tx.clone();
            let repaint = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Done::HelloAvailable(hello::available()));
                repaint.request_repaint();
            });
        }
        let locked = vault.pin_hash.is_some();
        let mut app = Self {
            settings,
            lang,
            rate: Default::default(),
            version: crate::update::current_version(),
            shots,
            feedback: {
                let mut feedback = crate::feedback::Feedback::default();
                feedback.set_texts(lang.feedback_texts());
                feedback
            },
            vault,
            vault_problem: problem.map(|vault::LoadError::Unreadable(path)| path),
            page: Page::List,
            goto: None,
            search: String::new(),
            focus_search: true,
            selected: 0,
            copied: None,
            notice: None,
            locked,
            pin_entry: String::new(),
            lock_error: None,
            failed_attempts: 0,
            retry_at: None,
            hello_available: None,
            hello_prompted: false,
            last_activity: Instant::now(),
            quick: false,
            quick_hide_after: false,
            leave_quick_after_copy: false,
            window_was_visible: true,
            normal_size: None,
            capturing_hotkey: false,
            hotkey_message: None,
            registered_hotkey: None,
            registered_tray: None,
            events,
            done_tx,
            done_rx,
            busy: None,
            demo_time: None,
        };
        if app.shots.is_some() {
            // Screenshots show the app as a new user first sees it.
            ctx.set_pixels_per_point(1.0);
            app.settings = crate::settings::Settings::default();
            app.version = env!("CARGO_PKG_VERSION").to_owned();
        }
        app
    }

    fn live(&self) -> bool {
        self.shots.is_none()
    }

    fn set_language(&mut self, lang: Lang, ctx: &egui::Context) {
        self.feedback.set_texts(lang.feedback_texts());
        self.lang = lang;
        i18n::set_current(lang);
        theme::install_fonts(ctx, &[lang, Lang::system()]);
        self.settings.language = Some(lang);
        self.save();
    }

    /// Saves settings, except in screenshot mode.
    fn save(&self) {
        if self.live() {
            crate::settings::save(&self.settings);
        }
    }

    /// Saves the accounts, except in screenshot mode.
    fn save_vault(&mut self) {
        if !self.live() {
            return;
        }
        if let Err(e) = vault::save(&self.vault) {
            self.notify(fill(i18n::t().save_failed, &[("error", &e.to_string())]), false);
        }
    }

    fn notify(&mut self, text: impl Into<String>, good: bool) {
        self.notice = Some(Notice { text: text.into(), good, until: Instant::now() + Duration::from_secs(5) });
    }

    fn now(&self) -> f64 {
        self.demo_time.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0)
        })
    }

    fn lock_enabled(&self) -> bool {
        self.vault.pin_hash.is_some()
    }

    fn go(&mut self, page: Page) {
        self.goto = Some(page);
    }

    fn back_to_list(&mut self) {
        self.go(Page::List);
        self.focus_search = true;
    }

    /// Puts the app into made-up state number `scene` (0-based) for a Store
    /// screenshot. Made-up accounts with made-up keys, so the codes shown are
    /// made up too; nothing real starts.
    fn show_scene(&mut self, scene: usize) {
        let token = |seed: &str, digits: u32| Token {
            secret: format!("made-up demo key {seed}").into_bytes(),
            algorithm: Algorithm::Sha1,
            digits,
            kind: Kind::Totp { period: 30 },
        };
        let demo = [
            ("Northwind Mail", "alex.morgan@northwind.example", 6),
            ("Contoso VPN", "amorgan", 6),
            ("Fabrikam Bank", "Personal current account", 8),
            ("Tailspin Cloud", "alex@tailspin.example", 6),
            ("Adatum School", "a.morgan", 6),
            ("Litware Code", "amorgan-dev", 6),
            ("Wingtip Forum", "alexm", 6),
            ("Woodgrove Pay", "alex.morgan", 6),
        ];
        self.vault = VaultData::default();
        self.vault.add_all(demo.iter().map(|(issuer, name, digits)| Parsed {
            issuer: (*issuer).into(),
            name: (*name).into(),
            token: token(issuer, *digits),
        }));
        self.demo_time = Some(1_795_000_002.0);
        self.settings.last_backup = 1_795_000_002 - 2 * 86_400;
        self.hello_available = Some(true);
        self.hello_prompted = true;
        self.locked = false;
        self.notice = None;
        self.copied = None;
        self.search.clear();
        self.selected = usize::MAX;
        self.page = Page::List;
        match scene {
            0 => {
                self.copied = Some((2, Instant::now() + Duration::from_secs(3600)));
            }
            1 => {
                let incoming = [
                    ("Northwind Mail", "alex.morgan@northwind.example"),
                    ("Proseware Shop", "alex.morgan"),
                    ("Margie's Travel", "amorgan"),
                    ("Lucerne Health", "alex.morgan@lucerne.example"),
                    ("Coho Energy", "customer 20418"),
                    ("Trey Research", "amorgan"),
                ];
                let items = incoming
                    .iter()
                    .map(|(issuer, name)| {
                        let parsed = Parsed { issuer: (*issuer).into(), name: (*name).into(), token: token(issuer, 6) };
                        let duplicate = self.vault.contains(&parsed);
                        ReviewItem { parsed, include: !duplicate, duplicate }
                    })
                    .collect();
                self.page = Page::Review { items, source: Source::TransferScreen, note: None };
            }
            2 => {
                self.vault.pin_hash = Some("made-up".into());
                self.locked = true;
            }
            _ => {
                self.vault.pin_hash = Some("made-up".into());
                self.page = Page::Settings;
            }
        }
    }

    // ------------------------------------------------------- background

    fn spawn(&mut self, ctx: &egui::Context, busy: Busy, job: impl FnOnce() -> Done + Send + 'static) {
        self.busy = Some(busy);
        let tx = self.done_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(job());
            ctx.request_repaint();
        });
    }

    fn scan_screen(&mut self, ctx: &egui::Context) {
        if !self.live() || self.busy.is_some() {
            return;
        }
        self.spawn(ctx, Busy::Scanning, || {
            // Step out of the way so a QR code behind the window shows.
            let was_visible = winsys::main_window_visible();
            if was_visible {
                winsys::hide_main_window();
                std::thread::sleep(Duration::from_millis(350));
            }
            let mut texts = Vec::new();
            let screens = crate::qr::capture_screens();
            let read = screens.len();
            for screen in screens {
                for text in crate::qr::decode(&screen) {
                    if !texts.contains(&text) {
                        texts.push(text);
                    }
                }
            }
            if was_visible {
                winsys::show_main_window();
            }
            Done::Scan(texts, read)
        });
    }

    fn open_picture(&mut self, ctx: &egui::Context, path: Option<PathBuf>) {
        if !self.live() || self.busy.is_some() {
            return;
        }
        let path = path.or_else(|| {
            rfd::FileDialog::new()
                .set_title(i18n::t().open_picture_title)
                .add_filter(i18n::t().pictures_filter, &["png", "jpg", "jpeg", "bmp"])
                .pick_file()
        });
        let Some(path) = path else { return };
        self.spawn(ctx, Busy::Reading, move || {
            Done::Picture(crate::qr::load_picture(&path).map(|grey| crate::qr::decode(&grey)))
        });
    }

    fn choose_backup_file(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(i18n::t().restore_backup)
            .add_filter(i18n::t().backup_filter, &[backup::EXTENSION])
            .pick_file()
        else {
            return;
        };
        self.open_backup_file(path);
    }

    fn open_backup_file(&mut self, path: PathBuf) {
        match std::fs::read(&path) {
            Ok(bytes) if backup::looks_like_backup(&bytes) => {
                let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.go(Page::Import { bytes, file_name, password: String::new(), error: None });
            }
            Ok(_) => self.notify(i18n::t().not_a_backup_file, false),
            Err(_) => self.notify(i18n::t().file_not_opened, false),
        }
    }

    fn poll_jobs(&mut self) {
        while let Ok(done) = self.done_rx.try_recv() {
            match done {
                Done::HelloAvailable(a) => self.hello_available = Some(a),
                Done::Scan(_, 0) => {
                    self.busy = None;
                    self.go(Page::Add { error: Some(i18n::t().screen_denied.into()) });
                }
                Done::Scan(texts, _) => {
                    self.busy = None;
                    self.found(texts, Source::Screen, i18n::t().no_qr_screen);
                }
                Done::Picture(result) => {
                    self.busy = None;
                    match result {
                        Ok(texts) => self.found(texts, Source::Picture, i18n::t().no_qr_picture),
                        Err(e) => {
                            self.rate.bad_moment();
                            self.go(Page::Add { error: Some(e) });
                        }
                    }
                }
                Done::BackupSaved(result) => {
                    self.busy = None;
                    if let Page::Export { error, saved, password, again } = &mut self.page {
                        match result {
                            Ok(path) => {
                                *saved = Some(path);
                                *error = None;
                                password.clear();
                                again.clear();
                                self.settings.last_backup = self.now() as u64;
                                self.save();
                            }
                            Err(e) => {
                                self.rate.bad_moment();
                                *error = Some(e);
                            }
                        }
                    }
                }
                Done::BackupOpened(result) => {
                    self.busy = None;
                    match result {
                        Ok(accounts) => self.review(accounts, Source::Backup, None),
                        Err(e) => {
                            self.rate.bad_moment();
                            if let Page::Import { error, password, .. } = &mut self.page {
                                *error = Some(e.to_string());
                                password.clear();
                            }
                        }
                    }
                }
                Done::Hello(outcome) => {
                    self.busy = None;
                    match outcome {
                        hello::Outcome::Verified => self.unlock(),
                        hello::Outcome::Canceled => {}
                        hello::Outcome::Unavailable => {
                            self.hello_available = Some(false);
                            self.lock_error = Some(i18n::t().hello_unavailable.into());
                        }
                        hello::Outcome::Failed => {
                            self.lock_error = Some(i18n::t().hello_failed.into())
                        }
                    }
                }
            }
        }
    }

    /// Handles QR code texts from the screen or a picture.
    fn found(&mut self, texts: Vec<String>, source: Source, none_message: &str) {
        let found = import::from_qr_texts(&texts);
        if found.accounts.is_empty() {
            let message = if let Some(e) = found.errors.first() {
                e.clone()
            } else if found.other_codes > 0 {
                i18n::t().qr_not_signin.into()
            } else if found.skipped > 0 {
                i18n::t().transfer_skipped.into()
            } else {
                none_message.to_owned()
            };
            self.rate.bad_moment();
            self.go(Page::Add { error: Some(message) });
            return;
        }
        let note = found.batch_note();
        let source = if found.batches.is_empty() {
            source
        } else if source == Source::Screen {
            Source::TransferScreen
        } else {
            Source::Transfer
        };
        self.review(found.accounts, source, note);
    }

    fn review(&mut self, accounts: Vec<Parsed>, source: Source, note: Option<String>) {
        let items = accounts
            .into_iter()
            .map(|parsed| {
                let duplicate = self.vault.contains(&parsed);
                ReviewItem { parsed, include: !duplicate, duplicate }
            })
            .collect();
        self.go(Page::Review { items, source, note });
    }

    // ---------------------------------------------------------- locking

    fn unlock(&mut self) {
        self.locked = false;
        self.pin_entry.clear();
        self.lock_error = None;
        self.failed_attempts = 0;
        self.retry_at = None;
        self.last_activity = Instant::now();
        self.focus_search = true;
    }

    fn lock_now(&mut self) {
        if self.lock_enabled() {
            self.locked = true;
            self.hello_prompted = false;
            self.pin_entry.clear();
            self.lock_error = None;
            self.copied = None;
            // Nothing half-typed stays on a page behind the lock.
            if !matches!(self.page, Page::List) {
                self.page = Page::List;
            }
        }
    }

    fn ask_hello(&mut self, ctx: &egui::Context) {
        if !self.live() || self.busy.is_some() {
            return;
        }
        self.lock_error = None;
        self.spawn(ctx, Busy::Hello, || {
            Done::Hello(hello::verify(winsys::main_window(), i18n::t().hello_prompt))
        });
    }

    fn try_pin(&mut self) {
        if let Some(at) = self.retry_at
            && Instant::now() < at
        {
            return;
        }
        let ok = self.vault.pin_hash.as_deref().is_some_and(|h| vault::verify_pin(&self.pin_entry, h));
        if ok {
            self.unlock();
            return;
        }
        self.pin_entry.clear();
        self.failed_attempts += 1;
        if self.failed_attempts >= FREE_ATTEMPTS {
            let wait = 30u64 << (self.failed_attempts - FREE_ATTEMPTS).min(4);
            self.retry_at = Some(Instant::now() + Duration::from_secs(wait));
        }
        self.lock_error = Some(i18n::t().wrong_pin.into());
    }

    fn hello_ready(&self) -> bool {
        self.settings.use_hello && self.hello_available == Some(true)
    }

    // ------------------------------------------------------------ codes

    fn filtered(&self) -> Vec<usize> {
        self.vault
            .accounts
            .iter()
            .enumerate()
            .filter(|(_, a)| a.matches(&self.search))
            .map(|(i, _)| i)
            .collect()
    }

    fn copy(&mut self, id: u64) {
        let now = self.now() as u64;
        let Some(account) = self.vault.accounts.iter().find(|a| a.id == id) else { return };
        let code = account.token.code_at(now);
        if self.live()
            && let Some(sequence) = winsys::copy_text(&code)
        {
            winsys::clear_clipboard_later(sequence, Duration::from_secs(CLIPBOARD_SECONDS));
        }
        self.copied = Some((id, Instant::now() + Duration::from_millis(2500)));
        // Copying a live code is the app doing its job: a good moment.
        if self.live() && self.rate.good_moment(&mut self.settings.rate, &self.version, STORE_ID) {
            self.save();
        }
        if self.quick {
            self.leave_quick_after_copy = true;
        }
    }

    fn next_hotp(&mut self, id: u64) {
        if let Some(account) = self.vault.get_mut(id)
            && let Kind::Hotp { counter } = &mut account.token.kind
        {
            *counter += 1;
        }
        self.save_vault();
    }

    // ------------------------------------------------- tray and hotkey

    fn sync_system(&mut self) {
        if !self.live() {
            return;
        }
        let tray = self.settings.close_to_tray;
        if self.registered_tray != Some(tray) {
            winsys::set_tray(tray);
            self.registered_tray = Some(tray);
        }
        let hotkey = if self.capturing_hotkey { None } else { self.settings.hotkey };
        if self.registered_hotkey != Some(hotkey) {
            winsys::set_hotkey(hotkey);
            self.registered_hotkey = Some(hotkey);
        }
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        let events: Vec<Event> = std::mem::take(&mut *self.events.lock().unwrap());
        for ev in events {
            match ev {
                Event::Hotkey => self.enter_quick(ctx),
                Event::TrayShow => {
                    if self.quick {
                        self.leave_quick(ctx, false);
                    }
                }
                Event::TrayLock => self.lock_now(),
                Event::TrayQuit => {}
            }
        }
    }

    fn enter_quick(&mut self, ctx: &egui::Context) {
        if self.quick {
            self.focus_search = true;
            return;
        }
        // Hidden in the tray before: back to the tray after a copy.
        self.quick_hide_after = !self.window_was_visible;
        self.normal_size = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
        self.quick = true;
        self.search.clear();
        self.selected = 0;
        self.focus_search = true;
        self.page = Page::List;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(QUICK_SIZE.into()));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    fn leave_quick(&mut self, ctx: &egui::Context, hide: bool) {
        if !self.quick {
            return;
        }
        self.quick = false;
        self.search.clear();
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
        if let Some(size) = self.normal_size.take() {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        if hide && self.live() {
            if self.quick_hide_after && self.settings.close_to_tray {
                winsys::hide_main_window();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
    }

    fn capture_hotkey(&mut self, ctx: &egui::Context) {
        if !self.capturing_hotkey {
            return;
        }
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, modifiers)) = pressed else { return };
        if key == Key::Escape {
            self.capturing_hotkey = false;
            self.hotkey_message = None;
            return;
        }
        let Some(vk) = keys::vk_from_key_name(key.name()) else {
            self.hotkey_message = Some(i18n::t().hotkey_bad_key.into());
            return;
        };
        let mut mods = 0;
        if modifiers.ctrl {
            mods |= keys::MOD_CONTROL;
        }
        if modifiers.alt {
            mods |= keys::MOD_ALT;
        }
        if modifiers.shift {
            mods |= keys::MOD_SHIFT;
        }
        let hotkey = Hotkey { mods, vk };
        if !hotkey.is_acceptable() {
            self.hotkey_message = Some(i18n::t().hotkey_need_mod.into());
            return;
        }
        self.settings.hotkey = Some(hotkey);
        self.capturing_hotkey = false;
        self.hotkey_message = None;
        self.save();
    }

    // --------------------------------------------------------------- UI

    fn main_ui(&mut self, ui: &mut egui::Ui) {
        if self.locked {
            self.lock_ui(ui);
            return;
        }
        let mut page = std::mem::replace(&mut self.page, Page::List);
        match &mut page {
            Page::List => self.list_ui(ui),
            Page::Add { error } => self.add_ui(ui, error),
            Page::Manual { form, more, error } => self.manual_ui(ui, form, more, error),
            Page::Review { items, source, note } => self.review_ui(ui, items, *source, note),
            Page::Edit { id, issuer, name, confirm_delete } => self.edit_ui(ui, *id, issuer, name, confirm_delete),
            Page::Qr { id } => self.qr_ui(ui, *id),
            Page::Settings => self.settings_ui(ui),
            Page::SetPin { pin, again, error } => self.set_pin_ui(ui, pin, again, error),
            Page::Export { password, again, error, saved } => self.export_ui(ui, password, again, error, saved),
            Page::Import { bytes, file_name, password, error } => self.import_ui(ui, bytes, file_name, password, error),
        }
        self.page = self.goto.take().unwrap_or(page);
    }

    fn list_ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        if self.vault.accounts.is_empty() && !self.quick {
            self.empty_ui(ui);
            return;
        }

        // Header: search, the main action, settings.
        let search_response = ui
            .horizontal(|ui| {
                // The add button grows with its words (German, Russian), so leave it that room.
                let add_text = ui.painter().layout_no_wrap(i18n::t().add_account.to_owned(), egui::FontId::new(15.0, theme::semibold()), p.on_accent).size().x;
                let add = (add_text + 52.0).max(142.0);
                let side = if self.quick { 0.0 } else { add + 8.0 + if self.lock_enabled() { 36.0 } else { 0.0 } + 36.0 };
                let width = ui.available_width() - side;
                let response = theme::search_field(ui, &mut self.search, i18n::t().search_accounts, width, p);
                if !self.quick {
                    if theme::primary_icon_button(ui, Icon::Plus, i18n::t().add_account, true, 142.0, theme::CONTROL_HEIGHT + 4.0, p)
                        .on_hover_text("Ctrl+N")
                        .clicked()
                    {
                        self.go(Page::Add { error: None });
                    }
                    if self.lock_enabled() && theme::icon_button(ui, Icon::Lock, i18n::t().lock_now_tip, p).on_hover_text(i18n::t().lock_now_tip).clicked() {
                        self.lock_now();
                    }
                    if theme::icon_button(ui, Icon::Settings, i18n::t().settings, p).on_hover_text(i18n::t().settings).clicked() {
                        self.go(Page::Settings);
                    }
                }
                response
            })
            .inner;
        if response_changed(&search_response) {
            self.selected = 0;
        }
        if self.focus_search || (ctx.memory(|m| m.focused().is_none()) && self.goto.is_none()) {
            search_response.request_focus();
            self.focus_search = false;
        }
        ui.add_space(4.0);

        if let Some(path) = &self.vault_problem {
            let text = fill(
                i18n::t().vault_problem,
                &[("file", &path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())],
            );
            theme::banner(ui, Icon::Warning, &text, p.warn, p.warn_soft);
        }
        if let Some(n) = &self.notice {
            if Instant::now() < n.until {
                let (icon, fg, bg) = if n.good { (Icon::Check, p.success, p.success_soft) } else { (Icon::Warning, p.error, p.error_soft) };
                theme::banner(ui, icon, &n.text.clone(), fg, bg);
            } else {
                self.notice = None;
            }
        }

        let rows = self.filtered();
        if self.selected != usize::MAX && !rows.is_empty() {
            self.selected = self.selected.min(rows.len() - 1);
        }
        // Keys: arrows choose, Enter copies, Alt+arrows move the account.
        let (up, down, enter, alt) = ctx.input(|i| {
            (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Enter), i.modifiers.alt)
        });
        if !rows.is_empty() {
            let sel = if self.selected == usize::MAX { 0 } else { self.selected };
            if alt && (up || down) && self.search.is_empty() && !self.quick {
                let id = self.vault.accounts[rows[sel]].id;
                self.vault.shift(id, if up { -1 } else { 1 });
                self.save_vault();
                self.selected = if up { sel.saturating_sub(1) } else { (sel + 1).min(rows.len() - 1) };
            } else if up {
                self.selected = sel.saturating_sub(1);
            } else if down {
                self.selected = (sel + 1).min(rows.len() - 1);
            }
            if enter {
                let i = if self.selected == usize::MAX { 0 } else { self.selected };
                let id = self.vault.accounts[rows[i]].id;
                self.copy(id);
            }
        }

        if rows.is_empty() {
            ui.add_space(24.0);
            theme::card_ui(ui, p, |ui| {
                ui.label(theme::card_title(i18n::t().no_match_title, p));
                theme::note(ui, &fill(i18n::t().no_match_body, &[("query", self.search.trim())]), p);
            });
            return;
        }

        let now = self.now();
        let mut action = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            theme::card(p).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                for (n, &i) in rows.iter().enumerate() {
                    if n > 0 {
                        ui.add_space(0.0);
                    }
                    let selected = n == self.selected;
                    if let Some(a) = self.row_ui(ui, i, now, selected, p) {
                        action = Some(a);
                    }
                }
            });
            if let Some(hk) = self.settings.hotkey
                && !self.quick
                && self.live()
                && !winsys::hotkey_failed()
            {
                ui.add_space(theme::CARD_GAP);
                theme::note(ui, &fill(i18n::t().hotkey_hint, &[("keys", &hk.label())]), p);
            }
            if !self.quick && self.settings.last_backup == 0 && !self.vault.accounts.is_empty() {
                ui.add_space(theme::CARD_GAP);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                    theme::paint_icon(ui.painter(), rect.center(), Icon::Warning, p.warn);
                    ui.label(egui::RichText::new(i18n::t().no_backup_yet).font(theme::small()).color(p.muted));
                    if theme::accent_link(ui, i18n::t().save_a_backup, p).clicked() {
                        self.go(Page::Export { password: String::new(), again: String::new(), error: None, saved: None });
                    }
                });
            }
        });
        match action {
            Some(RowAction::Copy(id)) => self.copy(id),
            Some(RowAction::Next(id)) => self.next_hotp(id),
            Some(RowAction::Edit(id)) => {
                if let Some(a) = self.vault.accounts.iter().find(|a| a.id == id) {
                    self.go(Page::Edit { id, issuer: a.issuer.clone(), name: a.name.clone(), confirm_delete: false });
                }
            }
            Some(RowAction::Delete(id)) => {
                if let Some(a) = self.vault.accounts.iter().find(|a| a.id == id) {
                    self.go(Page::Edit { id, issuer: a.issuer.clone(), name: a.name.clone(), confirm_delete: true });
                }
            }
            Some(RowAction::Qr(id)) => self.go(Page::Qr { id }),
            Some(RowAction::Move(id, by)) => {
                self.vault.shift(id, by);
                self.save_vault();
            }
            None => {}
        }
        if self.quick {
            ui.add_space(4.0);
        }
    }

    fn row_ui(&mut self, ui: &mut egui::Ui, index: usize, now: f64, selected: bool, p: theme::Palette) -> Option<RowAction> {
        let account = &self.vault.accounts[index];
        let id = account.id;
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), theme::ROW_HEIGHT), egui::Sense::click());
        let hovered = response.hovered();
        if hovered || selected {
            ui.painter().rect_filled(rect, 9, p.hover);
        }
        if selected {
            let bar = egui::Rect::from_min_size(rect.min + vec2(0.0, 14.0), vec2(3.0, rect.height() - 28.0));
            ui.painter().rect_filled(bar, 2, p.accent);
        }
        let letter: String = account.title().chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
        let seed = account.title().bytes().fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
        theme::avatar(ui, egui::pos2(rect.left() + 28.0, rect.center().y), &letter, seed);

        // Right side, from the edge in: menu, ring or next button, code.
        let more_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 20.0, rect.center().y), vec2(28.0, 28.0));
        let ring_c = egui::pos2(rect.right() - 52.0, rect.center().y);
        let code = account.token.code_at(now as u64);
        let remaining = account.token.remaining(now);
        let urgent = remaining.is_some_and(|(left, _)| left <= 5.0);
        let code_color = if urgent { p.warn } else { p.text };
        let grouped = otp::group_code(&code);
        let galley = ui.painter().layout_no_wrap(grouped, theme::code_font(theme::CODE_SIZE), code_color);
        let code_right = rect.right() - 74.0;
        let code_pos = egui::pos2(code_right - galley.size().x, rect.center().y - galley.size().y / 2.0);
        let code_left = code_pos.x;
        ui.painter().galley(code_pos, galley, code_color);

        let mut action = None;
        match remaining {
            Some((left, period)) => {
                let color = if urgent { p.warn } else { p.accent };
                theme::countdown_ring(ui.painter(), ring_c, 9.0, (left / period as f64) as f32, color, p);
            }
            None => {
                let r = egui::Rect::from_center_size(ring_c, vec2(28.0, 28.0));
                let next = ui.put(r, |ui: &mut egui::Ui| theme::icon_button(ui, Icon::Next, i18n::t().next_code, p)).on_hover_text(i18n::t().next_code);
                if next.clicked() {
                    action = Some(RowAction::Next(id));
                }
            }
        }

        // Title and name, cut to the room left.
        let left = rect.left() + 56.0;
        let width = (code_left - 12.0 - left).max(20.0);
        let title = theme::truncated(ui.painter(), account.title(), egui::FontId::new(theme::BODY_SIZE, theme::semibold()), p.text, width);
        let copied = self.copied.is_some_and(|(cid, until)| cid == id && Instant::now() < until);
        let sub_text = if copied { i18n::t().copied_clears.to_owned() } else { account.subtitle().to_owned() };
        let sub_color = if copied { p.success } else { p.muted };
        let sub = theme::truncated(ui.painter(), &sub_text, theme::small(), sub_color, width - if copied { 18.0 } else { 0.0 });
        let has_sub = !sub_text.is_empty();
        let spoken = [account.title(), &sub_text, &otp::group_code(&code)].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<&str>>().join(", ");
        theme::named(&response, egui::WidgetType::Button, &spoken);
        let total = title.size().y + if has_sub { sub.size().y + 1.0 } else { 0.0 };
        let top = rect.center().y - total / 2.0;
        let title_h = title.size().y;
        ui.painter().galley(egui::pos2(left, top), title, p.text);
        if has_sub {
            let mut x = left;
            if copied {
                theme::paint_icon(ui.painter(), egui::pos2(left + 6.0, top + title_h + 1.0 + sub.size().y / 2.0), Icon::Check, p.success);
                x += 18.0;
            }
            ui.painter().galley(egui::pos2(x, top + title_h + 1.0), sub, sub_color);
        }

        // The menu button shows on the row under the pointer or selected;
        // right-click opens the same menu anywhere on the row.
        let more = ui.interact(more_rect, ui.id().with(("more", id)), egui::Sense::click());
        theme::named(&more, egui::WidgetType::Button, &format!("{}: {}", account.title(), i18n::t().more));
        if more.hovered() {
            ui.painter().circle_filled(more_rect.center(), 14.0, p.track);
        }
        if hovered || selected || more.hovered() {
            theme::paint_icon(ui.painter(), more_rect.center(), Icon::More, if more.hovered() { p.text } else { p.muted });
        }
        let more = more.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(i18n::t().more);
        let menu = |ui: &mut egui::Ui| -> Option<RowAction> {
            let mut pick = None;
            if theme::menu_item(ui, Icon::Copy, i18n::t().copy_code, false, p).clicked() {
                pick = Some(RowAction::Copy(id));
            }
            if theme::menu_item(ui, Icon::Edit, i18n::t().rename, false, p).clicked() {
                pick = Some(RowAction::Edit(id));
            }
            if theme::menu_item(ui, Icon::Qr, i18n::t().show_qr_phone, false, p).clicked() {
                pick = Some(RowAction::Qr(id));
            }
            if theme::menu_item(ui, Icon::Up, i18n::t().move_up, false, p).clicked() {
                pick = Some(RowAction::Move(id, -1));
            }
            if theme::menu_item(ui, Icon::Down, i18n::t().move_down, false, p).clicked() {
                pick = Some(RowAction::Move(id, 1));
            }
            if theme::menu_item(ui, Icon::Trash, i18n::t().delete, true, p).clicked() {
                pick = Some(RowAction::Delete(id));
            }
            pick
        };
        if let Some(inner) = egui::Popup::menu(&more).show(menu)
            && inner.inner.is_some()
        {
            action = inner.inner;
        }
        if let Some(inner) = egui::Popup::context_menu(&response).show(menu)
            && inner.inner.is_some()
        {
            action = inner.inner;
        }
        if action.is_none() && response.clicked() {
            action = Some(RowAction::Copy(id));
        }
        let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(i18n::t().click_to_copy);
        action
    }

    fn empty_ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::icon_button(ui, Icon::Settings, i18n::t().settings, p).on_hover_text(i18n::t().settings).clicked() {
                    self.go(Page::Settings);
                }
            });
        });
        if let Some(path) = &self.vault_problem {
            let text = fill(
                i18n::t().vault_problem,
                &[("file", &path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())],
            );
            theme::banner(ui, Icon::Warning, &text, p.warn, p.warn_soft);
            ui.add_space(8.0);
        }
        theme::motif_codes(ui, p);
        ui.add_space(12.0);
        theme::card_ui(ui, p, |ui| {
            ui.label(theme::card_title(i18n::t().no_accounts_title, p));
            theme::text(ui, i18n::t().no_accounts_body, p);
            theme::note(ui, i18n::t().no_accounts_note, p);
        });
        ui.add_space(theme::CARD_GAP);
        theme::banner(
            ui,
            Icon::Warning,
            i18n::t().local_only_warning,
            p.warn,
            p.warn_soft,
        );
        ui.add_space(theme::CARD_GAP);
        if theme::primary_icon_button(ui, Icon::Plus, i18n::t().add_account, true, ui.available_width(), theme::PRIMARY_HEIGHT, p).clicked()
            || ui.input(|i| i.key_pressed(Key::Enter))
        {
            self.go(Page::Add { error: None });
        }
        ui.add_space(8.0);
        theme::note(ui, i18n::t().codes_note, p);
    }

    fn add_ui(&mut self, ui: &mut egui::Ui, error: &mut Option<String>) {
        let p = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        if theme::page_header(ui, i18n::t().add_an_account, p) {
            self.back_to_list();
        }
        ui.add_space(8.0);
        if let Some(e) = error.as_ref() {
            theme::banner(ui, Icon::Warning, e, p.error, p.error_soft);
            ui.add_space(4.0);
        }
        let busy = self.busy;
        if matches!(busy, Some(Busy::Scanning) | Some(Busy::Reading)) {
            theme::card_ui(ui, p, |ui| {
                let words = if busy == Some(Busy::Scanning) { i18n::t().scanning } else { i18n::t().reading_picture };
                ui.label(theme::card_title(words, p));
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
                theme::progress_track(ui.painter(), rect, None, ui.input(|i| i.time), p);
            });
            ctx.request_repaint();
            return;
        }
        ui.spacing_mut().item_spacing.y = 8.0;
        if theme::choice_tile(ui, Icon::Screen, i18n::t().scan_screen, i18n::t().scan_screen_sub, true, p).clicked() {
            *error = None;
            self.scan_screen(&ctx);
        }
        if theme::choice_tile(ui, Icon::Picture, i18n::t().open_picture, i18n::t().open_picture_sub, false, p).clicked() {
            *error = None;
            self.open_picture(&ctx, None);
        }
        if theme::choice_tile(ui, Icon::Key, i18n::t().enter_key, i18n::t().enter_key_sub, false, p).clicked() {
            self.go(Page::Manual { form: ManualForm::default(), more: false, error: None });
        }
        ui.add_space(8.0);
        theme::card_ui(ui, p, |ui| {
            ui.label(theme::card_title(i18n::t().moving_title, p));
            theme::note(ui, i18n::t().moving_body, p);
            ui.horizontal_wrapped(|ui| {
                theme::note(ui, i18n::t().have_backup, p);
                if theme::accent_link(ui, i18n::t().restore_backup, p).clicked() {
                    self.choose_backup_file();
                }
            });
        });
        ui.add_space(4.0);
        theme::note(ui, i18n::t().drop_hint, p);
    }

    fn manual_ui(&mut self, ui: &mut egui::Ui, form: &mut ManualForm, more: &mut bool, error: &mut Option<String>) {
        let p = theme::palette(ui.ctx());
        if theme::page_header(ui, i18n::t().enter_key, p) {
            self.go(Page::Add { error: None });
        }
        ui.add_space(8.0);
        let mut submit = false;
        theme::card_ui(ui, p, |ui| {
            let r = theme::field(ui, i18n::t().site_or_service, &mut form.issuer, "Northwind Mail", false, p);
            if form.issuer.is_empty() && form.name.is_empty() && form.key.is_empty() && !r.has_focus() && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            theme::field(ui, i18n::t().your_account, &mut form.name, "name@example.com", false, p);
            let key = theme::field(ui, i18n::t().setup_key, &mut form.key, "JBSW Y3DP EHPK 3PXP", false, p);
            if key.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit = true;
            }
            theme::note(ui, i18n::t().key_note, p);
        });
        ui.add_space(8.0);
        if theme::disclosure(ui, i18n::t().more_options, *more, p).clicked() {
            *more = !*more;
        }
        if *more {
            theme::card_ui(ui, p, |ui| {
                theme::note(ui, i18n::t().leave_as_is, p);
                let w = ui.available_width();
                ui.label(egui::RichText::new(i18n::t().kind_of_code).font(theme::small()).color(p.muted));
                if let Some(i) = theme::choice(ui, ui.id().with("kind"), &[i18n::t().time_based, i18n::t().counter_based], form.counter_based as usize, w, p) {
                    form.counter_based = i == 1;
                }
                ui.label(egui::RichText::new(i18n::t().digits).font(theme::small()).color(p.muted));
                if let Some(i) = theme::choice(ui, ui.id().with("digits"), &[i18n::t().digits_6, i18n::t().digits_8], form.eight_digits as usize, w, p) {
                    form.eight_digits = i == 1;
                }
                if !form.counter_based {
                    ui.label(egui::RichText::new(i18n::t().new_code_every).font(theme::small()).color(p.muted));
                    if let Some(i) = theme::choice(ui, ui.id().with("period"), &[i18n::t().seconds_30, i18n::t().seconds_60], form.period_60 as usize, w, p) {
                        form.period_60 = i == 1;
                    }
                }
                ui.label(egui::RichText::new(i18n::t().algorithm).font(theme::small()).color(p.muted));
                let at = Algorithm::ALL.iter().position(|a| *a == form.algorithm).unwrap_or(0);
                let labels: Vec<&str> = Algorithm::ALL.iter().map(|a| a.label()).collect();
                if let Some(i) = theme::choice(ui, ui.id().with("alg"), &labels, at, w, p) {
                    form.algorithm = Algorithm::ALL[i];
                }
            });
        }
        if let Some(e) = error.as_ref() {
            ui.add_space(4.0);
            theme::banner(ui, Icon::Warning, e, p.error, p.error_soft);
        }
        ui.add_space(8.0);
        if theme::primary(ui, i18n::t().add_account, true, p).clicked() {
            submit = true;
        }
        if submit {
            match form.account() {
                Ok(parsed) => {
                    let label = display_name(&parsed);
                    if self.vault.add_all([parsed]) == 0 {
                        *error = Some(i18n::t().already_in_list.into());
                    } else {
                        self.save_vault();
                        self.notify(fill(i18n::t().added_name, &[("name", &label)]), true);
                        self.back_to_list();
                    }
                }
                Err(e) => {
                    self.rate.bad_moment();
                    *error = Some(e);
                }
            }
        }
    }

    fn review_ui(&mut self, ui: &mut egui::Ui, items: &mut [ReviewItem], source: Source, note: &Option<String>) {
        let p = theme::palette(ui.ctx());
        if theme::page_header(ui, i18n::t().add_accounts, p) {
            self.back_to_list();
        }
        ui.add_space(4.0);
        let n = items.len();
        theme::text(ui, &fill(source.found_text(), &[("n", &n.to_string())]), p);
        if let Some(note) = note {
            theme::icon_note(ui, Icon::Info, note, p.accent_text, p.muted);
        }
        ui.add_space(4.0);
        let chosen = items.iter().filter(|i| i.include).count();
        let footer_h = theme::PRIMARY_HEIGHT + 16.0;
        egui::ScrollArea::vertical().max_height((ui.available_height() - footer_h).max(80.0)).auto_shrink([false, true]).show(ui, |ui| {
            theme::card(p).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, item) in items.iter_mut().enumerate() {
                    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), egui::Sense::click());
                    if response.hovered() && !item.duplicate {
                        ui.painter().rect_filled(rect, 9, p.hover);
                    }
                    if response.clicked() && !item.duplicate {
                        item.include = !item.include;
                    }
                    let title = if item.parsed.issuer.is_empty() { item.parsed.name.clone() } else { item.parsed.issuer.clone() };
                    let sub = if item.parsed.issuer.is_empty() { String::new() } else { item.parsed.name.clone() };
                    let mut spoken = if sub.is_empty() { title.clone() } else { format!("{title}, {sub}") };
                    if item.duplicate {
                        spoken = format!("{spoken}, {}", i18n::t().already_added);
                    }
                    theme::named_toggle(&response, egui::WidgetType::Checkbox, item.include && !item.duplicate, &spoken);
                    // A drawn check box at the right.
                    let box_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 22.0, rect.center().y), vec2(20.0, 20.0));
                    if item.duplicate {
                        let pill = theme::truncated(ui.painter(), i18n::t().already_added, egui::FontId::new(12.0, theme::semibold()), p.muted, 120.0);
                        let pr = egui::Rect::from_min_size(egui::pos2(rect.right() - 16.0 - pill.size().x - 20.0, rect.center().y - 12.0), vec2(pill.size().x + 20.0, 24.0));
                        ui.painter().rect_filled(pr, 12, p.track);
                        ui.painter().galley(pr.center() - pill.size() / 2.0, pill, p.muted);
                    } else {
                        let (fill, edge) = if item.include { (p.accent, p.accent) } else { (p.surface, p.border) };
                        ui.painter().rect_filled(box_rect, 5, fill);
                        ui.painter().rect_stroke(box_rect, 5, egui::Stroke::new(1.5, edge), egui::StrokeKind::Inside);
                        if item.include {
                            theme::paint_icon(ui.painter(), box_rect.center(), Icon::Check, p.on_accent);
                        }
                    }
                    let seed = title.bytes().fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
                    let letter: String = title.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_default();
                    theme::avatar(ui, egui::pos2(rect.left() + 28.0, rect.center().y), &letter, seed);
                    let left = rect.left() + 56.0;
                    let width = rect.right() - 130.0 - left;
                    let fg = if item.duplicate { p.muted } else { p.text };
                    let t = theme::truncated(ui.painter(), &title, egui::FontId::new(theme::BODY_SIZE, theme::semibold()), fg, width);
                    let s = theme::truncated(ui.painter(), &sub, theme::small(), p.muted, width);
                    let total = t.size().y + if sub.is_empty() { 0.0 } else { s.size().y + 1.0 };
                    let top = rect.center().y - total / 2.0;
                    let th = t.size().y;
                    ui.painter().galley(egui::pos2(left, top), t, fg);
                    if !sub.is_empty() {
                        ui.painter().galley(egui::pos2(left, top + th + 1.0), s, p.muted);
                    }
                    let _ = k;
                }
            });
        });
        ui.add_space(theme::CARD_GAP);
        let label = if chosen == 0 { i18n::t().choose_accounts.to_owned() } else { fill(i18n::t().add_selected, &[("n", &chosen.to_string())]) };
        if theme::primary(ui, &label, chosen > 0, p).clicked() && chosen > 0 {
            let picked: Vec<Parsed> = items.iter().filter(|i| i.include).map(|i| i.parsed.clone()).collect();
            let added = self.vault.add_all(picked);
            self.save_vault();
            self.notify(fill(i18n::t().added_n, &[("n", &added.to_string())]), true);
            self.back_to_list();
        }
    }

    fn edit_ui(&mut self, ui: &mut egui::Ui, id: u64, issuer: &mut String, name: &mut String, confirm_delete: &mut bool) {
        let p = theme::palette(ui.ctx());
        let Some(account) = self.vault.accounts.iter().find(|a| a.id == id).cloned() else {
            self.back_to_list();
            return;
        };
        if theme::page_header(ui, i18n::t().account_title, p) {
            self.back_to_list();
        }
        ui.add_space(8.0);
        if *confirm_delete {
            theme::card(p).fill(p.error_soft).stroke(egui::Stroke::new(1.0, p.error)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label(egui::RichText::new(fill(i18n::t().delete_q, &[("name", account.title())])).family(theme::semibold()).color(p.error));
                theme::text(
                    ui,
                    i18n::t().delete_warn,
                    p,
                );
                ui.horizontal(|ui| {
                    if theme::danger_button(ui, Icon::Trash, i18n::t().delete_account, p).clicked() {
                        self.vault.accounts.retain(|a| a.id != id);
                        self.save_vault();
                        self.notify(fill(i18n::t().deleted_name, &[("name", account.title())]), true);
                        self.back_to_list();
                    }
                    if theme::plain_button(ui, i18n::t().keep_it, p).clicked() {
                        *confirm_delete = false;
                    }
                });
            });
            return;
        }
        let mut save = false;
        theme::card_ui(ui, p, |ui| {
            let r = theme::field(ui, i18n::t().site_or_service, issuer, "Northwind Mail", false, p);
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                save = true;
            }
            let r = theme::field(ui, i18n::t().your_account, name, "name@example.com", false, p);
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                save = true;
            }
            let kind = match account.token.kind {
                Kind::Totp { period } => fill(i18n::t().kind_totp, &[("n", &period.to_string())]),
                Kind::Hotp { counter } => fill(i18n::t().kind_hotp, &[("n", &counter.to_string())]),
            };
            let digits = account.token.digits.to_string();
            theme::note(ui, &fill(i18n::t().detail_line, &[("kind", &kind), ("digits", &digits), ("alg", account.token.algorithm.label())]), p);
        });
        ui.add_space(theme::CARD_GAP);
        let blank = issuer.trim().is_empty() && name.trim().is_empty();
        if theme::primary(ui, i18n::t().save, !blank, p).clicked() && !blank {
            save = true;
        }
        if save && !blank {
            if let Some(a) = self.vault.get_mut(id) {
                a.issuer = issuer.trim().to_owned();
                a.name = name.trim().to_owned();
            }
            self.save_vault();
            self.back_to_list();
        }
        ui.add_space(theme::CARD_GAP);
        ui.horizontal_wrapped(|ui| {
            if theme::icon_text_button(ui, Icon::Qr, i18n::t().show_qr, p).clicked() {
                self.go(Page::Qr { id });
            }
            if theme::icon_text_button(ui, Icon::Up, i18n::t().move_up, p).clicked() {
                self.vault.shift(id, -1);
                self.save_vault();
            }
            if theme::icon_text_button(ui, Icon::Down, i18n::t().move_down, p).clicked() {
                self.vault.shift(id, 1);
                self.save_vault();
            }
            if theme::danger_button(ui, Icon::Trash, i18n::t().delete, p).clicked() {
                *confirm_delete = true;
            }
        });
    }

    fn qr_ui(&mut self, ui: &mut egui::Ui, id: u64) {
        let p = theme::palette(ui.ctx());
        let Some(account) = self.vault.accounts.iter().find(|a| a.id == id).cloned() else {
            self.back_to_list();
            return;
        };
        if theme::page_header(ui, i18n::t().move_to_phone, p) {
            self.back_to_list();
        }
        ui.add_space(8.0);
        theme::banner(
            ui,
            Icon::Warning,
            i18n::t().qr_warning,
            p.warn,
            p.warn_soft,
        );
        ui.add_space(8.0);
        theme::card_ui(ui, p, |ui| {
            ui.label(theme::card_title(&display_name(&Parsed { issuer: account.issuer.clone(), name: account.name.clone(), token: account.token.clone() }), p));
            let uri = otp::build_otpauth(&account.issuer, &account.name, &account.token);
            if let Some((side, dark)) = crate::qr::encode(&uri) {
                let size = ui.available_width().min(260.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - size) / 2.0);
                    theme::qr_code(ui, side, &dark, size);
                });
            }
            theme::note(ui, i18n::t().qr_note, p);
        });
        ui.add_space(theme::CARD_GAP);
        if theme::primary(ui, i18n::t().done, true, p).clicked() {
            self.back_to_list();
        }
    }

    fn lock_ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        let hello = self.hello_ready();
        // Ask Windows Hello once each time the codes lock, when the window
        // is in front.
        if hello && !self.hello_prompted && self.busy.is_none() && ctx.input(|i| i.viewport().focused.unwrap_or(false)) {
            self.hello_prompted = true;
            self.ask_hello(&ctx);
        }
        // Sit a little above the middle of the window.
        ui.add_space(((ui.available_height() - 300.0) * 0.4).max(8.0));
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), egui::Sense::hover());
        let c = egui::pos2(rect.left() + 36.0, rect.center().y);
        ui.painter().circle_filled(c, 34.0, p.accent_soft);
        ui.painter().circle_stroke(c, 34.0, egui::Stroke::new(1.5, p.accent));
        // A larger lock drawn from the icon, twice for weight.
        let painter = ui.painter().clone();
        for d in [vec2(0.0, 0.0)] {
            let s = 2.0;
            let body = egui::Rect::from_center_size(c + d + vec2(0.0, 5.0), vec2(12.0 * s, 9.0 * s));
            painter.rect_filled(body, 4, p.accent_text);
            let pts: Vec<egui::Pos2> = (0..=20)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 20.0);
                    c + vec2(a.cos() * 7.5, -4.0 + a.sin() * 8.0)
                })
                .collect();
            let mut shackle = vec![c + vec2(-7.5, 0.0)];
            shackle.extend(pts);
            shackle.push(c + vec2(7.5, 0.0));
            painter.add(egui::Shape::line(shackle, egui::Stroke::new(3.0, p.accent_text)));
            painter.circle_filled(c + vec2(0.0, 5.0), 2.5, p.accent_soft);
        }
        let text_left = rect.left() + 88.0;
        let t = painter.layout_no_wrap(i18n::t().codes_locked.into(), egui::FontId::new(19.0, theme::semibold()), p.text);
        let sub_text = if hello { i18n::t().unlock_sub_hello } else { i18n::t().unlock_sub_pin };
        let s = painter.layout(sub_text.into(), theme::body(), p.muted, (rect.right() - text_left - 8.0).max(120.0));
        let top = rect.center().y - (t.size().y + s.size().y + 2.0) / 2.0;
        let th = t.size().y;
        painter.galley(egui::pos2(text_left, top), t, p.text);
        painter.galley(egui::pos2(text_left, top + th + 2.0), s, p.muted);
        ui.add_space(20.0);

        let waiting = self.retry_at.map(|at| at.saturating_duration_since(Instant::now()).as_secs()).filter(|s| *s > 0);
        if self.busy == Some(Busy::Hello) {
            theme::card_ui(ui, p, |ui| {
                ui.label(theme::card_title(i18n::t().waiting_hello, p));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
                theme::progress_track(ui.painter(), r, None, ui.input(|i| i.time), p);
            });
            ctx.request_repaint();
            return;
        }
        if hello {
            if theme::primary_icon_button(ui, Icon::Fingerprint, i18n::t().unlock_hello, true, ui.available_width(), theme::PRIMARY_HEIGHT, p).clicked() {
                self.ask_hello(&ctx);
            }
            ui.add_space(theme::CARD_GAP);
        }
        theme::card_ui(ui, p, |ui| {
            ui.label(egui::RichText::new(if hello { i18n::t().or_enter_pin } else { i18n::t().pin }).font(theme::small()).color(p.muted));
            ui.add_space(-4.0);
            let mut submit = false;
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), theme::CONTROL_HEIGHT),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| {
                    ui.add_enabled_ui(waiting.is_none(), |ui| {
                        if hello && theme::plain_button(ui, i18n::t().unlock, p).clicked() {
                            submit = true;
                        }
                        let w = ui.available_width();
                        let r = theme::text_field(ui, &mut self.pin_entry, i18n::t().pin, true, w);
                        if !hello && ui.memory(|m| m.focused().is_none()) {
                            r.request_focus();
                        }
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            submit = true;
                        }
                    });
                },
            );
            if !hello {
                ui.add_space(4.0);
                if theme::primary(ui, i18n::t().unlock, waiting.is_none(), p).clicked() {
                    submit = true;
                }
            }
            if submit && !self.pin_entry.is_empty() {
                self.try_pin();
            }
            if let Some(secs) = waiting {
                theme::icon_note(ui, Icon::Warning, &fill(i18n::t().too_many_pins, &[("n", &secs.to_string())]), p.error, p.error);
                ctx.request_repaint_after(Duration::from_millis(500));
            } else if let Some(e) = &self.lock_error {
                theme::icon_note(ui, Icon::Warning, e, p.error, p.error);
            }
        });
        ui.add_space(8.0);
        if self.settings.use_hello && self.hello_available == Some(false) {
            theme::icon_note(ui, Icon::Info, i18n::t().hello_not_setup, p.muted, p.muted);
        }
        theme::icon_note(ui, Icon::Shield, i18n::t().keys_encrypted, p.accent_text, p.muted);
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        if theme::page_header(ui, i18n::t().settings, p) {
            self.back_to_list();
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::CARD_GAP;
            // Lock.
            theme::card_ui(ui, p, |ui| {
                ui.horizontal(|ui| {
                    ui.label(theme::card_title(i18n::t().lock, p));
                    if self.lock_enabled() {
                        theme::pill(ui, i18n::t().on, p.success, p.success_soft);
                    }
                });
                if !self.lock_enabled() {
                    theme::note(ui, i18n::t().lock_note, p);
                    if theme::icon_text_button(ui, Icon::Lock, i18n::t().turn_on_lock, p).clicked() {
                        self.go(Page::SetPin { pin: String::new(), again: String::new(), error: None });
                    }
                    return;
                }
                let mut use_hello = self.settings.use_hello;
                let label = egui::RichText::new(i18n::t().use_hello).color(p.text);
                if theme::checkbox(ui, &mut use_hello, label).changed() {
                    self.settings.use_hello = use_hello;
                    self.save();
                }
                if use_hello && self.hello_available == Some(false) {
                    theme::note(ui, i18n::t().hello_missing_note, p);
                }
                ui.label(egui::RichText::new(i18n::t().lock_again_after).font(theme::small()).color(p.muted));
                ui.add_space(-4.0);
                let at = LOCK_CHOICES.iter().position(|m| *m == self.settings.lock_after_minutes).unwrap_or(1);
                let t = i18n::t();
                let labels: Vec<&str> = vec![t.min_1, t.min_5, t.min_15, t.hour_1];
                if let Some(i) = theme::choice(ui, ui.id().with("lock_after"), &labels, at, ui.available_width(), p) {
                    self.settings.lock_after_minutes = LOCK_CHOICES[i];
                    self.save();
                }
                theme::note(ui, i18n::t().lock_after_note, p);
                ui.horizontal(|ui| {
                    if theme::icon_text_button(ui, Icon::Key, i18n::t().change_pin, p).clicked() {
                        self.go(Page::SetPin { pin: String::new(), again: String::new(), error: None });
                    }
                    if theme::plain_button(ui, i18n::t().turn_off_lock, p).clicked() {
                        self.vault.pin_hash = None;
                        self.save_vault();
                    }
                });
            });
            // Backup.
            theme::card_ui(ui, p, |ui| {
                ui.label(theme::card_title(i18n::t().backup, p));
                let when = import::days_ago(self.settings.last_backup, self.now() as u64);
                let never = self.settings.last_backup == 0 && !self.vault.accounts.is_empty();
                let fg = if never { p.warn } else { p.muted };
                ui.label(egui::RichText::new(fill(i18n::t().last_backup, &[("when", &when)])).font(theme::small()).color(fg));
                theme::note(ui, i18n::t().backup_note, p);
                if crate::license::paid_tier_enabled() {
                    let allowed = crate::license::backup_allowance(self.vault.accounts.len(), false);
                    if allowed < self.vault.accounts.len() {
                        theme::note(ui, &fill(i18n::t().free_backup_limit, &[("n", &allowed.to_string())]), p);
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if theme::icon_text_button(ui, Icon::Save, i18n::t().save_a_backup, p).clicked() {
                        self.go(Page::Export { password: String::new(), again: String::new(), error: None, saved: None });
                    }
                    if theme::icon_text_button(ui, Icon::Open, i18n::t().restore_backup, p).clicked() {
                        self.choose_backup_file();
                    }
                });
            });
            // Window.
            theme::card_ui(ui, p, |ui| {
                ui.label(theme::card_title(i18n::t().tray_hotkey, p));
                let mut tray = self.settings.close_to_tray;
                if theme::checkbox(ui, &mut tray, egui::RichText::new(i18n::t().keep_tray).color(p.text)).changed() {
                    self.settings.close_to_tray = tray;
                    self.save();
                }
                ui.horizontal(|ui| {
                    let mut on = self.settings.hotkey.is_some();
                    if theme::checkbox(ui, &mut on, egui::RichText::new(i18n::t().quick_hotkey).color(p.text)).changed() {
                        self.settings.hotkey = if on { Some(keys::DEFAULT_HOTKEY) } else { None };
                        self.capturing_hotkey = false;
                        self.save();
                    }
                    if let Some(hk) = self.settings.hotkey {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let text = if self.capturing_hotkey { i18n::t().press_keys.to_owned() } else { hk.label() };
                            if theme::keycap(ui, &text, self.capturing_hotkey, p).on_hover_text(i18n::t().hotkey_tip).clicked() {
                                self.capturing_hotkey = !self.capturing_hotkey;
                                self.hotkey_message = None;
                            }
                        });
                    }
                });
                if let Some(m) = &self.hotkey_message {
                    theme::icon_note(ui, Icon::Info, m, p.accent_text, p.muted);
                } else if self.settings.hotkey.is_some() && self.live() && winsys::hotkey_failed() && !self.capturing_hotkey {
                    theme::icon_note(ui, Icon::Warning, i18n::t().hotkey_conflict, p.warn, p.muted);
                } else if self.settings.hotkey.is_some() {
                    theme::note(ui, i18n::t().hotkey_note, p);
                }
            });
            // Language.
            theme::card_ui(ui, p, |ui| {
                ui.label(theme::card_title(i18n::t().language, p));
                let mut chosen = self.lang;
                egui::ComboBox::from_id_salt("language")
                    .selected_text(self.lang.name())
                    .show_ui(ui, |ui| {
                        for lang in Lang::ALL {
                            ui.selectable_value(&mut chosen, lang, lang.name());
                        }
                    });
                if chosen != self.lang {
                    self.set_language(chosen, ui.ctx());
                }
            });
            // About.
            theme::card_ui(ui, p, |ui| {
                ui.label(theme::card_title(i18n::t().about_codes, p));
                theme::note(ui, i18n::t().about_1, p);
                theme::note(ui, i18n::t().about_2, p);
            });
        });
    }

    fn set_pin_ui(&mut self, ui: &mut egui::Ui, pin: &mut String, again: &mut String, error: &mut Option<String>) {
        let p = theme::palette(ui.ctx());
        let changing = self.lock_enabled();
        if theme::page_header(ui, if changing { i18n::t().change_pin } else { i18n::t().turn_on_lock }, p) {
            self.go(Page::Settings);
        }
        ui.add_space(8.0);
        let mut submit = false;
        theme::card_ui(ui, p, |ui| {
            theme::note(ui, i18n::t().pin_note, p);
            let r = theme::field(ui, i18n::t().new_pin, pin, "", true, p);
            if pin.is_empty() && again.is_empty() && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            let r = theme::field(ui, i18n::t().type_again, again, "", true, p);
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit = true;
            }
        });
        if let Some(e) = error.as_ref() {
            ui.add_space(4.0);
            theme::banner(ui, Icon::Warning, e, p.error, p.error_soft);
        }
        ui.add_space(theme::CARD_GAP);
        let label = if changing { i18n::t().save_pin } else { i18n::t().turn_on_lock };
        if theme::primary(ui, label, true, p).clicked() {
            submit = true;
        }
        if submit {
            if !vault::pin_is_acceptable(pin) {
                *error = Some(i18n::t().pin_bad.into());
            } else if pin != again {
                *error = Some(i18n::t().pins_differ.into());
                again.clear();
            } else {
                match vault::hash_pin(pin) {
                    Some(hash) => {
                        self.vault.pin_hash = Some(hash);
                        self.save_vault();
                        self.last_activity = Instant::now();
                        pin.clear();
                        again.clear();
                        self.go(Page::Settings);
                    }
                    None => *error = Some(i18n::t().pin_failed.into()),
                }
            }
        }
    }

    fn export_ui(&mut self, ui: &mut egui::Ui, password: &mut String, again: &mut String, error: &mut Option<String>, saved: &mut Option<PathBuf>) {
        let p = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        if theme::page_header(ui, i18n::t().save_a_backup, p) {
            self.go(Page::Settings);
        }
        ui.add_space(8.0);
        if let Some(path) = saved.as_ref() {
            theme::banner(ui, Icon::Check, &fill(i18n::t().backup_saved, &[("path", &path.display().to_string())]), p.success, p.success_soft);
            ui.add_space(theme::CARD_GAP);
            theme::note(ui, i18n::t().keep_file_note, p);
            ui.add_space(theme::CARD_GAP);
            if theme::primary(ui, i18n::t().done, true, p).clicked() {
                self.back_to_list();
            }
            return;
        }
        if self.vault.accounts.is_empty() {
            theme::banner(ui, Icon::Info, i18n::t().no_accounts_to_backup, p.accent_text, p.accent_soft);
            return;
        }
        let count = crate::license::backup_allowance(self.vault.accounts.len(), false);
        let mut submit = false;
        theme::card_ui(ui, p, |ui| {
            theme::text(ui, &fill(i18n::t().backup_holds, &[("n", &count.to_string())]), p);
            let r = theme::field(ui, i18n::t().password, password, "", true, p);
            if password.is_empty() && again.is_empty() && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            let r = theme::field(ui, i18n::t().type_again, again, "", true, p);
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit = true;
            }
            theme::icon_note(
                ui,
                Icon::Warning,
                i18n::t().backup_warning,
                p.warn,
                p.muted,
            );
        });
        if let Some(e) = error.as_ref() {
            ui.add_space(4.0);
            theme::banner(ui, Icon::Warning, e, p.error, p.error_soft);
        }
        ui.add_space(theme::CARD_GAP);
        if self.busy == Some(Busy::Saving) {
            theme::card_ui(ui, p, |ui| {
                ui.label(theme::card_title(i18n::t().encrypting, p));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
                theme::progress_track(ui.painter(), r, None, ui.input(|i| i.time), p);
            });
            ctx.request_repaint();
            return;
        }
        if theme::primary_icon_button(ui, Icon::Save, i18n::t().save_backup, true, ui.available_width(), theme::PRIMARY_HEIGHT, p).clicked() {
            submit = true;
        }
        if !submit || !self.live() {
            return;
        }
        if password.chars().count() < backup::MIN_PASSWORD {
            *error = Some(fill(i18n::t().password_short, &[("n", &backup::MIN_PASSWORD.to_string())]));
            return;
        }
        if password != again {
            *error = Some(i18n::t().passwords_differ.into());
            again.clear();
            return;
        }
        let stamp = chrono_like_date(self.now() as u64);
        let Some(path) = rfd::FileDialog::new()
            .set_title(i18n::t().save_a_backup)
            .set_file_name(format!("{}.{}", fill(i18n::t().backup_file_name, &[("date", &stamp)]), backup::EXTENSION))
            .add_filter(i18n::t().backup_filter, &[backup::EXTENSION])
            .save_file()
        else {
            return;
        };
        let accounts: Vec<Account> = self.vault.accounts.iter().take(count).cloned().collect();
        let pw = std::mem::take(password);
        self.spawn(&ctx, Busy::Saving, move || {
            let result = backup::encrypt(&accounts, &pw, backup::DEFAULT_COST)
                .map_err(|e| e.to_string())
                .and_then(|bytes| {
                    std::fs::write(&path, bytes).map(|_| path).map_err(|e| fill(i18n::t().write_failed, &[("error", &e.to_string())]))
                });
            vault::wipe(pw.into_bytes());
            Done::BackupSaved(result)
        });
    }

    fn import_ui(&mut self, ui: &mut egui::Ui, bytes: &mut Vec<u8>, file_name: &str, password: &mut String, error: &mut Option<String>) {
        let p = theme::palette(ui.ctx());
        let ctx = ui.ctx().clone();
        if theme::page_header(ui, i18n::t().restore_backup, p) {
            self.back_to_list();
        }
        ui.add_space(8.0);
        let mut submit = false;
        theme::card_ui(ui, p, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                theme::paint_icon(ui.painter(), rect.center(), Icon::Shield, p.accent_text);
                ui.label(egui::RichText::new(file_name).color(p.text));
            });
            let r = theme::field(ui, i18n::t().backup_password, password, "", true, p);
            if password.is_empty() && ui.memory(|m| m.focused().is_none()) {
                r.request_focus();
            }
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit = true;
            }
            theme::note(ui, i18n::t().skipped_note, p);
        });
        if let Some(e) = error.as_ref() {
            ui.add_space(4.0);
            theme::banner(ui, Icon::Warning, e, p.error, p.error_soft);
        }
        ui.add_space(theme::CARD_GAP);
        if self.busy == Some(Busy::Opening) {
            theme::card_ui(ui, p, |ui| {
                ui.label(theme::card_title(i18n::t().opening_backup, p));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
                theme::progress_track(ui.painter(), r, None, ui.input(|i| i.time), p);
            });
            ctx.request_repaint();
            return;
        }
        if theme::primary(ui, i18n::t().open_backup, !password.is_empty(), p).clicked() {
            submit = true;
        }
        if submit && !password.is_empty() && self.busy.is_none() {
            *error = None;
            let data = bytes.clone();
            let pw = std::mem::take(password);
            self.spawn(&ctx, Busy::Opening, move || {
                let result = backup::decrypt(&data, &pw);
                vault::wipe(pw.into_bytes());
                Done::BackupOpened(result)
            });
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        let busy = self.busy.is_some();
        if self.live() && self.rate.show(ui, &mut self.settings.rate, STORE_ID, Some(self.lang.code()), busy) {
            self.save();
        }
        // The right side is laid out first, and the checkbox goes beside it
        // only if its whole label fits; a long translation gets its own row.
        let mut beside = false;
        // The row is one line high: a centred layout on its own takes all the height there is.
        let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(format!("v{}", self.version))
                    .font(theme::small())
                    .color(p.muted),
            );
            ui.add_space(8.0);
            self.feedback.link(ui);
            ui.add_space(8.0);
            let label = ui.painter().layout_no_wrap(i18n::t().auto_update.to_owned(), theme::small(), p.muted);
            let need = ui.spacing().icon_width + ui.spacing().icon_spacing + label.size().x;
            beside = need <= ui.available_width();
            if beside {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| self.auto_update_box(ui, p));
            }
        });
        if !beside {
            self.auto_update_box(ui, p);
        }
    }

    fn auto_update_box(&mut self, ui: &mut egui::Ui, p: theme::Palette) {
        let mut auto_update = self.settings.auto_update;
        let label = egui::RichText::new(i18n::t().auto_update).font(theme::small()).color(p.muted);
        if theme::checkbox(ui, &mut auto_update, label)
            .on_hover_text(i18n::t().auto_update_tip)
            .changed()
        {
            self.settings.auto_update = auto_update;
            self.save();
        }
    }

    /// Keys that work on every page, and the idle lock.
    fn global_keys(&mut self, ctx: &egui::Context) {
        let (esc, ctrl_n, ctrl_l, ctrl_f, active) = ctx.input(|i| {
            let active = i.events.iter().any(|e| {
                matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::PointerButton { .. } | egui::Event::MouseWheel { .. })
            }) || i.pointer.is_moving();
            (
                i.key_pressed(Key::Escape),
                i.modifiers.command && i.key_pressed(Key::N),
                i.modifiers.command && i.key_pressed(Key::L),
                i.modifiers.command && i.key_pressed(Key::F),
                active,
            )
        });
        let idle_limit = Duration::from_secs(self.settings.lock_after_minutes.max(1) as u64 * 60);
        if self.live() && self.lock_enabled() && !self.locked && self.last_activity.elapsed() > idle_limit {
            self.lock_now();
        }
        if active {
            self.last_activity = Instant::now();
        }
        if self.capturing_hotkey {
            return;
        }
        if self.locked {
            if esc && self.quick {
                self.leave_quick(ctx, true);
            }
            return;
        }
        if esc {
            match self.page {
                Page::List if self.quick => self.leave_quick(ctx, true),
                Page::List => {
                    self.search.clear();
                    self.selected = 0;
                }
                Page::Manual { .. } => self.page = Page::Add { error: None },
                Page::SetPin { .. } | Page::Export { .. } => self.page = Page::Settings,
                _ => {
                    self.page = Page::List;
                    self.focus_search = true;
                }
            }
        }
        if ctrl_n && !self.quick {
            self.page = Page::Add { error: None };
        }
        if ctrl_l {
            self.lock_now();
        }
        if ctrl_f && matches!(self.page, Page::List) {
            self.focus_search = true;
        }
    }

    fn dropped_files(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if files.is_empty() || self.locked || !self.live() {
            return;
        }
        for path in files.into_iter().take(1) {
            let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            if ext == backup::EXTENSION {
                self.open_backup_file(path);
            } else {
                self.page = Page::Add { error: None };
                self.open_picture(ctx, Some(path));
            }
        }
    }
}

#[derive(Clone, Copy)]
enum RowAction {
    Copy(u64),
    Next(u64),
    Edit(u64),
    Delete(u64),
    Qr(u64),
    Move(u64, isize),
}

fn response_changed(r: &egui::Response) -> bool {
    r.changed()
}

fn display_name(p: &Parsed) -> String {
    match (p.issuer.trim().is_empty(), p.name.trim().is_empty()) {
        (false, false) => format!("{} ({})", p.issuer, p.name),
        (false, true) => p.issuer.clone(),
        _ => p.name.clone(),
    }
}

/// YYYY-MM-DD for a Unix time, for backup file names (UTC; no date crate).
fn chrono_like_date(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

impl eframe::App for App {
    fn ui(&mut self, ui_root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui_root.ctx().clone();
        if let Some(scene) = self.shots.as_mut().and_then(|shots| shots.drive(&ctx, SHOT_SCENES)) {
            self.show_scene(scene);
        }
        self.poll_jobs();
        self.handle_events(&ctx);
        self.sync_system();
        self.capture_hotkey(&ctx);
        self.global_keys(&ctx);
        self.dropped_files(&ctx);
        if self.leave_quick_after_copy {
            self.leave_quick_after_copy = false;
            self.leave_quick(&ctx, true);
        }
        // Close to the tray instead of quitting.
        if ctx.input(|i| i.viewport().close_requested()) && self.live() && self.settings.close_to_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.quick {
                self.leave_quick(&ctx, false);
            }
            winsys::hide_main_window();
            self.lock_now();
        }
        self.window_was_visible = !self.live() || winsys::main_window_visible();

        let p = theme::palette(&ctx);
        egui::Panel::bottom("footer")
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::symmetric(16, 8)))
            .show(ui_root, |ui| self.footer(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::same(16)))
            .show(ui_root, |ui| self.main_ui(ui));
        self.feedback.show(&ctx, &self.version, self.shots.is_some());
        // Keep the codes and countdown rings moving.
        if !self.locked && matches!(self.page, Page::List) {
            ctx.request_repaint_after(Duration::from_millis(200));
        } else if self.lock_enabled() {
            ctx.request_repaint_after(Duration::from_secs(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_for_file_names() {
        assert_eq!(chrono_like_date(0), "1970-01-01");
        assert_eq!(chrono_like_date(951_782_400), "2000-02-29");
        assert_eq!(chrono_like_date(1_795_000_002), "2026-11-18");
    }

    #[test]
    fn display_names() {
        let t = Token { secret: vec![1], algorithm: Algorithm::Sha1, digits: 6, kind: Kind::Totp { period: 30 } };
        assert_eq!(display_name(&Parsed { issuer: "A".into(), name: "b".into(), token: t.clone() }), "A (b)");
        assert_eq!(display_name(&Parsed { issuer: "".into(), name: "b".into(), token: t }), "b");
    }
}
