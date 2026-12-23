//! Project Lab : installe, met à jour et lance les applications du projet.
#![windows_subsystem = "windows"]

mod apps;

use apps::{APPS, App, HUB, Installed, Release, is_newer};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Rect, Response, RichText, Sense, Stroke, TextureHandle, Ui, pos2, vec2,
};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

const BACKGROUND: Color32 = Color32::from_rgb(0x0c, 0x0a, 0x14);
const PANEL: Color32 = Color32::from_rgb(0x16, 0x14, 0x1d);
const CARD: Color32 = Color32::from_rgb(0x24, 0x23, 0x2c);
const TEXT: Color32 = Color32::from_rgb(0xf0, 0xf0, 0xf1);
const WEAK: Color32 = Color32::from_rgb(0xa3, 0xa1, 0xad);
const ACCENT: Color32 = Color32::from_rgb(0xa7, 0x8b, 0xfa);
const UPDATE: Color32 = Color32::from_rgb(0xf5, 0xc5, 0x42);
const ERROR: Color32 = Color32::from_rgb(0xff, 0x7b, 0x7b);

const DISCORD: &str = "https://discord.gg/u7thkYxHq4";
const SIDEBAR: f32 = 72.0;

/// Glyphes de « Segoe MDL2 Assets », fournie avec Windows 10 et 11.
const ICON_REFRESH: &str = "\u{E72C}";
const ICON_TRASH: &str = "\u{E74D}";

enum Event {
    Releases(&'static str, Result<Vec<Release>, String>),
    Progress(usize, f32),
    Installing(usize),
    Done(usize, Result<(), String>),
}

#[derive(Clone, Copy)]
enum Job {
    Downloading(f32),
    Installing,
}

struct Entry {
    app: &'static App,
    icon: TextureHandle,
    installed: Option<Installed>,
    /// Versions qui contiennent l'installateur, la plus récente d'abord. `None` : pas encore reçues.
    releases: Option<Result<Vec<Release>, String>>,
    job: Option<Job>,
    error: Option<String>,
}

impl Entry {
    fn latest(&self) -> Option<&Release> {
        self.releases.as_ref()?.as_ref().ok()?.first()
    }

    /// Version publiée plus récente que `current`.
    fn update(&self, current: &str) -> Option<&Release> {
        self.latest().filter(|r| is_newer(r.version(), current))
    }

    fn has_update(&self) -> bool {
        self.installed
            .as_ref()
            .is_some_and(|i| self.update(&i.version).is_some())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Overview,
    Notes,
}

/// Rang du hub dans `Hub::entries`, après les applications.
const HUB_ENTRY: usize = APPS.len();

struct Hub {
    entries: Vec<Entry>,
    backgrounds: [TextureHandle; APPS.len()],
    discord: TextureHandle,
    selected: usize,
    tab: Tab,
    popup_closed: bool,
    sender: Sender<Event>,
    receiver: Receiver<Event>,
}

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/hub.png"));
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1266.0, 747.0])
        .with_min_inner_size([860.0, 560.0]);
    if let Ok(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "Project Lab",
        options,
        Box::new(|cc| Ok(Box::new(Hub::new(&cc.egui_ctx)?))),
    );
    if let Err(e) = &result {
        rfd::MessageDialog::new()
            .set_title("Project Lab")
            .set_description(format!("Démarrage impossible : {e}"))
            .show();
    }
    result
}

fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Result<TextureHandle, String> {
    let image = image::load_from_memory(bytes)
        .map_err(|e| format!("{name} : {e}"))?
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &image);
    let options = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
    Ok(ctx.load_texture(name, image, options))
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn glyph(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.override_text_color = Some(TEXT);
        v.panel_fill = BACKGROUND;
        v.window_fill = PANEL;
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.weak_bg_fill = CARD;
            w.corner_radius = CornerRadius::same(8);
        }
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, WEAK);
    });

    let windows = std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into());
    let mut fonts = FontDefinitions::default();
    let base = fonts.families[&FontFamily::Proportional].clone();
    for (family, file) in [
        (FontFamily::Proportional, "segoeui.ttf"),
        (FontFamily::Name("bold".into()), "segoeuib.ttf"),
        (FontFamily::Name("icons".into()), "segmdl2.ttf"),
    ] {
        let mut names = base.clone();
        if let Ok(bytes) = std::fs::read(Path::new(&windows).join("Fonts").join(file)) {
            let data = Arc::new(FontData::from_owned(bytes));
            fonts.font_data.insert(file.into(), data);
            names.insert(0, file.into());
        }
        fonts.families.insert(family, names);
    }
    ctx.set_fonts(fonts);
}

