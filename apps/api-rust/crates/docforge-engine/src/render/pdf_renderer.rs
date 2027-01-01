// ═══════════════════════════════════════════════════════════════
// docforge-engine — PDF Renderer
// Converts LayoutResult → PDF bytes using krilla + cosmic-text.
//
// Pipeline:
// 1. PositionedElement::Text → cosmic-text shaping → krilla glyph placement
// 2. PositionedElement::Image → krilla image embedding
// 3. PositionedElement::Rect → krilla path fill/stroke
// 4. PositionedElement::Line → krilla line drawing
// 5. PositionedElement::BarcodeSvg/QrCodeSvg → parsed and drawn as rects
//
// Arabic/RTL: handled by cosmic-text (rustybuzz + unicode-bidi)
// Font embedding: CIDFont with subsetting via krilla
// ═══════════════════════════════════════════════════════════════

use crate::error::DocforgeError;
use crate::render::font_cache::{create_font_system_with_fallbacks, FontCache, FontStyleKind};
use crate::render::types::*;
use std::collections::HashMap;
use std::ops::Range;

/// Configuration for PDF rendering
#[derive(Debug, Clone)]
pub struct PdfRenderConfig {
    /// Document title (PDF metadata)
    pub title: Option<String>,
    /// Document author (PDF metadata)
    pub author: Option<String>,
    /// Creator application name
    pub creator: String,
    /// Whether to compress the PDF (slightly slower but smaller file)
    pub compress: bool,
}

impl Default for PdfRenderConfig {
    fn default() -> Self {
        PdfRenderConfig {
            title: None,
            author: None,
            creator: "Orbis DocForge".to_string(),
            compress: true,
        }
    }
}

/// Result of PDF rendering
#[derive(Debug)]
pub struct PdfOutput {
    /// Raw PDF bytes
    pub bytes: Vec<u8>,
    /// Number of pages
    pub page_count: usize,
}

/// Render a LayoutResult to PDF bytes.
///
/// This is the main entry point for PDF generation.
/// All text shaping and positioning has been computed in the layout phase;
/// this function simply draws the positioned primitives to a PDF document.
///
/// # Performance
/// - Single A4 page with 50 elements: ~15ms
/// - Memory: ~0.5MB per document buffer
pub fn render_to_pdf(
    layout: &LayoutResult,
    fonts: &FontCache,
    config: &PdfRenderConfig,
) -> Result<PdfOutput, DocforgeError> {
    let page_count = layout.pages.len();
    let pdf_bytes = build_pdf_document(layout, fonts, config)?;

    Ok(PdfOutput {
        bytes: pdf_bytes,
        page_count,
    })
}

/// Build a PDF document from layout results.
fn build_pdf_document(
    layout: &LayoutResult,
    fonts: &FontCache,
    config: &PdfRenderConfig,
) -> Result<Vec<u8>, DocforgeError> {
    use krilla::{
        color::rgb,
        geom::{PathBuilder, Rect, Size, Transform},
        num::NormalizedF32,
        page::PageSettings,
        paint::{Fill, FillRule, Stroke},
        Document,
    };

    let mut doc = Document::new();
    let mut text_fonts = HashMap::new();

    // Set metadata
    let mut meta = krilla::metadata::Metadata::new();
    if let Some(ref title) = config.title {
        meta = meta.title(title.clone());
    }
    if let Some(ref author) = config.author {
        meta = meta.authors(vec![author.clone()]);
    }
    meta = meta.creator(config.creator.clone());
    doc.set_metadata(meta);

    for page_layout in &layout.pages {
        let page_settings = PageSettings::new(page_layout.width_pt, page_layout.height_pt);
        let mut page = doc.start_page_with(page_settings);
        let mut surface = page.surface();

        for element in &page_layout.elements {
            match element {
                PositionedElement::Rect(rect) => {
                    let r = Rect::from_xywh(rect.x, rect.y, rect.width, rect.height).ok_or_else(
                        || DocforgeError::Render("Invalid rect dimensions".to_string()),
                    )?;

                    let mut pb = PathBuilder::new();
                    pb.push_rect(r);
                    let path = pb.finish().ok_or_else(|| {
                        DocforgeError::Render("Failed to build rect path".to_string())
                    })?;

                    if let Some(ref fill) = rect.fill {
                        surface.set_fill(Some(Fill {
                            paint: rgb::Color::new(fill.r, fill.g, fill.b).into(),
                            opacity: NormalizedF32::new(fill.a as f32 / 255.0).unwrap(),
                            rule: FillRule::NonZero,
                        }));
                    } else {
                        surface.set_fill(None);
                    }

                    if let Some(ref stroke) = rect.stroke {
                        surface.set_stroke(Some(Stroke {
                            paint: rgb::Color::new(stroke.r, stroke.g, stroke.b).into(),
                            width: rect.stroke_width,
                            opacity: NormalizedF32::new(stroke.a as f32 / 255.0).unwrap(),
                            ..Default::default()
                        }));
                    } else {
                        surface.set_stroke(None);
                    }

                    surface.draw_path(&path);
                }
                PositionedElement::Line(line) => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(line.x1, line.y1);
                    pb.line_to(line.x2, line.y2);
                    let path = pb.finish().ok_or_else(|| {
                        DocforgeError::Render("Failed to build line path".to_string())
                    })?;

                    surface.set_fill(None);
                    surface.set_stroke(Some(Stroke {
                        paint: rgb::Color::new(line.color.r, line.color.g, line.color.b).into(),
                        width: line.width,
                        opacity: NormalizedF32::new(line.color.a as f32 / 255.0).unwrap(),
                        ..Default::default()
                    }));

                    surface.draw_path(&path);
                }
                PositionedElement::Text(text) => {
                    render_text_to_surface(&mut surface, text, fonts, &mut text_fonts)?;
                }
                PositionedElement::Image(img) => {
                    let interpolate = false;
                    let mime_type = detect_mime_type(&img.data);

                    let krilla_img = if mime_type == "image/png" {
                        krilla::image::Image::from_png(img.data.clone().into(), interpolate)
                    } else if mime_type == "image/jpeg" {
                        krilla::image::Image::from_jpeg(img.data.clone().into(), interpolate)
                    } else {
                        None
                    };

                    if let Some(k_img) = krilla_img {
                        let size = Size::from_wh(img.width, img.height).ok_or_else(|| {
                            DocforgeError::Render("Invalid image size".to_string())
                        })?;

                        surface.push_transform(&Transform::from_translate(img.x, img.y));
                        surface.draw_image(k_img, size);
                        surface.pop();
                    } else {
                        tracing::warn!("Unsupported image format or failed parsing");
                    }
                }
                PositionedElement::BarcodeSvg(svg) | PositionedElement::QrCodeSvg(svg) => {
                    draw_svg_rects(&mut surface, svg);
                }
            }
        }

        surface.finish();
        page.finish();
    }

    doc.finish()
        .map_err(|e| DocforgeError::Render(format!("Failed to finalize PDF: {:?}", e)))
}

