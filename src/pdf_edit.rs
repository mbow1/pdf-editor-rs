// pdf_edit.rs
// Toutes les opérations qui MODIFIENT le PDF (source de vérité = lopdf::Document).
// Le rendu (affichage) est fait séparément via pdfium (voir pdf_render.rs) :
// après chaque édition, on ré-exporte les octets du document lopdf et on les
// recharge dans pdfium pour rafraîchir l'aperçu. Ça évite toute divergence
// entre "ce qu'on voit" et "ce qu'on va sauvegarder".

use anyhow::{anyhow, Context, Result};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, ObjectId, Stream, StringFormat};
use std::collections::BTreeMap;

/// Charge un document PDF depuis des octets bruts.
pub fn load_document(bytes: &[u8]) -> Result<Document> {
    Document::load_mem(bytes).context("Impossible de lire le fichier PDF (fichier corrompu ?)")
}

/// Sérialise le document en octets, prêt à être écrit sur disque.
pub fn save_document_to_bytes(doc: &mut Document) -> Result<Vec<u8>> {
    let mut buffer = Vec::new();
    doc.save_to(&mut buffer)
        .context("Échec de l'enregistrement du PDF")?;
    Ok(buffer)
}

/// Retourne la liste des numéros de page (1-indexés), dans l'ordre.
pub fn page_numbers(doc: &Document) -> Vec<u32> {
    doc.get_pages().keys().copied().collect()
}

pub fn page_count(doc: &Document) -> usize {
    doc.get_pages().len()
}

/// Récupère les dimensions (largeur, hauteur) en points PDF d'une page (1-indexée).
pub fn page_size(doc: &Document, page_number: u32) -> Result<(f32, f32)> {
    let pages = doc.get_pages();
    let page_id = *pages
        .get(&page_number)
        .ok_or_else(|| anyhow!("Page {page_number} introuvable"))?;

    // MediaBox peut être hérité depuis un nœud parent de l'arbre des pages.
    let media_box = get_inherited_media_box(doc, page_id)?;
    let w = media_box[2] - media_box[0];
    let h = media_box[3] - media_box[1];
    Ok((w, h))
}

fn get_inherited_media_box(doc: &Document, page_id: ObjectId) -> Result<[f32; 4]> {
    let mut current = Some(page_id);
    while let Some(id) = current {
        let dict = doc.get_dictionary(id)?;
        if let Ok(mb) = dict.get(b"MediaBox").and_then(Object::as_array) {
            let vals: Vec<f32> = mb
                .iter()
                .map(|o| o.as_float().unwrap_or_else(|_| o.as_i64().unwrap_or(0) as f32))
                .collect();
            if vals.len() == 4 {
                return Ok([vals[0], vals[1], vals[2], vals[3]]);
            }
        }
        current = dict
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok());
    }
    // Défaut : A4 en points (595 x 842)
    Ok([0.0, 0.0, 595.0, 842.0])
}

/// Supprime une page (numéro 1-indexé) du document.
pub fn delete_page(doc: &mut Document, page_number: u32) -> Result<()> {
    if !doc.get_pages().contains_key(&page_number) {
        return Err(anyhow!("Page {page_number} introuvable"));
    }
    doc.delete_pages(&[page_number]);
    doc.renumber_objects();
    doc.compress();
    Ok(())
}

/// Ajoute une chaîne de texte sur une page, à la position (x, y) exprimée en
/// points PDF, origine en bas à gauche de la page.
pub fn add_text(
    doc: &mut Document,
    page_number: u32,
    text: &str,
    x: f32,
    y: f32,
    font_size: f32,
    rgb_color: (f32, f32, f32),
) -> Result<()> {
    let pages = doc.get_pages();
    let page_id = *pages
        .get(&page_number)
        .ok_or_else(|| anyhow!("Page {page_number} introuvable"))?;

    let font_id = ensure_helvetica_font(doc, page_id)?;

    let content = Content {
        operations: vec![
            Operation::new("q", vec![]),
            Operation::new(
                "rg",
                vec![rgb_color.0.into(), rgb_color.1.into(), rgb_color.2.into()],
            ),
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec![font_id.clone().into(), font_size.into()]),
            Operation::new("Td", vec![x.into(), y.into()]),
            Operation::new(
                "Tj",
                vec![Object::String(text.as_bytes().to_vec(), StringFormat::Literal)],
            ),
            Operation::new("ET", vec![]),
            Operation::new("Q", vec![]),
        ],
    };
    append_content_stream(doc, page_id, content)?;
    Ok(())
}

/// S'assure que la page a bien une ressource de police Helvetica (police
/// standard PDF, non embarquée : légère et toujours disponible). Retourne le
/// nom de la ressource, ex "F_Helv".
fn ensure_helvetica_font(doc: &mut Document, page_id: ObjectId) -> Result<String> {
    const FONT_NAME: &str = "F_Helv";

    let page_dict = doc.get_dictionary(page_id)?.clone();
    let resources_id = match page_dict.get(b"Resources") {
        Ok(Object::Reference(id)) => *id,
        Ok(Object::Dictionary(_)) | Err(_) => {
            // Resources inline ou absentes : on en crée un objet séparé référencé.
            let dict = page_dict
                .get(b"Resources")
                .and_then(|o| o.as_dict())
                .cloned()
                .unwrap_or_default();
            let id = doc.add_object(Object::Dictionary(dict));
            let page_dict_mut = doc.get_dictionary_mut(page_id)?;
            page_dict_mut.set("Resources", Object::Reference(id));
            id
        }
        _ => return Err(anyhow!("Type de Resources inattendu")),
    };

    let resources_dict = doc.get_dictionary_mut(resources_id)?;
    let already_has_font = resources_dict
        .get(b"Font")
        .and_then(|o| o.as_dict())
        .map(|d| d.has(FONT_NAME.as_bytes()))
        .unwrap_or(false);

    if !already_has_font {
        let font_dict_obj = dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        };
        let font_id = doc.add_object(Object::Dictionary(font_dict_obj));

        let resources_dict = doc.get_dictionary_mut(resources_id)?;
        let mut font_map = resources_dict
            .get(b"Font")
            .and_then(|o| o.as_dict())
            .cloned()
            .unwrap_or_default();
        font_map.set(FONT_NAME, Object::Reference(font_id));
        resources_dict.set("Font", Object::Dictionary(font_map));
    }

    Ok(FONT_NAME.to_string())
}