impl Hub {
    fn new(ctx: &egui::Context) -> Result<Self, String> {
        style(ctx);
        let entry = |app, bytes: &[u8]| -> Result<Entry, String> {
            Ok(Entry {
                app,
                icon: texture(ctx, app.name, bytes)?,
                installed: None,
                releases: None,
                job: None,
                error: None,
            })
        };
        let entries = vec![
            entry(&APPS[0], include_bytes!("../assets/track-anything.png"))?,
            entry(&APPS[1], include_bytes!("../assets/gamarium.ico"))?,
            entry(&HUB, include_bytes!("../assets/hub.png"))?,
        ];
        let (sender, receiver) = channel();
        let mut hub = Self {
            entries,
            backgrounds: [
                texture(
                    ctx,
                    "fond Track Anything",
                    include_bytes!("../assets/track-anything-fond.jpg"),
                )?,
                texture(
                    ctx,
                    "fond Gamarium",
                    include_bytes!("../assets/gamarium-fond.jpg"),
                )?,
            ],
            discord: texture(ctx, "Discord", include_bytes!("../assets/discord.png"))?,
            selected: 0,
            tab: Tab::Overview,
            popup_closed: false,
            sender,
            receiver,
        };
        hub.refresh(ctx);
        Ok(hub)
    }