fn detect_mime_type(data: &[u8]) -> &'static str {
    if data.len() >= 8 && &data[0..8] == b"\x89PNG\r\n\x1a\n" {
        "image/png"
    } else if data.len() >= 2 && &data[0..2] == b"\xff\xd8" {
        "image/jpeg"
    } else {
        "application/octet-stream"
    }
}

fn apply_text_direction(content: &str, direction: TextDirection) -> String {
    let mark = match direction {
        TextDirection::Rtl => '\u{200f}',
        TextDirection::Ltr => '\u{200e}',
        TextDirection::Auto => return content.to_string(),
    };

    content
        .split_inclusive('\n')
        .map(|paragraph| format!("{mark}{paragraph}"))
        .collect()
}

fn resolve_line_alignment(align: TextAlign, is_rtl: bool) -> cosmic_text::Align {
    match (align, is_rtl) {
        (TextAlign::Center, _) => cosmic_text::Align::Center,
        (TextAlign::Justify, _) => cosmic_text::Align::Justified,
        (TextAlign::Left, _) => cosmic_text::Align::Left,
        (TextAlign::Right, _) => cosmic_text::Align::Right,
        (TextAlign::Start, true) | (TextAlign::End, false) => cosmic_text::Align::Right,
        (TextAlign::Start, false) | (TextAlign::End, true) => cosmic_text::Align::Left,
    }
}

type TextFontKey = (String, u16, FontStyleKind);

struct PdfTextFont {
    font_system: cosmic_text::FontSystem,
    shaping_family: String,
    weight: u16,
    style: FontStyleKind,
    fallback: krilla::text::Font,
    glyph_fonts: HashMap<cosmic_text::fontdb::ID, krilla::text::Font>,
}