/// Ajoute une image (ex. signature manuscrite, format PNG décodé en RGBA) sur
/// une page, positionnée en (x, y) [coin bas-gauche] avec une largeur/hauteur
/// données, en points PDF.
pub fn add_image(
    doc: &mut Document,
    page_number: u32,
    rgba: &[u8],
    img_w: u32,
    img_h: u32,
    x: f32,
    y: f32,
    draw_w: f32,
    draw_h: f32,
) -> Result<()> {
    let pages = doc.get_pages();
    let page_id = *pages
        .get(&page_number)
        .ok_or_else(|| anyhow!("Page {page_number} introuvable"))?;

    // Sépare les canaux couleur (RGB) et alpha (utilisé comme SMask pour la
    // transparence, ce qui permet une signature "détourée" sur fond blanc).
    let mut rgb = Vec::with_capacity((img_w * img_h * 3) as usize);
    let mut alpha = Vec::with_capacity((img_w * img_h) as usize);
    for px in rgba.chunks_exact(4) {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
        alpha.push(px[3]);
    }

    let smask_dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => img_w as i64,
        "Height" => img_h as i64,
        "ColorSpace" => "DeviceGray",
        "BitsPerComponent" => 8,
    };
    let smask_stream = Stream::new(smask_dict, alpha);
    let smask_id = doc.add_object(smask_stream);

    let image_dict = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => img_w as i64,
        "Height" => img_h as i64,
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
        "SMask" => Object::Reference(smask_id),
    };
    let image_stream = Stream::new(image_dict, rgb);
    let image_id = doc.add_object(image_stream);

    let image_name = format!("Sig_{}_{}", image_id.0, image_id.1);
    let resources_id = ensure_resources(doc, page_id)?;
    let resources_dict = doc.get_dictionary_mut(resources_id)?;
    let mut xobj_map = resources_dict
        .get(b"XObject")
        .and_then(|o| o.as_dict())
        .cloned()
        .unwrap_or_default();
    xobj_map.set(image_name.clone(), Object::Reference(image_id));
    resources_dict.set("XObject", Object::Dictionary(xobj_map));

    // Matrice cm : on place une image "unité" (1x1) mise à l'échelle (draw_w,
    // draw_h) puis translatée en (x, y).
    let content = Content {
        operations: vec![
            Operation::new("q", vec![]),
            Operation::new(
                "cm",
                vec![
                    draw_w.into(),
                    0.0.into(),
                    0.0.into(),
                    draw_h.into(),
                    x.into(),
                    y.into(),
                ],
            ),
            Operation::new("Do", vec![image_name.into()]),
            Operation::new("Q", vec![]),
        ],
    };
    append_content_stream(doc, page_id, content)?;
    Ok(())
}

fn ensure_resources(doc: &mut Document, page_id: ObjectId) -> Result<ObjectId> {
    let page_dict = doc.get_dictionary(page_id)?.clone();
    let resources_id = match page_dict.get(b"Resources") {
        Ok(Object::Reference(id)) => *id,
        _ => {
            let dict = page_dict
                .get(b"Resources")
                .and_then(|o| o.as_dict())
                .cloned()
                .unwrap_or_default();
            let id = doc.add_object(Object::Dictionary(dict));
            let page_dict_mut = doc.get_dictionary_mut(page_id)?;
            page_dict_mut.set("Resources", Object::Reference(id));
            id
        }
    };
    Ok(resources_id)
}

/// Ajoute un nouveau flux de contenu à la page, sans écraser l'existant
/// (les Contents d'une page peuvent être un tableau de flux, concaténés à
/// l'affichage ; on ajoute simplement le nôtre à la fin).
fn append_content_stream(doc: &mut Document, page_id: ObjectId, content: Content) -> Result<()> {
    let encoded = content.encode().context("Échec d'encodage du contenu PDF")?;
    let new_stream_id = doc.add_object(Stream::new(dictionary! {}, encoded));

    let page_dict = doc.get_dictionary_mut(page_id)?;
    match page_dict.get(b"Contents").cloned() {
        Ok(Object::Array(mut arr)) => {
            arr.push(Object::Reference(new_stream_id));
            page_dict.set("Contents", Object::Array(arr));
        }
        Ok(Object::Reference(existing_id)) => {
            let arr = vec![Object::Reference(existing_id), Object::Reference(new_stream_id)];
            page_dict.set("Contents", Object::Array(arr));
        }
        _ => {
            page_dict.set("Contents", Object::Reference(new_stream_id));
        }
    }
    Ok(())
}

/// Utilitaire : reconstruit une map ordonnée (page 1-indexée -> ObjectId).
pub fn ordered_pages(doc: &Document) -> BTreeMap<u32, ObjectId> {
    doc.get_pages()
}