    fn read_installed(&mut self) {
        for entry in &mut self.entries {
            entry.installed = apps::installed(entry.app);
        }
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        self.read_installed();
        let mut repos: Vec<_> = self.entries.iter().map(|e| e.app.repo).collect();
        repos.sort();
        repos.dedup();
        for entry in &mut self.entries {
            entry.releases = None;
        }
        for repo in repos {
            let (sender, ctx) = (self.sender.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = sender.send(Event::Releases(repo, apps::releases(repo)));
                ctx.request_repaint();
            });
        }
    }

    fn start_install(&mut self, index: usize, ctx: &egui::Context) {
        let entry = &mut self.entries[index];
        let Some(asset) = entry.latest().and_then(|r| r.asset(entry.app)).cloned() else {
            return;
        };
        entry.job = Some(Job::Downloading(0.0));
        entry.error = None;
        let (sender, ctx) = (self.sender.clone(), ctx.clone());
        std::thread::spawn(move || {
            let send = |event| {
                let _ = sender.send(event);
                ctx.request_repaint();
            };
            let result = apps::download(&asset, |p| send(Event::Progress(index, p)));
            let result = result.and_then(|path| {
                send(Event::Installing(index));
                if index == HUB_ENTRY {
                    apps::install_hub(&path)
                } else {
                    apps::install(&path)
                }
            });
            send(Event::Done(index, result));
        });
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                Event::Releases(repo, result) => {
                    for entry in self.entries.iter_mut().filter(|e| e.app.repo == repo) {
                        entry.releases = Some(result.clone().map(|mut list| {
                            list.retain(|r| r.asset(entry.app).is_some());
                            list
                        }));
                    }
                }
                Event::Progress(i, p) => self.entries[i].job = Some(Job::Downloading(p)),
                Event::Installing(i) => self.entries[i].job = Some(Job::Installing),
                Event::Done(i, result) => {
                    if i == HUB_ENTRY && result.is_ok() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    self.entries[i].job = None;
                    self.entries[i].error = result.err();
                    self.read_installed();
                }
            }
        }
        // Une désinstallation ou une mise à jour a pu se faire hors du hub.
        let focused = |e: &egui::Event| matches!(e, egui::Event::WindowFocused(true));
        if ctx.input(|i| i.events.iter().any(focused)) {
            self.read_installed();
        }
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.vertical_centered(|ui| {
            ui.add_space(14.0);
            ui.add(egui::Image::new(&self.entries[HUB_ENTRY].icon).fit_to_exact_size(vec2(38.0, 38.0)))
                .on_hover_text(format!("Project Lab {}", env!("CARGO_PKG_VERSION")));
            ui.add_space(4.0);
            ui.separator();
            for i in 0..APPS.len() {
                if self.app_icon(ui, i).clicked() {
                    self.selected = i;
                }
            }
        });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
            ui.add_space(14.0);
            let (rect, response) = side_button(ui, "Rejoindre le Discord");
            egui::Image::new(&self.discord)
                .tint(if response.hovered() { TEXT } else { WEAK })
                .paint_at(ui, Rect::from_center_size(rect.center(), vec2(22.0, 22.0)));
            if response.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(DISCORD));
            }
            let (rect, response) = side_button(ui, "Rechercher des mises à jour");
            let color = if response.hovered() { TEXT } else { WEAK };
            ui.painter()
                .text(rect.center(), Align2::CENTER_CENTER, ICON_REFRESH, glyph(18.0), color);
            if response.clicked() {
                self.refresh(ui.ctx());
            }
        });
    }

    fn app_icon(&self, ui: &mut Ui, index: usize) -> Response {
        let entry = &self.entries[index];
        let selected = self.selected == index;
        let (rect, response) = side_button(ui, entry.app.name);
        let lit = selected || response.hovered();
        if selected {
            let bar = Rect::from_center_size(
                pos2(ui.max_rect().left() + 2.0, rect.center().y),
                vec2(4.0, 30.0),
            );
            ui.painter().rect_filled(bar, 2, ACCENT);
        }
        egui::Image::new(&entry.icon)
            .tint(Color32::from_gray(if lit { 255 } else { 110 }))
            .paint_at(ui, Rect::from_center_size(rect.center(), vec2(36.0, 36.0)));
        if entry.has_update() {
            let dot = rect.right_top() + vec2(-6.0, 6.0);
            ui.painter().circle(dot, 5.0, UPDATE, Stroke::new(2.0, PANEL));
        }
        response
    }

    fn paint_background(&self, ui: &Ui, rect: Rect) {
        let texture = &self.backgrounds[self.selected];
        let size = texture.resolution_vec2();
        // Remplit la zone sans déformer, bord droit toujours visible.
        let part = rect.size() / (rect.width() / size.x).max(rect.height() / size.y) / size;
        let uv = Rect::from_min_size(pos2(1.0 - part.x, (1.0 - part.y) / 2.0), part);
        egui::Image::new(texture).uv(uv).paint_at(ui, rect);

        let mut mesh = egui::Mesh::default();
        let stops = if self.tab == Tab::Overview {
            [(0.0, 255), (0.38, 245), (0.55, 170), (1.0, 20)]
        } else {
            [(0.0, 245), (0.38, 245), (0.55, 240), (1.0, 225)]
        };
        for (i, (x, alpha)) in stops.into_iter().enumerate() {
            let x = egui::lerp(rect.x_range(), x);
            let [r, g, b, _] = BACKGROUND.to_array();
            let color = Color32::from_rgba_unmultiplied(r, g, b, alpha);
            mesh.colored_vertex(pos2(x, rect.top()), color);
            mesh.colored_vertex(pos2(x, rect.bottom()), color);
            if i > 0 {
                let n = i as u32 * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        ui.painter().add(mesh);
    }

    fn tabs(&mut self, ui: &mut Ui, rect: Rect) {
        let bar = Rect::from_center_size(pos2(rect.center().x, rect.top() + 34.0), vec2(290.0, 40.0));
        ui.painter().rect_filled(bar, 8, PANEL);
        let (left, right) = bar.split_left_right_at_fraction(0.42);
        for (tab, label, area) in [
            (Tab::Overview, "Aperçu", left),
            (Tab::Notes, "Notes de version", right),
        ] {
            let response = ui.interact(area, ui.scope_id().with(label), Sense::click());
            let selected = self.tab == tab;
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::accesskit::Role::Tab, true, selected, label)
            });
            let lit = selected || response.hovered() || response.has_focus();
            let color = if lit { TEXT } else { WEAK };
            let text = ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                label,
                bold(14.0),
                color,
            );
            if selected {
                let line = Rect::from_min_max(
                    pos2(text.left(), bar.bottom() - 4.0),
                    pos2(text.right(), bar.bottom() - 2.0),
                );
                ui.painter().rect_filled(line, 1, ACCENT);
            }
            if response.clicked() {
                self.tab = tab;
            }
        }
    }

    fn overview(&mut self, ui: &mut Ui) {
        let index = self.selected;
        let entry = &self.entries[index];
        let app = entry.app;
        ui.add_space((ui.available_height() * 0.5 - 170.0).max(0.0));
        ui.label(RichText::new(app.name).font(bold(60.0)));
        ui.add_space(6.0);
        ui.label(RichText::new(app.tagline).font(bold(20.0)));
        ui.add_space(4.0);
        ui.label(RichText::new(app.description).size(16.0).color(WEAK));
        ui.add_space(26.0);

        let mut install = false;
        let mut launch = false;
        let mut uninstall = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            match entry.job {
                Some(Job::Downloading(p)) => {
                    progress(ui, p, &format!("Téléchargement {:.0} %", p * 100.0));
                }
                Some(Job::Installing) => progress(ui, 1.0, "Installation…"),
                None => {
                    let update = entry.has_update();
                    if update {
                        install = main_button(ui, "METTRE À JOUR", true);
                    } else if entry.installed.is_some() {
                        launch = main_button(ui, "LANCER", true);
                    } else {
                        let ready = entry.latest().is_some();
                        let soon = matches!(&entry.releases, Some(Ok(list)) if list.is_empty());
                        let label = if soon { "BIENTÔT DISPONIBLE" } else { "INSTALLER" };
                        install = main_button(ui, label, ready);
                    }
                    if update {
                        let text = RichText::new("Lancer").font(bold(15.0));
                        launch = ui
                            .add(egui::Button::new(text).min_size(vec2(96.0, 54.0)))
                            .clicked();
                    }
                    if entry.installed.is_some() {
                        let text = RichText::new(ICON_TRASH).font(glyph(18.0)).color(WEAK);
                        let button = egui::Button::new(text).min_size(vec2(54.0, 54.0));
                        let response = ui.add(button).on_hover_text("Désinstaller");
                        response.widget_info(|| {
                            let kind = egui::accesskit::Role::Button;
                            egui::WidgetInfo::labeled(kind, true, "Désinstaller")
                        });
                        uninstall = response.clicked();
                    }
                }
            }
        });
        ui.add_space(14.0);
        self.status(ui, entry);

        if install {
            self.start_install(index, ui.ctx());
        }
        let entry = &mut self.entries[index];
        if let Some(installed) = &entry.installed {
            if launch {
                entry.error = installed.launch(app).err();
            } else if uninstall {
                entry.error = installed.uninstall().err();
            }
        }
    }

    fn status(&self, ui: &mut Ui, entry: &Entry) {
        let failure = match &entry.releases {
            Some(Err(e)) => Some(e),
            _ => None,
        };
        if let Some(error) = entry.error.as_ref().or(failure) {
            ui.label(RichText::new(error).color(ERROR));
        }
        let latest = entry.latest();
        let size = latest
            .and_then(|r| r.asset(entry.app))
            .map_or(0, |a| a.size / 1_000_000);
        let (text, color) = match (&entry.installed, latest) {
            (Some(i), Some(l)) if entry.has_update() => (
                format!("Mise à jour disponible : {} → {} ({size} Mo)", i.version, l.version()),
                UPDATE,
            ),
            (Some(i), Some(_)) => (format!("Version {}, à jour", i.version), WEAK),
            (Some(i), None) => (format!("Version {}", i.version), WEAK),
            (None, Some(l)) => (
                format!("Version {} ({size} Mo), Windows 10 et 11", l.version()),
                WEAK,
            ),
            (None, None) if entry.releases.is_none() => {
                ("Recherche de la dernière version…".into(), WEAK)
            }
            (None, None) => return,
        };
        ui.label(RichText::new(text).color(color));
    }

    fn notes(&self, ui: &mut Ui) {
        let entry = &self.entries[self.selected];
        ui.label(RichText::new(format!("Notes de version de {}", entry.app.name)).font(bold(26.0)));
        ui.add_space(12.0);
        let releases = match &entry.releases {
            None => {
                ui.label(RichText::new("Chargement…").color(WEAK));
                return;
            }
            Some(Err(e)) => {
                ui.label(RichText::new(e).color(ERROR));
                return;
            }
            Some(Ok(list)) if list.is_empty() => {
                ui.label(RichText::new("Aucune version publiée pour l'instant.").color(WEAK));
                return;
            }
            Some(Ok(list)) => list,
        };
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for release in releases {
                    ui.horizontal(|ui| {
                        let version = format!("Version {}", release.version());
                        ui.label(RichText::new(version).font(bold(18.0)).color(ACCENT));
                        ui.label(RichText::new(date(&release.published_at)).color(WEAK));
                    });
                    for line in plain(release.body.as_deref().unwrap_or_default()) {
                        ui.horizontal_top(|ui| match line.strip_prefix("- ") {
                            Some(point) => {
                                ui.label(RichText::new("•").size(15.0).color(ACCENT));
                                ui.add(egui::Label::new(RichText::new(point).size(15.0)).wrap());
                            }
                            None => {
                                ui.add(egui::Label::new(RichText::new(line).font(bold(15.0))).wrap());
                            }
                        });
                    }
                    ui.add_space(22.0);
                }
            });
    }

    /// Fenêtre « Mise à jour du hub disponible », en bas à droite.
    fn hub_update(&mut self, ctx: &egui::Context) {
        let entry = &self.entries[HUB_ENTRY];
        let Some(release) = entry.update(env!("CARGO_PKG_VERSION")) else {
            return;
        };
        if self.popup_closed {
            return;
        }
        let mut install = false;
        let mut close = false;
        egui::Window::new("hub")
            .title_bar(false)
            .resizable(false)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-14.0, -14.0))
            .frame(Frame::new().fill(PANEL).corner_radius(10).inner_margin(16))
            .show(ctx, |ui| {
                ui.set_width(248.0);
                ui.label(RichText::new("Mise à jour du hub disponible").font(bold(16.0)));
                ui.label(RichText::new(format!("Version {}", release.version())).color(WEAK));
                if let Some(error) = &entry.error {
                    ui.label(RichText::new(error).color(ERROR));
                }
                ui.add_space(6.0);
                match entry.job {
                    Some(Job::Downloading(p)) => {
                        progress(ui, p, &format!("Téléchargement {:.0} %", p * 100.0));
                    }
                    Some(Job::Installing) => progress(ui, 1.0, "Redémarrage…"),
                    None => {
                        // Mise en ligne : sinon le texte du bouton est collé à gauche.
                        ui.horizontal(|ui| install = main_button(ui, "METTRE À JOUR", true));
                        close = ui.button("Plus tard").clicked();
                    }
                }
            });
        self.popup_closed = close;
        if install {
            self.start_install(HUB_ENTRY, ctx);
        }
    }
}

