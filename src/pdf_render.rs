// pdf_render.rs
// Rendu des pages PDF en bitmap RGBA pour affichage dans l'interface egui.
// On ne garde JAMAIS de PdfDocument entre deux frames (ça évite les soucis de
// lifetime avec Pdfium) : on recharge le document depuis les octets à chaque
// rendu de page. C'est un peu plus lent qu'un cache "ouvert", mais bien plus
// simple et robuste, et largement suffisant pour un usage desktop normal.

use anyhow::{anyhow, Context, Result};
use pdfium_render::prelude::*;

pub struct PdfRenderer {
    pdfium: Pdfium,
}

impl PdfRenderer {
    /// Initialise la liaison avec la bibliothèque native pdfium.
    /// Cherche d'abord une pdfium.dll/so/dylib à côté de l'exécutable, puis
    /// dans le système. Le fichier `pdfium.dll` doit être copié à côté de
    /// pdf_editor_rs.exe sur Windows (voir README).
    pub fn new() -> Result<Self> {
        let bindings = Pdfium::bind_to_library(
            Pdfium::pdfium_platform_library_name_at_path("./"),
        )
        .or_else(|_| Pdfium::bind_to_system_library())
        .context(
            "Impossible de charger pdfium. Place le fichier pdfium.dll \
             à côté de l'exécutable (voir README.md).",
        )?;
        Ok(Self {
            pdfium: Pdfium::new(bindings),
        })
    }

    pub fn page_count(&self, pdf_bytes: &[u8]) -> Result<usize> {
        let doc = self
            .pdfium
            .load_pdf_from_byte_slice(pdf_bytes, None)
            .context("Impossible d'ouvrir le PDF dans le moteur de rendu")?;
        Ok(doc.pages().len() as usize)
    }

    /// Rend une page (index 0-based) en RGBA. `target_width` contrôle la
    /// résolution du rendu (en pixels) ; la hauteur est déduite du ratio de
    /// la page.
    pub fn render_page_rgba(
        &self,
        pdf_bytes: &[u8],
        page_index: usize,
        target_width: u16,
    ) -> Result<(Vec<u8>, u32, u32)> {
        let doc = self
            .pdfium
            .load_pdf_from_byte_slice(pdf_bytes, None)
            .context("Impossible d'ouvrir le PDF dans le moteur de rendu")?;

        let page = doc
            .pages()
            .get(page_index as u16)
            .map_err(|e| anyhow!("Page {page_index} introuvable : {e}"))?;

        let target_width_px = target_width as i32;
        let config = PdfRenderConfig::new()
            .set_target_width(target_width_px)
            .set_maximum_height(target_width_px.saturating_mul(4));

        let bitmap = page
            .render_with_config(&config)
            .context("Échec du rendu de la page")?;

        let width = bitmap.width().max(0) as u32;
        let height = bitmap.height().max(0) as u32;
        let rgba = bitmap.as_rgba_bytes();

        Ok((rgba, width, height))
    }
}