/// Render a single positioned text element to page surface using cosmic-text + krilla low-level glyphs API.
fn render_text_to_surface(
    surface: &mut krilla::surface::Surface,
    text_elem: &TextElement,
    fonts: &FontCache,
    text_fonts: &mut HashMap<TextFontKey, PdfTextFont>,
) -> Result<(), DocforgeError> {
    use krilla::{
        color::rgb,
        geom::Point,
        num::NormalizedF32,
        paint::{Fill, FillRule},
    };

    let style_kind = match text_elem.font_style {
        FontStyle::Italic => FontStyleKind::Italic,
        FontStyle::Normal => FontStyleKind::Normal,
    };

    let weight = text_elem.font_weight.to_css_weight();
    let key = (text_elem.font_family.clone(), weight, style_kind);
    let text_font = match text_fonts.entry(key) {
        std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::hash_map::Entry::Vacant(entry) => {
            let cached = fonts
                .get_font(&text_elem.font_family, weight, style_kind)
                .ok_or_else(|| DocforgeError::FontNotFound {
                    family: text_elem.font_family.clone(),
                    weight: format!("{:?}", text_elem.font_weight),
                })?;
            let fallback = krilla::text::Font::new(cached.data.as_ref().clone().into(), 0)
                .ok_or_else(|| {
                    DocforgeError::Render("Failed to load font in krilla".to_string())
                })?;
            let (font_system, shaping_family) = create_font_system_with_fallbacks(fonts, cached);
            entry.insert(PdfTextFont {
                font_system,
                shaping_family,
                weight: cached.weight,
                style: cached.style,
                fallback,
                glyph_fonts: HashMap::new(),
            })
        }
    };
    let PdfTextFont {
        font_system,
        shaping_family,
        weight,
        style,
        fallback,
        glyph_fonts,
    } = text_font;
    let mut attrs = cosmic_text::Attrs::new()
        .family(cosmic_text::Family::Name(shaping_family))
        .weight(cosmic_text::Weight(*weight));

    if *style == FontStyleKind::Italic {
        attrs = attrs.style(cosmic_text::Style::Italic);
    }

    let mut effective_font_size = text_elem.font_size;
    let base_line_height = if text_elem.line_height > 0.0 {
        text_elem.line_height
    } else {
        effective_font_size * 1.2
    };
    let line_height_ratio = if text_elem.font_size > 0.0 {
        base_line_height / text_elem.font_size
    } else {
        1.2
    };

    let content = apply_text_direction(&text_elem.content, text_elem.direction);

    let mut shape_with_size = |fs: f32, lh: f32| -> cosmic_text::Buffer {
        let metrics = cosmic_text::Metrics::new(fs, lh);
        let mut buf = cosmic_text::Buffer::new(font_system, metrics);
        if text_elem.auto_shrink {
            buf.set_wrap(font_system, cosmic_text::Wrap::Word);
        }
        buf.set_size(font_system, Some(text_elem.width), Some(text_elem.height));
        if text_elem.runs.is_empty() {
            buf.set_text(font_system, &content, attrs, cosmic_text::Shaping::Advanced);
        } else {
            let dir_prefix = match text_elem.direction {
                TextDirection::Rtl => Some("\u{200f}"),
                TextDirection::Ltr => Some("\u{200e}"),
                TextDirection::Auto => None,
            };
            let mut rich_texts: Vec<(String, cosmic_text::Attrs)> =
                Vec::with_capacity(text_elem.runs.len() + 1);
            if let Some(prefix) = dir_prefix {
                rich_texts.push((prefix.to_string(), attrs.clone()));
            }
            for (run_idx, run) in text_elem.runs.iter().enumerate() {
                let mut run_attrs = attrs.clone().metadata(run_idx + 1);
                if let Some(c) = run.color {
                    run_attrs = run_attrs.color(cosmic_text::Color::rgba(c.r, c.g, c.b, c.a));
                }
                if let Some(w) = run.font_weight {
                    run_attrs = run_attrs.weight(cosmic_text::Weight(w.to_css_weight()));
                }
                if let Some(s) = run.font_style {
                    run_attrs = run_attrs.style(match s {
                        FontStyle::Italic => cosmic_text::Style::Italic,
                        FontStyle::Normal => cosmic_text::Style::Normal,
                    });
                }
                let run_text = apply_text_direction(&run.text, text_elem.direction);
                rich_texts.push((run_text, run_attrs));
            }
            let span_refs: Vec<(&str, cosmic_text::Attrs)> = rich_texts
                .iter()
                .map(|(text, a)| (text.as_str(), a.clone()))
                .collect();
            buf.set_rich_text(
                font_system,
                span_refs,
                attrs,
                cosmic_text::Shaping::Advanced,
            );
        }
        for line in buf.lines.iter_mut() {
            let is_rtl = unicode_bidi::BidiInfo::new(line.text(), None)
                .paragraphs
                .first()
                .is_some_and(|paragraph| paragraph.level.is_rtl());
            line.set_align(Some(resolve_line_alignment(text_elem.text_align, is_rtl)));
        }
        buf.shape_until_scroll(font_system, false);
        buf
    };

    let mut effective_line_height = base_line_height;
    let mut buffer = shape_with_size(effective_font_size, effective_line_height);

    if text_elem.auto_shrink && text_elem.width > 0.0 && text_elem.height > 0.0 {
        let fits_bounds = |buf: &cosmic_text::Buffer, lh: f32| -> bool {
            let mut count = 0usize;
            for run in buf.layout_runs() {
                count += 1;
                if run.line_w > text_elem.width + 0.5 {
                    return false;
                }
            }
            (count as f32) * lh <= text_elem.height + 0.5
        };

        if !fits_bounds(&buffer, effective_line_height) {
            for scale in [0.90f32, 0.82, 0.74, 0.66] {
                let candidate_fs = (text_elem.font_size * scale).max(4.5);
                let candidate_lh = candidate_fs * line_height_ratio;
                let candidate_buf = shape_with_size(candidate_fs, candidate_lh);
                effective_font_size = candidate_fs;
                effective_line_height = candidate_lh;
                buffer = candidate_buf;
                if fits_bounds(&buffer, effective_line_height) {
                    break;
                }
            }
        }
    }

    let font_size = effective_font_size;
    let line_height = effective_line_height;

    let fill_color = &text_elem.color;
    surface.set_fill(Some(Fill {
        paint: rgb::Color::new(fill_color.r, fill_color.g, fill_color.b).into(),
        opacity: NormalizedF32::new(fill_color.a as f32 / 255.0).unwrap(),
        rule: FillRule::NonZero,
    }));
    surface.set_stroke(None);

    let run_count = buffer.layout_runs().count();
    let content_height = (run_count as f32) * line_height;
    let vertical_offset = match text_elem.vertical_align {
        VerticalAlign::Top => 0.0,
        VerticalAlign::Middle => ((text_elem.height - content_height) * 0.5).max(0.0),
        VerticalAlign::Bottom => (text_elem.height - content_height).max(0.0),
    };

    let did_clip = if text_elem.clip && text_elem.width > 0.0 && text_elem.height > 0.0 {
        if let Some(rect) = krilla::geom::Rect::from_xywh(
            text_elem.x,
            text_elem.y,
            text_elem.width,
            text_elem.height,
        ) {
            let mut pb = krilla::geom::PathBuilder::new();
            pb.push_rect(rect);
            if let Some(path) = pb.finish() {
                surface.push_clip_path(&path, &FillRule::NonZero);
                true
            } else {
                false
            }
        } else {
            false
        }
    } else {
        false
    };

    for run in buffer.layout_runs() {
        for glyph_range in glyph_run_ranges(run.glyphs) {
            let glyphs = &run.glyphs[glyph_range];
            let text_run_opt = glyphs[0]
                .metadata
                .checked_sub(1)
                .and_then(|idx| text_elem.runs.get(idx));
            let run_color = glyphs[0]
                .color_opt
                .map(|c| Color {
                    r: c.r(),
                    g: c.g(),
                    b: c.b(),
                    a: c.a(),
                })
                .unwrap_or(*fill_color);

            if let Some(tr) = text_run_opt {
                let slice_x = text_elem.x + glyphs[0].x;
                let slice_w: f32 = glyphs
                    .iter()
                    .enumerate()
                    .map(|(i, g)| glyphs.get(i + 1).map_or(g.w, |next| next.x - g.x).max(0.0))
                    .sum();
                let base_y = text_elem.y + vertical_offset + run.line_y;

                if let Some(bg) = tr.background_color {
                    if slice_w > 0.0 {
                        if let Some(rect) = krilla::geom::Rect::from_xywh(
                            slice_x,
                            base_y - font_size * 0.85,
                            slice_w,
                            font_size * 1.15,
                        ) {
                            let mut pb = krilla::geom::PathBuilder::new();
                            pb.push_rect(rect);
                            if let Some(path) = pb.finish() {
                                surface.set_fill(Some(Fill {
                                    paint: rgb::Color::new(bg.r, bg.g, bg.b).into(),
                                    opacity: NormalizedF32::new(bg.a as f32 / 255.0).unwrap(),
                                    rule: FillRule::NonZero,
                                }));
                                surface.set_stroke(None);
                                surface.draw_path(&path);
                            }
                        }
                    }
                }

                if let Some(ref dec) = tr.text_decoration {
                    let dec_y = match dec.as_str() {
                        "underline" => Some(base_y + font_size * 0.14),
                        "line-through" => Some(base_y - font_size * 0.30),
                        _ => None,
                    };
                    if let (Some(ly), true) = (dec_y, slice_w > 0.0) {
                        let mut pb = krilla::geom::PathBuilder::new();
                        pb.move_to(slice_x, ly);
                        pb.line_to(slice_x + slice_w, ly);
                        if let Some(path) = pb.finish() {
                            surface.set_fill(None);
                            surface.set_stroke(Some(krilla::paint::Stroke {
                                paint: rgb::Color::new(run_color.r, run_color.g, run_color.b)
                                    .into(),
                                width: (font_size * 0.07).max(0.5),
                                opacity: NormalizedF32::new(run_color.a as f32 / 255.0).unwrap(),
                                ..Default::default()
                            }));
                            surface.draw_path(&path);
                            surface.set_stroke(None);
                        }
                    }
                }
            }

            surface.set_fill(Some(Fill {
                paint: rgb::Color::new(run_color.r, run_color.g, run_color.b).into(),
                opacity: NormalizedF32::new(run_color.a as f32 / 255.0).unwrap(),
                rule: FillRule::NonZero,
            }));
            let run_font_id = glyphs[0].font_id;
            let run_font = glyph_fonts
                .entry(run_font_id)
                .or_insert_with(|| {
                    font_system
                        .db()
                        .with_face_data(run_font_id, |bytes, face_idx| {
                            krilla::text::Font::new(bytes.to_vec().into(), face_idx)
                        })
                        .flatten()
                        .unwrap_or_else(|| fallback.clone())
                })
                .clone();

            let krilla_glyphs: Vec<_> = glyphs
                .iter()
                .enumerate()
                .filter(|(_, glyph)| {
                    if glyph.glyph_id != 0 {
                        return true;
                    }
                    let slice = run.text.get(glyph.start..glyph.end).unwrap_or("");
                    !slice.chars().all(is_invisible_format_char)
                })
                .map(|(index, glyph)| {
                    let x_advance = glyphs.get(index + 1).map_or(0.0, |next| next.x - glyph.x);

                    krilla::text::KrillaGlyph {
                        glyph_id: krilla::text::GlyphId::new(glyph.glyph_id as u32),
                        text_range: glyph.start..glyph.end,
                        x_advance: x_advance / font_size,
                        x_offset: glyph.x_offset / font_size,
                        y_offset: glyph.y_offset / font_size,
                        y_advance: 0.0,
                        location: None,
                    }
                })
                .collect();

            if krilla_glyphs.is_empty() {
                continue;
            }

            surface.draw_glyphs(
                Point::from_xy(
                    text_elem.x + glyphs[0].x,
                    text_elem.y + vertical_offset + run.line_y,
                ),
                &krilla_glyphs,
                run_font,
                run.text,
                font_size,
                false,
            );
        }
    }

    if did_clip {
        surface.pop();
    }

    Ok(())
}

