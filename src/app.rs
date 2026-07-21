use crate::pdf_edit;
use crate::pdf_render::PdfRenderer;
use eframe::egui;
use lopdf::Document;
use std::path::PathBuf;

#[derive(PartialEq, Clone, Copy)]
enum Tool {
    Selection,
    AddText,
    DeletePage,
    Signature,
}

#[derive(PartialEq, Clone, Copy)]
enum SigStage {
    Idle,
    Drawing,
    Placing,
}

const PRESET_COLORS: [(&str, egui::Color32); 4] = [
    ("Noir", egui::Color32::BLACK),
    ("Rouge", egui::Color32::from_rgb(200, 30, 30)),
    ("Bleu", egui::Color32::from_rgb(20, 60, 200)),
    ("Vert", egui::Color32::from_rgb(20, 130, 60)),
];

pub struct PdfEditorApp {
    renderer: Option<PdfRenderer>,
    renderer_error: Option<String>,

    file_path: Option<PathBuf>,
    doc: Option<Document>,
    pdf_bytes: Vec<u8>,
    content_version: u64,

    current_page: usize, // 0-indexed
    page_count: usize,
    zoom: f32,

    cached_texture: Option<egui::TextureHandle>,
    cached_key: Option<(usize, u32, u64)>, // (page, zoom_bucket, content_version)

    tool: Tool,
    status: String,

    // --- Ajout de texte ---
    show_text_dialog: bool,
    pending_text_pdf_pos: Option<(f32, f32)>,
    text_input: String,
    text_font_size: f32,
    text_color_idx: usize,

    // --- Suppression de page ---
    show_delete_confirm: bool,

    // --- Signature ---
    sig_stage: SigStage,
    draw_strokes: Vec<Vec<egui::Pos2>>,
    signature_image: Option<(Vec<u8>, u32, u32)>, // RGBA, w, h
    signature_width_pt: f32,
}

impl Default for PdfEditorApp {
    fn default() -> Self {
        let (renderer, renderer_error) = match PdfRenderer::new() {
            Ok(r) => (Some(r), None),
            Err(e) => (None, Some(format!("{e:#}"))),
        };

        Self {
            renderer,
            renderer_error,
            file_path: None,
            doc: None,
            pdf_bytes: Vec::new(),
            content_version: 0,
            current_page: 0,
            page_count: 0,
            zoom: 1.3,
            cached_texture: None,
            cached_key: None,
            tool: Tool::Selection,
            status: "Ouvre un PDF pour commencer.".to_string(),
            show_text_dialog: false,
            pending_text_pdf_pos: None,
            text_input: String::new(),
            text_font_size: 14.0,
            text_color_idx: 0,
            show_delete_confirm: false,
            sig_stage: SigStage::Idle,
            draw_strokes: Vec::new(),
            signature_image: None,
            signature_width_pt: 150.0,
        }
    }
}

impl PdfEditorApp {
    fn open_file(&mut self, path: PathBuf) {
        match std::fs::read(&path) {
            Ok(bytes) => match pdf_edit::load_document(&bytes) {
                Ok(doc) => {
                    self.page_count = pdf_edit::page_count(&doc);
                    self.doc = Some(doc);
                    self.pdf_bytes = bytes;
                    self.file_path = Some(path);
                    self.current_page = 0;
                    self.content_version += 1;
                    self.cached_texture = None;
                    self.status = format!("{} page(s) chargée(s).", self.page_count);
                }
                Err(e) => {
                    self.status = format!("Erreur d'ouverture : {e:#}");
                }
            },
            Err(e) => {
                self.status = format!("Impossible de lire le fichier : {e}");
            }
        }
    }

    fn regenerate_bytes(&mut self) {
        if let Some(doc) = self.doc.as_mut() {
            match pdf_edit::save_document_to_bytes(doc) {
                Ok(bytes) => {
                    self.page_count = pdf_edit::page_count(doc);
                    self.pdf_bytes = bytes;
                    self.content_version += 1;
                    self.cached_texture = None;
                    if self.current_page >= self.page_count && self.page_count > 0 {
                        self.current_page = self.page_count - 1;
                    }
                }
                Err(e) => {
                    self.status = format!("Erreur interne PDF : {e:#}");
                }
            }
        }
    }

    fn save_as(&mut self, path: PathBuf) {
        match std::fs::write(&path, &self.pdf_bytes) {
            Ok(_) => {
                self.status = format!("Enregistré : {}", path.display());
                self.file_path = Some(path);
            }
            Err(e) => self.status = format!("Échec de l'enregistrement : {e}"),
        }
    }