fn side_button(ui: &mut Ui, label: &str) -> (Rect, Response) {
    let (rect, response) = ui.allocate_exact_size(vec2(52.0, 48.0), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, label)
    });
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 10, CARD);
    }
    (rect, response.on_hover_text(label))
}

fn main_button(ui: &mut Ui, label: &str, enabled: bool) -> bool {
    let text = RichText::new(label).font(bold(17.0)).color(BACKGROUND);
    let button = egui::Button::new(text)
        .fill(ACCENT)
        .corner_radius(8)
        .min_size(vec2(248.0, 54.0));
    ui.add_enabled(enabled, button).clicked()
}

fn progress(ui: &mut Ui, value: f32, label: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(248.0, 54.0), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::ProgressIndicator, true, label)
    });
    let painter = ui.painter();
    painter.rect_filled(rect, 8, CARD);
    let mut done = rect;
    done.set_width(rect.width() * value.clamp(0.0, 1.0));
    painter
        .with_clip_rect(done)
        .rect_filled(rect, 8, ACCENT.gamma_multiply(0.45));
    painter.text(rect.center(), Align2::CENTER_CENTER, label, bold(15.0), TEXT);
}

/// `2026-12-23T15:00:00Z` donne `23/12/2026`.
fn date(iso: &str) -> String {
    let mut parts: Vec<&str> = iso.split('T').next().unwrap_or_default().split('-').collect();
    parts.reverse();
    parts.join("/")
}