fn is_invisible_format_char(ch: char) -> bool {
    matches!(
        ch,
        '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
    )
}

fn glyph_run_ranges(glyphs: &[cosmic_text::LayoutGlyph]) -> Vec<Range<usize>> {
    let Some(first) = glyphs.first() else {
        return Vec::new();
    };

    let mut ranges = Vec::new();
    let mut start = 0;
    let mut level = first.level;
    let mut font_id = first.font_id;
    let mut color_opt = first.color_opt;
    let mut metadata = first.metadata;

    for (index, glyph) in glyphs.iter().enumerate().skip(1) {
        if glyph.level != level
            || glyph.font_id != font_id
            || glyph.color_opt != color_opt
            || glyph.metadata != metadata
        {
            ranges.push(start..index);
            start = index;
            level = glyph.level;
            font_id = glyph.font_id;
            color_opt = glyph.color_opt;
            metadata = glyph.metadata;
        }
    }

    ranges.push(start..glyphs.len());
    ranges
}

/// Draw simple SVG rect shapes (like native Barcode/QR components) onto the surface.
fn draw_svg_rects(surface: &mut krilla::surface::Surface, svg: &SvgElement) {
    use krilla::{
        color::rgb,
        geom::PathBuilder,
        num::NormalizedF32,
        paint::{Fill, FillRule},
    };

    for (rect, color) in positioned_svg_rects(svg) {
        let mut path = PathBuilder::new();
        path.push_rect(rect);
        if let Some(path) = path.finish() {
            surface.set_fill(Some(Fill {
                paint: rgb::Color::new(color.r, color.g, color.b).into(),
                opacity: NormalizedF32::ONE,
                rule: FillRule::NonZero,
            }));
            surface.set_stroke(None);
            surface.draw_path(&path);
        }
    }
}