    fn page_size_pts(&self) -> (f32, f32) {
        self.doc
            .as_ref()
            .and_then(|d| pdf_edit::page_size(d, self.current_page as u32 + 1).ok())
            .unwrap_or((595.0, 842.0))
    }

    fn ensure_texture(&mut self, ctx: &egui::Context) {
        if self.doc.is_none() {
            return;
        }
        let zoom_bucket = (self.zoom * 100.0) as u32;
        let key = (self.current_page, zoom_bucket, self.content_version);
        if self.cached_key == Some(key) && self.cached_texture.is_some() {
            return;
        }
        let Some(renderer) = &self.renderer else { return };
        let (pw, _ph) = self.page_size_pts();
        let target_width = (pw * self.zoom).round().clamp(200.0, 4000.0) as u16;

        match renderer.render_page_rgba(&self.pdf_bytes, self.current_page, target_width) {
            Ok((rgba, w, h)) => {
                let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                let handle = ctx.load_texture("page", image, egui::TextureOptions::LINEAR);
                self.cached_texture = Some(handle);
                self.cached_key = Some(key);
            }
            Err(e) => {
                self.status = format!("Erreur de rendu : {e:#}");
            }
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("📂 Ouvrir").clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).pick_file() {
                    self.open_file(path);
                }
            }
            if ui.button("💾 Enregistrer").clicked() {
                if let Some(path) = self.file_path.clone() {
                    self.save_as(path);
                } else {
                    self.status = "Aucun fichier ouvert.".to_string();
                }
            }
            if ui.button("💾 Enregistrer sous...").clicked() {
                if !self.pdf_bytes.is_empty() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PDF", &["pdf"])
                        .set_file_name("document.pdf")
                        .save_file()
                    {
                        self.save_as(path);
                    }
                }
            }
            ui.separator();
            ui.add_enabled_ui(self.doc.is_some(), |ui| {
                if ui.button("⟨ Page préc.").clicked() && self.current_page > 0 {
                    self.current_page -= 1;
                }
                ui.label(format!(
                    "Page {} / {}",
                    if self.page_count == 0 { 0 } else { self.current_page + 1 },
                    self.page_count
                ));
                if ui.button("Page suiv. ⟩").clicked() && self.current_page + 1 < self.page_count {
                    self.current_page += 1;
                }
            });
            ui.separator();
            ui.label("Zoom");
            ui.add(egui::Slider::new(&mut self.zoom, 0.4..=3.0).show_value(false));
        });
    }

    fn tool_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Outils");
        ui.add_enabled_ui(self.doc.is_some(), |ui| {
            if ui.selectable_label(self.tool == Tool::Selection, "🖱 Aucun (déplacement)").clicked() {
                self.tool = Tool::Selection;
            }
            if ui.selectable_label(self.tool == Tool::AddText, "🅣 Ajouter du texte").clicked() {
                self.tool = Tool::AddText;
            }
            if ui.selectable_label(self.tool == Tool::Signature, "✍ Signature").clicked() {
                self.tool = Tool::Signature;
            }
            if ui.selectable_label(self.tool == Tool::DeletePage, "🗑 Supprimer une page").clicked() {
                self.tool = Tool::DeletePage;
            }
        });

        ui.separator();

        match self.tool {
            Tool::Selection => {
                ui.label("Sélectionne un outil ci-dessus.");
            }
            Tool::AddText => {
                ui.label("Clique sur la page à l'endroit où insérer le texte.");
                ui.add(egui::Slider::new(&mut self.text_font_size, 6.0..=48.0).text("Taille"));
                ui.label("Couleur :");
                ui.horizontal(|ui| {
                    for (i, (name, color)) in PRESET_COLORS.iter().enumerate() {
                        if ui
                            .selectable_label(self.text_color_idx == i, egui::RichText::new(*name).color(*color))
                            .clicked()
                        {
                            self.text_color_idx = i;
                        }
                    }
                });
            }
            Tool::DeletePage => {
                ui.label(format!("Page actuelle : {}", self.current_page + 1));
                if ui.button("Supprimer cette page").clicked() && self.page_count > 0 {
                    self.show_delete_confirm = true;
                }
            }
            Tool::Signature => {
                if self.signature_image.is_none() {
                    if ui.button("✏ Dessiner ma signature").clicked() {
                        self.sig_stage = SigStage::Drawing;
                        self.draw_strokes.clear();
                    }
                    if ui.button("🖼 Importer une image").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Image", &["png", "jpg", "jpeg"])
                            .pick_file()
                        {
                            match image::open(&path) {
                                Ok(img) => {
                                    let rgba = img.to_rgba8();
                                    let (w, h) = rgba.dimensions();
                                    self.signature_image = Some((rgba.into_raw(), w, h));
                                    self.sig_stage = SigStage::Placing;
                                    self.status = "Clique sur la page pour placer la signature.".to_string();
                                }
                                Err(e) => self.status = format!("Image invalide : {e}"),
                            }
                        }
                    }
                } else {
                    ui.label("Signature prête.");
                    ui.add(egui::Slider::new(&mut self.signature_width_pt, 40.0..=400.0).text("Largeur (pt)"));
                    ui.label("Clique sur la page pour la placer.");
                    if ui.button("Recommencer").clicked() {
                        self.signature_image = None;
                        self.sig_stage = SigStage::Idle;
                    }
                }
            }
        }
    }

    fn page_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.ensure_texture(ctx);
        let Some(texture) = self.cached_texture.clone() else {
            ui.centered_and_justified(|ui| {
                if let Some(err) = &self.renderer_error {
                    ui.colored_label(egui::Color32::RED, format!("Moteur de rendu indisponible : {err}"));
                } else {
                    ui.label("Aucun document ouvert.");
                }
            });
            return;
        };

        egui::ScrollArea::both().show(ui, |ui| {
            let size = texture.size_vec2();
            let response = ui.add(egui::Image::new(&texture).fit_to_exact_size(size));

            if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let rel = pos - response.rect.min;
                    let (pw, ph) = self.page_size_pts();
                    let fx = (rel.x / response.rect.width()).clamp(0.0, 1.0);
                    let fy = (rel.y / response.rect.height()).clamp(0.0, 1.0);
                    let pdf_x = fx * pw;
                    let pdf_y = (1.0 - fy) * ph;

                    match self.tool {
                        Tool::AddText => {
                            self.pending_text_pdf_pos = Some((pdf_x, pdf_y));
                            self.text_input.clear();
                            self.show_text_dialog = true;
                        }
                        Tool::Signature => {
                            if let Some((rgba, w, h)) = self.signature_image.clone() {
                                let draw_h = self.signature_width_pt * (h as f32 / w as f32);
                                let page_num = self.current_page as u32 + 1;
                                if let Some(doc) = self.doc.as_mut() {
                                    let x = pdf_x - self.signature_width_pt / 2.0;
                                    let y = pdf_y - draw_h / 2.0;
                                    if let Err(e) = pdf_edit::add_image(
                                        doc,
                                        page_num,
                                        &rgba,
                                        w,
                                        h,
                                        x,
                                        y,
                                        self.signature_width_pt,
                                        draw_h,
                                    ) {
                                        self.status = format!("Erreur signature : {e:#}");
                                    } else {
                                        self.status = "Signature placée.".to_string();
                                    }
                                }
                                self.regenerate_bytes();
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
    }

    fn text_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_text_dialog {
            return;
        }
        let mut open = true;
        let mut confirmed = false;
        egui::Window::new("Ajouter du texte")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.text_input)
                        .hint_text("Texte à insérer...")
                        .desired_rows(3),
                );
                ui.horizontal(|ui| {
                    if ui.button("Ajouter").clicked() {
                        confirmed = true;
                    }
                    if ui.button("Annuler").clicked() {
                        self.show_text_dialog = false;
                    }
                });
            });

        if confirmed {
            if let (Some((x, y)), Some(doc)) = (self.pending_text_pdf_pos, self.doc.as_mut()) {
                let page_num = self.current_page as u32 + 1;
                let color = PRESET_COLORS[self.text_color_idx].1;
                let rgb = (
                    color.r() as f32 / 255.0,
                    color.g() as f32 / 255.0,
                    color.b() as f32 / 255.0,
                );
                let line_height = self.text_font_size * 1.3;
                for (i, line) in self.text_input.lines().enumerate() {
                    if line.trim().is_empty() {
                        continue;
                    }
                    let ly = y - (i as f32) * line_height;
                    if let Err(e) =
                        pdf_edit::add_text(doc, page_num, line, x, ly, self.text_font_size, rgb)
                    {
                        self.status = format!("Erreur d'ajout de texte : {e:#}");
                    }
                }
                self.status = "Texte ajouté.".to_string();
            }
            self.regenerate_bytes();
            self.show_text_dialog = false;
        }
        if !open {
            self.show_text_dialog = false;
        }
    }

    fn delete_confirm_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_delete_confirm {
            return;
        }
        egui::Window::new("Confirmer la suppression")
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("Supprimer définitivement la page {} ?", self.current_page + 1));
                ui.horizontal(|ui| {
                    if ui.button("Supprimer").clicked() {
                        if let Some(doc) = self.doc.as_mut() {
                            let page_num = self.current_page as u32 + 1;
                            if let Err(e) = pdf_edit::delete_page(doc, page_num) {
                                self.status = format!("Erreur de suppression : {e:#}");
                            } else {
                                self.status = "Page supprimée.".to_string();
                            }
                        }
                        self.regenerate_bytes();
                        self.show_delete_confirm = false;
                    }
                    if ui.button("Annuler").clicked() {
                        self.show_delete_confirm = false;
                    }
                });
            });
    }

    fn signature_drawing_window(&mut self, ctx: &egui::Context) {
        if self.sig_stage != SigStage::Drawing {
            return;
        }
        let mut open = true;
        egui::Window::new("Dessine ta signature")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                let canvas_size = egui::vec2(420.0, 180.0);
                let (response, painter) =
                    ui.allocate_painter(canvas_size, egui::Sense::click_and_drag());
                painter.rect_filled(response.rect, 4.0, egui::Color32::WHITE);
                painter.rect_stroke(response.rect, 4.0, egui::Stroke::new(1.0, egui::Color32::GRAY));

                if response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        self.draw_strokes.push(vec![pos - response.rect.min.to_vec2()]);
                    }
                } else if response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some(stroke) = self.draw_strokes.last_mut() {
                            stroke.push(pos - response.rect.min.to_vec2());
                        }
                    }
                }

                for stroke in &self.draw_strokes {
                    if stroke.len() >= 2 {
                        let pts: Vec<egui::Pos2> =
                            stroke.iter().map(|p| response.rect.min + p.to_vec2()).collect();
                        painter.add(egui::Shape::line(pts, egui::Stroke::new(2.5, egui::Color32::BLACK)));
                    }
                }

                ui.horizontal(|ui| {
                    if ui.button("Effacer").clicked() {
                        self.draw_strokes.clear();
                    }
                    if ui.button("Valider").clicked() && !self.draw_strokes.is_empty() {
                        let (rgba, w, h) = rasterize_strokes(&self.draw_strokes, canvas_size);
                        self.signature_image = Some((rgba, w, h));
                        self.sig_stage = SigStage::Placing;
                        self.status = "Clique sur la page pour placer la signature.".to_string();
                    }
                    if ui.button("Annuler").clicked() {
                        self.sig_stage = SigStage::Idle;
                        self.draw_strokes.clear();
                    }
                });
            });
        if !open {
            self.sig_stage = SigStage::Idle;
        }
    }
}