/// Lignes des notes sans émojis ni marques Markdown, que la police n'affiche pas.
fn plain(notes: &str) -> Vec<String> {
    let emoji = |c: char| matches!(c as u32, 0x2300..=0x2BFF | 0xFE0F | 0x200D | 0x1F000..);
    notes
        .lines()
        .map(|line| {
            let line: String = line.replace("**", "").replace('`', "");
            let line: String = line.chars().filter(|&c| !emoji(c)).collect();
            let line = line.trim().trim_start_matches('#').trim();
            match line.strip_prefix("- ") {
                Some(point) => format!("- {}", point.trim()),
                None => line.to_string(),
            }
        })
        .filter(|line| !line.is_empty())
        .collect()
}

impl eframe::App for Hub {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.receive(ui.ctx());
        egui::Panel::left("sidebar")
            .exact_size(SIDEBAR)
            .resizable(false)
            .frame(Frame::new().fill(PANEL))
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let rect = ui.max_rect();
            self.paint_background(ui, rect);
            self.tabs(ui, rect);
            let mut area = rect.shrink2(vec2(56.0, 0.0));
            area.min.y += 76.0;
            area.max.y -= 20.0;
            if self.tab == Tab::Overview {
                area.set_width(area.width().min(500.0));
            } else {
                area.set_width(area.width().min(860.0));
            }
            ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| match self.tab {
                Tab::Overview => self.overview(ui),
                Tab::Notes => self.notes(ui),
            });
        });
        self.hub_update(ui.ctx());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_lose_emojis_and_markdown() {
        assert_eq!(
            plain("🎚️ Un titre\n\n- **Son** : ok\n- 📌 À savoir : `x`"),
            ["Un titre", "- Son : ok", "- À savoir : x"]
        );
        assert_eq!(date("2026-12-23T15:00:00Z"), "23/12/2026");
    }
}