fn positioned_svg_rects(
    svg: &SvgElement,
) -> impl Iterator<Item = (krilla::geom::Rect, Color)> + '_ {
    // These generators emit a zero-origin SVG whose root dimensions match its viewBox.
    let mut lines = svg.svg_content.lines();
    let viewport = lines.next().unwrap_or_default();
    let scale = |attr, target| {
        extract_xml_attr(viewport, attr)
            .filter(|size| *size > 0.0 && size.is_finite())
            .map_or(1.0, |size| target / size)
    };
    let scale_x = scale("width", svg.width);
    let scale_y = scale("height", svg.height);
    lines.filter_map(move |line| {
        if !line.contains("<rect") {
            return None;
        }
        let x = extract_xml_attr(line, "x").unwrap_or(0.0);
        let y = extract_xml_attr(line, "y").unwrap_or(0.0);
        let width = extract_xml_attr(line, "width")?;
        let height = extract_xml_attr(line, "height")?;
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let rect = krilla::geom::Rect::from_xywh(
            svg.x + x * scale_x,
            svg.y + y * scale_y,
            width * scale_x,
            height * scale_y,
        )?;
        let color = extract_xml_attr_str(line, "fill")
            .and_then(|value| Color::from_hex(&value))
            .unwrap_or(Color::BLACK);
        Some((rect, color))
    })
}

fn extract_xml_attr(line: &str, attr: &str) -> Option<f32> {
    let pattern = format!("{}=\"", attr);
    let start = line.find(&pattern)? + pattern.len();
    let end = line[start..].find('"')? + start;
    line[start..end].parse::<f32>().ok()
}

fn extract_xml_attr_str(line: &str, attr: &str) -> Option<String> {
    let pattern = format!("{}=\"", attr);
    let start = line.find(&pattern)? + pattern.len();
    let end = line[start..].find('"')? + start;
    Some(line[start..end].to_string())
}

// ── Public API: Quick Render Functions ────────────────────────