/// Convertit les traits dessinés à la souris en image RGBA (fond
/// transparent, trait noir opaque) pour intégration dans le PDF.
fn rasterize_strokes(strokes: &[Vec<egui::Pos2>], canvas_size: egui::Vec2) -> (Vec<u8>, u32, u32) {
    let w = canvas_size.x as u32;
    let h = canvas_size.y as u32;
    let mut img = image::RgbaImage::new(w, h);
    // fond transparent
    for px in img.pixels_mut() {
        *px = image::Rgba([0, 0, 0, 0]);
    }

    let radius: i32 = 2;
    for stroke in strokes {
        for pair in stroke.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let dist = a.distance(b).max(1.0);
            let steps = dist.ceil() as i32;
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                let x = a.x + (b.x - a.x) * t;
                let y = a.y + (b.y - a.y) * t;
                stamp_circle(&mut img, x as i32, y as i32, radius);
            }
        }
    }
    (img.into_raw(), w, h)
}

fn stamp_circle(img: &mut image::RgbaImage, cx: i32, cy: i32, radius: i32) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let x = cx + dx;
            let y = cy + dy;
            if x >= 0 && y >= 0 && x < w && y < h {
                img.put_pixel(x as u32, y as u32, image::Rgba([0, 0, 0, 255]));
            }
        }
    }
}

impl eframe::App for PdfEditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.add_space(4.0);
            self.toolbar(ui);
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.status);
            });
        });

        egui::SidePanel::left("tools").resizable(false).min_width(220.0).show(ctx, |ui| {
            self.tool_panel(ui);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            self.page_view(ui, ctx);
        });

        self.text_dialog(ctx);
        self.delete_confirm_dialog(ctx);
        self.signature_drawing_window(ctx);
    }
}