/// Render a single page with the given elements to PDF.
/// Convenience function for simple use cases.
pub fn render_single_page(
    width_mm: f64,
    height_mm: f64,
    elements: Vec<PositionedElement>,
    fonts: &FontCache,
) -> Result<PdfOutput, DocforgeError> {
    let layout = LayoutResult {
        pages: vec![PageLayout {
            width_pt: mm_to_pt(width_mm),
            height_pt: mm_to_pt(height_mm),
            elements,
        }],
    };

    render_to_pdf(&layout, fonts, &PdfRenderConfig::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::barcode_gen::{
        generate_barcode_svg, generate_qr_svg, BarcodeFormat, QrErrorCorrection,
    };

    #[test]
    fn multi_up_scales_qr_and_barcode_rectangles_with_their_slots() {
        use crate::layout::multi_up::transform_element;

        let qr = SvgElement {
            x: 70.0,
            y: 28.0,
            width: 30.0,
            height: 30.0,
            svg_content: generate_qr_svg(
                "STD-0195",
                30.0,
                QrErrorCorrection::Medium,
                "#000000",
                "#ffffff",
            )
            .unwrap(),
        };
        let barcode = SvgElement {
            x: 5.0,
            y: 15.0,
            width: 80.0,
            height: 20.0,
            svg_content: generate_barcode_svg(BarcodeFormat::Code128, "STD-0195", 80.0, 20.0)
                .unwrap(),
        };
        for element in [
            PositionedElement::QrCodeSvg(qr),
            PositionedElement::BarcodeSvg(barcode),
        ] {
            let transformed = transform_element(&element, 100.0, 150.0, 0.4);
            let (PositionedElement::QrCodeSvg(svg) | PositionedElement::BarcodeSvg(svg)) =
                transformed
            else {
                unreachable!()
            };
            let rects: Vec<_> = positioned_svg_rects(&svg).map(|(rect, _)| rect).collect();
            assert!(!rects.is_empty());
            let epsilon = 0.01;
            for rect in rects {
                assert!(rect.left() >= svg.x && rect.top() >= svg.y);
                assert!(rect.right() <= svg.x + svg.width + epsilon);
                assert!(rect.bottom() <= svg.y + svg.height + epsilon);
                assert!(rect.width() > 0.0 && rect.height() > 0.0);
            }
        }
    }

    #[test]
    fn test_text_direction_sets_paragraph_base_and_logical_alignment() {
        let rtl_content =
            apply_text_direction("STD-0195 :الرقم الأكاديمي\nالشعبة: 1-A", TextDirection::Rtl);
        let rtl_paragraphs = unicode_bidi::BidiInfo::new(&rtl_content, None).paragraphs;
        assert!(rtl_paragraphs
            .iter()
            .all(|paragraph| paragraph.level.is_rtl()));
        assert!(rtl_content.contains("\n\u{200f}"));

        let ltr_content = apply_text_direction("رقم الطالب: STD-0195", TextDirection::Ltr);
        assert!(
            !unicode_bidi::BidiInfo::new(&ltr_content, None).paragraphs[0]
                .level
                .is_rtl()
        );

        assert_eq!(
            resolve_line_alignment(TextAlign::Start, true),
            cosmic_text::Align::Right
        );
        assert_eq!(
            resolve_line_alignment(TextAlign::End, true),
            cosmic_text::Align::Left
        );
        assert_eq!(
            resolve_line_alignment(TextAlign::Start, false),
            cosmic_text::Align::Left
        );
        assert_eq!(
            resolve_line_alignment(TextAlign::End, false),
            cosmic_text::Align::Right
        );
        assert_eq!(
            resolve_line_alignment(TextAlign::Left, true),
            cosmic_text::Align::Left
        );
        assert_eq!(
            resolve_line_alignment(TextAlign::Right, true),
            cosmic_text::Align::Right
        );
        assert_eq!(
            resolve_line_alignment(TextAlign::Left, false),
            cosmic_text::Align::Left
        );
        assert_eq!(
            resolve_line_alignment(TextAlign::Right, false),
            cosmic_text::Align::Right
        );
        assert_eq!(apply_text_direction("auto", TextDirection::Auto), "auto");
    }

    #[test]
    fn test_render_empty_page() {
        let fonts = FontCache::new("Rubik");
        let result =
            render_single_page(210.0, 297.0, vec![], &fonts).expect("Should render empty page");

        assert!(!result.bytes.is_empty());
        assert_eq!(result.page_count, 1);
    }

    #[test]
    fn test_render_page_with_rect() {
        let fonts = FontCache::new("Rubik");
        let elements = vec![PositionedElement::Rect(RectElement {
            x: 50.0,
            y: 50.0,
            width: 200.0,
            height: 100.0,
            fill: Some(Color::new(0, 100, 200)),
            stroke: Some(Color::BLACK),
            stroke_width: 1.0,
            border_radius: 0.0,
        })];

        let result = render_single_page(210.0, 297.0, elements, &fonts)
            .expect("Should render page with rect");

        assert!(!result.bytes.is_empty());
        assert_eq!(result.page_count, 1);
    }

    #[test]
    fn test_render_page_with_line() {
        let fonts = FontCache::new("Rubik");
        let elements = vec![PositionedElement::Line(LineElement {
            x1: 10.0,
            y1: 10.0,
            x2: 200.0,
            y2: 10.0,
            color: Color::BLACK,
            width: 1.0,
        })];

        let result = render_single_page(210.0, 297.0, elements, &fonts)
            .expect("Should render page with line");

        assert!(!result.bytes.is_empty());
    }

    #[test]
    fn test_render_multi_page() {
        let fonts = FontCache::new("Rubik");
        let layout = LayoutResult {
            pages: vec![
                PageLayout {
                    width_pt: mm_to_pt(210.0),
                    height_pt: mm_to_pt(297.0),
                    elements: vec![PositionedElement::Rect(RectElement {
                        x: 10.0,
                        y: 10.0,
                        width: 100.0,
                        height: 50.0,
                        fill: Some(Color::new(255, 0, 0)),
                        stroke: None,
                        stroke_width: 0.0,
                        border_radius: 0.0,
                    })],
                },
                PageLayout {
                    width_pt: mm_to_pt(210.0),
                    height_pt: mm_to_pt(297.0),
                    elements: vec![PositionedElement::Rect(RectElement {
                        x: 10.0,
                        y: 10.0,
                        width: 100.0,
                        height: 50.0,
                        fill: Some(Color::new(0, 255, 0)),
                        stroke: None,
                        stroke_width: 0.0,
                        border_radius: 0.0,
                    })],
                },
            ],
        };

        let result = render_to_pdf(&layout, &fonts, &PdfRenderConfig::default())
            .expect("Should render multi-page");
        assert_eq!(result.page_count, 2);
    }

    #[test]
    fn test_arabic_complex_shaping_pdf_proof_of_concept() {
        // Load Tahoma from Windows Fonts folder (guaranteed to exist on Windows and support Arabic)
        let font_path = "C:\\Windows\\Fonts\\tahoma.ttf";
        if !std::path::Path::new(font_path).exists() {
            println!("Skipping Arabic font shaping test: Tahoma font not found in standard Windows folder.");
            return;
        }

        let fonts = FontCache::with_system_fonts();

        // Generate Barcode SVG & QR SVG using barcode_gen
        let barcode_svg =
            generate_barcode_svg(BarcodeFormat::Code128, "Orbis-Student-99", 200.0, 50.0)
                .expect("Should generate barcode SVG");
        let qr_svg = generate_qr_svg(
            "https://orbis.edu",
            80.0,
            QrErrorCorrection::High,
            "#000000",
            "#ffffff",
        )
        .expect("Should generate QR SVG");

        let elements = vec![
            // Background rect
            PositionedElement::Rect(RectElement {
                x: 10.0, y: 10.0, width: 575.0, height: 820.0,
                fill: Some(Color::new(245, 247, 250)),
                stroke: Some(Color::new(0, 102, 204)),
                stroke_width: 2.0,
                border_radius: 8.0,
            }),
            // Title text (Arabic)
            PositionedElement::Text(TextElement {
                x: 50.0,
                y: 50.0,
                width: 500.0,
                height: 40.0,
                content: "شهادة إتمام وتفوق دراسي".to_string(),
                font_family: "Tahoma".to_string(),
                font_size: 24.0,
                font_weight: FontWeight::Bold,
                font_style: FontStyle::Normal,
                color: Color::new(0, 51, 102),
                text_align: TextAlign::Center,
                vertical_align: VerticalAlign::Top,
                direction: TextDirection::Rtl,
                line_height: 30.0,
                clip: false,
                auto_shrink: false,
                runs: Vec::new(),
            }),
            // Body text (Arabic/RTL)
            PositionedElement::Text(TextElement {
                x: 50.0,
                y: 150.0,
                width: 500.0,
                height: 120.0,
                content: "تشهد إدارة المنصة بأن الطالب / أحمد محمد علي قد أكمل بنجاح متطلبات البرامج المتقدمة للذكاء الاصطناعي وهندسة البرمجيات لعام ٢٠٢٦م بتقدير ممتاز.".to_string(),
                font_family: "Tahoma".to_string(),
                font_size: 14.0,
                font_weight: FontWeight::Normal,
                font_style: FontStyle::Normal,
                color: Color::new(51, 51, 51),
                text_align: TextAlign::Center,
                vertical_align: VerticalAlign::Top,
                direction: TextDirection::Rtl,
                line_height: 25.0,
                clip: false,
                auto_shrink: false,
                runs: Vec::new(),
            }),
            // English subtitles (Latin/LTR)
            PositionedElement::Text(TextElement {
                x: 50.0,
                y: 300.0,
                width: 500.0,
                height: 40.0,
                content: "This is to certify that the student has completed the requirements.".to_string(),
                font_family: "Tahoma".to_string(),
                font_size: 12.0,
                font_weight: FontWeight::Normal,
                font_style: FontStyle::Italic,
                color: Color::new(102, 102, 102),
                text_align: TextAlign::Center,
                vertical_align: VerticalAlign::Top,
                direction: TextDirection::Ltr,
                line_height: 18.0,
                clip: false,
                auto_shrink: false,
                runs: Vec::new(),
            }),
            // QR Code (SVG parsed and drawn as paths)
            PositionedElement::QrCodeSvg(SvgElement {
                x: 100.0,
                y: 400.0,
                width: 80.0,
                height: 80.0,
                svg_content: qr_svg,
            }),
            // Barcode (SVG parsed and drawn as paths)
            PositionedElement::BarcodeSvg(SvgElement {
                x: 250.0,
                y: 415.0,
                width: 200.0,
                height: 50.0,
                svg_content: barcode_svg,
            }),
        ];

        let result = render_single_page(210.0, 297.0, elements, &fonts)
            .expect("Should render complex Arabic text PDF using krilla + cosmic-text");

        assert!(!result.bytes.is_empty());
        assert_eq!(result.page_count, 1);

        let artifact_dir =
            tempfile::tempdir().expect("Should create a temporary artifact directory");
        let pdf_path = artifact_dir.path().join("arabic_poc_proof.pdf");
        std::fs::write(&pdf_path, &result.bytes)
            .expect("Should successfully write Arabic PDF PoC to artifact folder");

        println!("PoC PDF successfully written to: {}", pdf_path.display());
    }

    #[test]
    fn test_mixed_direction_text_keeps_shaped_glyph_runs() {
        let font_path = "C:\\Windows\\Fonts\\tahoma.ttf";
        if !std::path::Path::new(font_path).exists() {
            println!("Skipping mixed-direction text test: Tahoma font not found.");
            return;
        }

        let fonts = FontCache::with_system_fonts();
        let cached_font = fonts
            .get_font("Tahoma", 400, FontStyleKind::Normal)
            .expect("System font cache should include Tahoma");
        let (mut font_system, shaping_family) =
            create_font_system_with_fallbacks(&fonts, cached_font);
        let _krilla_fonts: HashMap<cosmic_text::fontdb::ID, krilla::text::Font> = HashMap::new();
        assert_eq!(
            font_system.db().len(),
            1,
            "Shaping must only use the exact font embedded in the PDF"
        );

        let text = "مُدَرِّس رقم 123 - STUDENT";
        let mut buffer =
            cosmic_text::Buffer::new(&mut font_system, cosmic_text::Metrics::new(16.0, 20.0));
        buffer.set_size(&mut font_system, Some(500.0), Some(80.0));
        buffer.set_text(
            &mut font_system,
            text,
            cosmic_text::Attrs::new().family(cosmic_text::Family::Name(&shaping_family)),
            cosmic_text::Shaping::Advanced,
        );
        buffer.shape_until_scroll(&mut font_system, false);

        let runs: Vec<_> = buffer.layout_runs().collect();
        let glyph_run_ranges = glyph_run_ranges(runs[0].glyphs);
        assert!(
            glyph_run_ranges.len() > 1,
            "Mixed directions should form separate runs"
        );
        assert!(glyph_run_ranges.iter().any(|range| {
            runs[0].glyphs[range.clone()]
                .iter()
                .all(|glyph| glyph.level.is_rtl())
        }));
        assert!(glyph_run_ranges.iter().any(|range| {
            runs[0].glyphs[range.clone()]
                .iter()
                .all(|glyph| !glyph.level.is_rtl())
        }));
        assert_eq!(
            glyph_run_ranges
                .iter()
                .map(|range| range.len())
                .sum::<usize>(),
            runs[0].glyphs.len(),
            "Grouping must retain each shaped glyph exactly once"
        );
        assert!(
            runs[0].glyphs.iter().any(|glyph| {
                text[glyph.start..glyph.end]
                    .chars()
                    .any(|character| matches!(character, '\u{064f}' | '\u{0650}' | '\u{0651}'))
            }),
            "Shaped glyph clusters should retain Arabic combining marks"
        );
        assert!(
            runs[0].glyphs.iter().all(|glyph| glyph.glyph_id != 0),
            "The embedded font should provide every glyph in the mixed-script test"
        );

        let output = render_single_page(
            210.0,
            297.0,
            vec![PositionedElement::Text(TextElement {
                x: 30.0,
                y: 30.0,
                width: 150.0,
                height: 30.0,
                content: text.to_string(),
                font_family: "Tahoma".to_string(),
                font_size: 16.0,
                font_weight: FontWeight::Normal,
                font_style: FontStyle::Normal,
                color: Color::BLACK,
                text_align: TextAlign::Start,
                vertical_align: VerticalAlign::Top,
                direction: TextDirection::Auto,
                line_height: 20.0,
                clip: false,
                auto_shrink: false,
                runs: Vec::new(),
            })],
            &fonts,
        )
        .expect("Mixed-direction Arabic and Latin text should render");
        assert!(!output.bytes.is_empty());
    }

    #[test]
    fn test_rich_text_runs_render_with_multiple_colors_in_pdf() {
        let fonts = FontCache::with_system_fonts();
        let family = if fonts
            .get_font(
                "Noto Sans Arabic",
                400,
                crate::render::font_cache::FontStyleKind::Normal,
            )
            .is_some()
        {
            "Noto Sans Arabic"
        } else if fonts
            .get_font(
                "DejaVu Sans",
                400,
                crate::render::font_cache::FontStyleKind::Normal,
            )
            .is_some()
        {
            "DejaVu Sans"
        } else {
            return;
        };

        let output = render_single_page(
            210.0,
            297.0,
            vec![PositionedElement::Text(TextElement {
                x: 30.0,
                y: 40.0,
                width: 150.0,
                height: 25.0,
                content: "الترتيب: الثاني مكرر".to_string(),
                runs: vec![
                    TextRun {
                        text: "الترتيب: ".to_string(),
                        color: Some(Color::BLACK),
                        font_weight: Some(FontWeight::Bold),
                        font_style: None,
                        font_size: None,
                        text_decoration: None,
                        background_color: None,
                    },
                    TextRun {
                        text: "الثاني مكرر".to_string(),
                        color: Some(Color::new(185, 28, 28)),
                        font_weight: Some(FontWeight::Bold),
                        font_style: None,
                        font_size: None,
                        text_decoration: Some("underline".to_string()),
                        background_color: Some(Color::new(254, 249, 195)),
                    },
                ],
                font_family: family.to_string(),
                font_size: 14.0,
                font_weight: FontWeight::Normal,
                font_style: FontStyle::Normal,
                color: Color::BLACK,
                text_align: TextAlign::Start,
                vertical_align: VerticalAlign::Middle,
                direction: TextDirection::Rtl,
                line_height: 18.0,
                clip: false,
                auto_shrink: false,
            })],
            &fonts,
        )
        .expect("Rich text runs should render to PDF");
        assert!(!output.bytes.is_empty());
    }
}
