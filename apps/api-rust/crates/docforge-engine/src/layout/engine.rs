// ═══════════════════════════════════════════════════════════════
// docforge-engine — Layout Engine
// Computes absolute positions using Taffy and cosmic-text.
// Outputs a fully positioned LayoutResult.
// ═══════════════════════════════════════════════════════════════

use crate::error::DocforgeError;
use crate::expr::evaluator::{
    evaluate_computed_variables, evaluate_condition, evaluate_expression, resolve_path,
};
use crate::expr::formatters::format_value;
use crate::layout::expr_eval::{evaluate_node_tree, EvaluatedNode, EvaluatedTable};
use crate::model::document::{Orientation, PageSetup, PageSize, TemplateDocument};
use crate::model::nodes::{TemplateNode, TextProps};
use crate::render::font_cache::FontCache;
use crate::render::types::*;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;

/// Main Layout Engine structure.
pub struct LayoutEngine<'a> {
    fonts: &'a FontCache,
    measurement_fonts: RefCell<HashMap<String, (cosmic_text::FontSystem, String)>>,
}

impl<'a> LayoutEngine<'a> {
    /// Create a new layout engine with a given font cache.
    pub fn new(fonts: &'a FontCache) -> Self {
        Self {
            fonts,
            measurement_fonts: RefCell::new(HashMap::new()),
        }
    }

    /// Layout a TemplateDocument using the provided data context.
    pub fn layout(
        &self,
        doc: &TemplateDocument,
        context: &Value,
    ) -> Result<LayoutResult, DocforgeError> {
        let (page_width, page_height) = get_page_dimensions(&doc.meta.page_setup);
        let margins = &doc.meta.page_setup.margins;

        let left_margin = mm_to_pt(margins.left);
        let right_margin = mm_to_pt(margins.right);
        let top_margin = mm_to_pt(margins.top);
        let bottom_margin = mm_to_pt(margins.bottom);

        let content_width = page_width - left_margin - right_margin;
        let content_height = page_height - top_margin - bottom_margin;

        // Step 1: Evaluate `$computed` variables and pre-evaluate node tree(s) across ALL pages
        let effective_context = evaluate_computed_variables(&doc.variables, context);
        let evaluated_nodes: Vec<EvaluatedNode> = if !doc.pages.is_empty() {
            let mut all = Vec::new();
            for (idx, page) in doc.pages.iter().enumerate() {
                if idx > 0 {
                    all.push(EvaluatedNode::PageBreak);
                }
                all.extend(evaluate_node_tree(
                    &TemplateNode::Page(page.clone()),
                    &effective_context,
                ));
            }
            all
        } else {
            evaluate_node_tree(&doc.root, &effective_context)
        };

        // Step 2: Group nodes into pages based on PageBreak nodes and extract Header/Footer/Watermark
        let mut pages_nodes = Vec::new();
        let mut current_page_nodes = Vec::new();
        let mut doc_header: Option<crate::layout::expr_eval::EvaluatedHeader> = None;
        let mut doc_footer: Option<crate::layout::expr_eval::EvaluatedFooter> = None;
        let mut doc_watermark: Option<crate::layout::expr_eval::EvaluatedWatermark> = None;

        let mut push_node = |child: EvaluatedNode,
                             current: &mut Vec<EvaluatedNode>,
                             pages: &mut Vec<Vec<EvaluatedNode>>| {
            match child {
                EvaluatedNode::PageBreak => {
                    if !current.is_empty() {
                        pages.push(std::mem::take(current));
                    }
                }
                EvaluatedNode::Header(h) => {
                    doc_header = Some(h);
                }
                EvaluatedNode::Footer(f) => {
                    doc_footer = Some(f);
                }
                EvaluatedNode::Watermark(w) => {
                    doc_watermark = Some(w);
                }
                other => {
                    current.push(other);
                }
            }
        };

        for node in evaluated_nodes {
            match node {
                EvaluatedNode::Page(page) => {
                    for child in page.children {
                        push_node(child, &mut current_page_nodes, &mut pages_nodes);
                    }
                }
                other => {
                    push_node(other, &mut current_page_nodes, &mut pages_nodes);
                }
            }
        }
        if !current_page_nodes.is_empty() {
            pages_nodes.push(current_page_nodes);
        }
        if pages_nodes.is_empty() {
            // Guarantee at least one empty page
            pages_nodes.push(Vec::new());
        }
        pages_nodes = paginate_table_pages(pages_nodes, page_height, bottom_margin);

        // Step 3: Run layout computation for each page
        let total_pages = pages_nodes.len();
        let mut pages = Vec::new();

        for page_idx in 0..total_pages {
            let nodes = &pages_nodes[page_idx];
            let mut taffy = taffy::TaffyTree::<()>::new();

            // Build the Taffy parent node for the page content area
            let mut page_root_style = taffy::style::Style::default();
            page_root_style.display = taffy::style::Display::Flex;
            page_root_style.flex_direction = taffy::style::FlexDirection::Column;
            page_root_style.size = taffy::geometry::Size {
                width: taffy::style::Dimension::Length(content_width),
                height: taffy::style::Dimension::Length(content_height),
            };

            let mut taffy_children = Vec::new();
            let mut positioned_elements = Vec::new();
            let mut text_measure_registry = HashMap::new();

            // Render document Watermark behind page content
            if let Some(ref wm) = doc_watermark {
                if let Some(ref text) = wm.props.text {
                    let wm_size = wm.props.font_size.unwrap_or(42.0) as f32;
                    let wm_color = wm
                        .props
                        .color
                        .as_deref()
                        .and_then(Color::from_hex)
                        .unwrap_or(Color::new(220, 224, 230));
                    positioned_elements.push(PositionedElement::Text(TextElement {
                        x: left_margin,
                        y: page_height * 0.45,
                        width: content_width,
                        height: wm_size * 1.5,
                        content: text.clone(),
                        font_family: "Noto Sans Arabic".into(),
                        font_size: wm_size,
                        font_weight: FontWeight::Bold,
                        font_style: FontStyle::Normal,
                        color: wm_color,
                        text_align: TextAlign::Center,
                        vertical_align: VerticalAlign::Top,
                        direction: TextDirection::Rtl,
                        line_height: wm_size * 1.2,
                        clip: false,
                        auto_shrink: false,
                        runs: Vec::new(),
                    }));
                }
            }

            // Render document Header if applicable to this page
            if let Some(ref header) = doc_header {
                let show = if page_idx == 0 {
                    header.props.show_on_first_page.unwrap_or(true)
                } else {
                    true
                };
                if show {
                    let header_h = mm_to_pt(header.props.height);
                    for child in &header.children {
                        if let EvaluatedNode::Text(t) = child {
                            let content =
                                substitute_page_vars(&t.props.content, page_idx + 1, total_pages);
                            let font_size = t.props.font_size as f32;
                            positioned_elements.push(PositionedElement::Text(TextElement {
                                x: left_margin,
                                y: (top_margin * 0.4).max(8.0),
                                width: content_width,
                                height: header_h.max(font_size * 1.4),
                                content,
                                font_family: t.props.font_family.clone(),
                                font_size,
                                font_weight: FontWeight::from_str_opt(
                                    t.props.font_weight.as_deref(),
                                ),
                                font_style: FontStyle::Normal,
                                color: t
                                    .props
                                    .color
                                    .as_deref()
                                    .and_then(Color::from_hex)
                                    .unwrap_or(Color::BLACK),
                                text_align: TextAlign::from_str_opt(t.props.text_align.as_deref()),
                                vertical_align: VerticalAlign::Top,
                                direction: TextDirection::from_str_opt(
                                    t.props.direction.as_deref(),
                                ),
                                line_height: resolve_text_line_height(
                                    font_size,
                                    t.props.line_height,
                                ),
                                clip: false,
                                auto_shrink: false,
                                runs: Vec::new(),
                            }));
                        }
                    }
                }
            }

            for node in nodes {
                // Check if the node has an absolute position. If so, layout absolute.
                if let Some(abs_pos) = get_absolute_position(node) {
                    let elems =
                        layout_absolute_node(node, &abs_pos, 0.0, 0.0, page_width, page_height)?;
                    positioned_elements.extend(elems);
                } else {
                    // Regular in-flow node: add to Taffy tree
                    let taffy_node_id =
                        build_taffy_node(&mut taffy, node, &mut text_measure_registry)?;
                    taffy_children.push((taffy_node_id, node));
                }
            }

            let root_node = taffy
                .new_with_children(
                    page_root_style,
                    &taffy_children.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
                )
                .map_err(|e| {
                    DocforgeError::Render(format!("Failed to create page root taffy node: {:?}", e))
                })?;

            // Compute Taffy layout with measure closure (5 arguments for taffy 0.7.7)
            taffy
                .compute_layout_with_measure(
                    root_node,
                    taffy::geometry::Size {
                        width: taffy::style::AvailableSpace::Definite(content_width),
                        height: taffy::style::AvailableSpace::Definite(content_height),
                    },
                    |known_dimensions, available_space, node_id, _context, _style| {
                        if let Some(text_props) = text_measure_registry.get(&node_id) {
                            let max_w = match known_dimensions.width {
                                Some(w) => w,
                                None => match available_space.width {
                                    taffy::style::AvailableSpace::Definite(w) => w,
                                    _ => content_width, // Default fallback width
                                },
                            };
                            let font_size = text_props.font_size as f32;
                            let line_height =
                                resolve_text_line_height(font_size, text_props.line_height);

                            let (measured_w, height) = measure_text_size(
                                &text_props.content,
                                &text_props.font_family,
                                font_size,
                                line_height,
                                max_w,
                                self,
                            );

                            let final_width = match known_dimensions.width {
                                Some(w) => w,
                                None => measured_w,
                            };

                            taffy::geometry::Size {
                                width: final_width,
                                height,
                            }
                        } else {
                            taffy::geometry::Size {
                                width: known_dimensions.width.unwrap_or(0.0),
                                height: known_dimensions.height.unwrap_or(0.0),
                            }
                        }
                    },
                )
                .map_err(|e| {
                    DocforgeError::Render(format!("Taffy layout computation failed: {:?}", e))
                })?;

            // Extract elements from Taffy tree
            for (node_id, evaluated_node) in taffy_children {
                extract_positioned_elements(
                    &taffy,
                    node_id,
                    evaluated_node,
                    left_margin,
                    top_margin,
                    &mut positioned_elements,
                )?;
            }

            // Render document Footer (including {{page}} / {{total}} page numbering)
            if let Some(ref footer) = doc_footer {
                let show = if page_idx == 0 {
                    footer.props.show_on_first_page.unwrap_or(true)
                } else {
                    true
                };
                if show {
                    let footer_h = mm_to_pt(footer.props.height).max(16.0);
                    let footer_y = (page_height - bottom_margin * 0.65).min(page_height - 14.0);
                    for child in &footer.children {
                        if let EvaluatedNode::Text(t) = child {
                            let content =
                                substitute_page_vars(&t.props.content, page_idx + 1, total_pages);
                            let font_size = t.props.font_size as f32;
                            positioned_elements.push(PositionedElement::Text(TextElement {
                                x: left_margin,
                                y: footer_y,
                                width: content_width,
                                height: footer_h,
                                content,
                                font_family: t.props.font_family.clone(),
                                font_size,
                                font_weight: FontWeight::from_str_opt(
                                    t.props.font_weight.as_deref(),
                                ),
                                font_style: FontStyle::Normal,
                                color: t
                                    .props
                                    .color
                                    .as_deref()
                                    .and_then(Color::from_hex)
                                    .unwrap_or(Color::new(100, 116, 139)),
                                text_align: TextAlign::from_str_opt(t.props.text_align.as_deref()),
                                vertical_align: VerticalAlign::Top,
                                direction: TextDirection::from_str_opt(
                                    t.props.direction.as_deref(),
                                ),
                                line_height: resolve_text_line_height(
                                    font_size,
                                    t.props.line_height,
                                ),
                                clip: false,
                                auto_shrink: false,
                                runs: Vec::new(),
                            }));
                        }
                    }
                    if footer.props.show_page_number.unwrap_or(false) {
                        let fmt = footer
                            .props
                            .page_number_format
                            .as_deref()
                            .unwrap_or("{{page}} / {{total}}");
                        let text = substitute_page_vars(fmt, page_idx + 1, total_pages);
                        positioned_elements.push(PositionedElement::Text(TextElement {
                            x: left_margin,
                            y: footer_y,
                            width: content_width,
                            height: footer_h,
                            content: text,
                            font_family: "Noto Sans Arabic".into(),
                            font_size: 8.5,
                            font_weight: FontWeight::Normal,
                            font_style: FontStyle::Normal,
                            color: Color::new(100, 116, 139),
                            text_align: TextAlign::Center,
                            vertical_align: VerticalAlign::Top,
                            direction: TextDirection::Ltr,
                            line_height: 11.0,
                            clip: false,
                            auto_shrink: false,
                            runs: Vec::new(),
                        }));
                    }
                }
            }

            pages.push(PageLayout {
                width_pt: page_width,
                height_pt: page_height,
                elements: positioned_elements,
            });
        }

        Ok(LayoutResult { pages })
    }

    /// Layout multiple data records onto physical sheets using multi-up arrangement.
    ///
    /// Each record is rendered using the same template document, then placed into
    /// the appropriate slot position on the physical sheet. When all slots on a
    /// sheet are filled, a new sheet page is created automatically.
    ///
    /// # Arguments
    /// * `doc` - The template document (defines template dimensions and content)
    /// * `contexts` - Data contexts for each record to render
    /// * `multi_up_config` - Multi-up layout configuration (sheet size, gaps, etc.)
    ///
    /// # Returns
    /// A `LayoutResult` where each page represents one physical sheet containing
    /// multiple template instances arranged according to the multi-up config.
    pub fn layout_multi_up(
        &self,
        doc: &TemplateDocument,
        contexts: &[Value],
        multi_up_config: &crate::layout::multi_up::MultiUpConfig,
    ) -> Result<LayoutResult, DocforgeError> {
        use crate::layout::multi_up::{generate_cut_lines, paginate_contexts, transform_element};

        let multi_up = multi_up_config.compute_layout();
        let slot_scale = if multi_up_config.scale_to_fit {
            let first_slot = multi_up.slots.first();
            first_slot
                .map(|s| {
                    (s.width_pt
                        / crate::render::types::mm_to_pt(multi_up_config.template_width_mm)
                            .max(1.0))
                    .min(1.0)
                })
                .unwrap_or(1.0)
        } else {
            1.0
        };
        let mut pages = Vec::new();
        let cut_lines = generate_cut_lines(&multi_up, multi_up_config);

        if multi_up.items_per_sheet == 1 {
            if let Some(slot) = multi_up.slots.first() {
                for ctx in contexts {
                    let single_result = self.layout(doc, ctx)?;
                    for single_page in &single_result.pages {
                        let mut sheet_elements: Vec<_> = single_page
                            .elements
                            .iter()
                            .map(|element| {
                                transform_element(element, slot.x_pt, slot.y_pt, slot_scale)
                            })
                            .collect();
                        sheet_elements.extend(cut_lines.iter().cloned());
                        pages.push(PageLayout {
                            width_pt: multi_up.sheet_width_pt,
                            height_pt: multi_up.sheet_height_pt,
                            elements: sheet_elements,
                        });
                    }
                }
            }
        } else {
            let chunks = paginate_contexts(contexts, multi_up.items_per_sheet);
            pages.reserve(chunks.len());

            for chunk in chunks {
                let mut sheet_elements = Vec::new();

                for (i, ctx) in chunk.iter().enumerate() {
                    if i >= multi_up.slots.len() {
                        break; // Safety guard
                    }
                    let slot = &multi_up.slots[i];

                    // Layout the template for this single record
                    let single_result = self.layout(doc, ctx)?;

                    // Take elements from the first page only (multi-up templates are single-page)
                    if let Some(first_page) = single_result.pages.first() {
                        for element in &first_page.elements {
                            sheet_elements
                                .push(transform_element(element, slot.x_pt, slot.y_pt, slot_scale));
                        }
                    }
                }

                // Add cut guide lines if enabled
                sheet_elements.extend(cut_lines.iter().cloned());

                pages.push(PageLayout {
                    width_pt: multi_up.sheet_width_pt,
                    height_pt: multi_up.sheet_height_pt,
                    elements: sheet_elements,
                });
            }
        }

        // Ensure at least one empty page if no contexts provided
        if pages.is_empty() {
            pages.push(PageLayout {
                width_pt: multi_up.sheet_width_pt,
                height_pt: multi_up.sheet_height_pt,
                elements: Vec::new(),
            });
        }

        Ok(LayoutResult { pages })
    }
}

// ── Table Pagination Helper ────────────────────────────────────

fn compute_table_rows_per_page(
    pos: &crate::model::document::Position,
    show_header: bool,
    style: Option<&crate::model::nodes::TableStyle>,
    page_height: f32,
    bottom_margin: f32,
) -> usize {
    let table_y = mm_to_pt(pos.y);
    let max_bottom = (page_height - bottom_margin).max(table_y + 20.0);
    let pos_height_mm = pos
        .height
        .as_ref()
        .and_then(|v| v.as_f64().or_else(|| v.as_str()?.parse::<f64>().ok()));
    let avail_h = match pos_height_mm {
        Some(h) if h > 0.0 => mm_to_pt(h).min(max_bottom - table_y),
        _ => max_bottom - table_y,
    };
    let header_font_size = style.and_then(|s| s.header_font_size).unwrap_or(9.0) as f32;
    let padding = style.and_then(|s| s.padding).unwrap_or(3.5) as f32;
    let header_h = if show_header {
        style
            .and_then(|s| s.header_height)
            .unwrap_or_else(|| (header_font_size as f64 * 1.35 + padding as f64 * 2.0).max(22.0))
            as f32
    } else {
        0.0
    };
    let row_h = style.and_then(|s| s.row_height).unwrap_or(20.0).max(6.0) as f32;
    ((avail_h - header_h) / row_h).floor().max(1.0) as usize
}

fn find_first_table_capacity(
    node: &TemplateNode,
    page_height: f32,
    bottom_margin: f32,
) -> Option<usize> {
    match node {
        TemplateNode::Table(t) => {
            let pos = t.position.as_ref()?;
            let (show_header, style) = match &t.props {
                crate::model::nodes::TablePropsWrapper::Typed(p) => {
                    (p.show_header, p.style.as_ref())
                }
                crate::model::nodes::TablePropsWrapper::Legacy(_) => (true, None),
            };
            Some(compute_table_rows_per_page(
                pos,
                show_header,
                style,
                page_height,
                bottom_margin,
            ))
        }
        TemplateNode::Page(p) => p
            .children
            .iter()
            .find_map(|c| find_first_table_capacity(c, page_height, bottom_margin)),
        TemplateNode::Frame(f) => f
            .children
            .iter()
            .find_map(|ch| find_first_table_capacity(ch, page_height, bottom_margin)),
        TemplateNode::Grid(g) => g
            .children
            .iter()
            .find_map(|ch| find_first_table_capacity(ch, page_height, bottom_margin)),
        _ => None,
    }
}

/// Computes how many data rows fit in the template's first table per page.
pub fn table_rows_per_page(doc: &TemplateDocument) -> Option<usize> {
    let (_, page_height) = get_page_dimensions(&doc.meta.page_setup);
    let bottom_margin = mm_to_pt(doc.meta.page_setup.margins.bottom);
    if !doc.pages.is_empty() {
        doc.pages.iter().find_map(|p| {
            p.children
                .iter()
                .find_map(|c| find_first_table_capacity(c, page_height, bottom_margin))
        })
    } else {
        find_first_table_capacity(&doc.root, page_height, bottom_margin)
    }
}

fn paginate_table_pages(
    pages_nodes: Vec<Vec<EvaluatedNode>>,
    page_height: f32,
    bottom_margin: f32,
) -> Vec<Vec<EvaluatedNode>> {
    let mut result = Vec::with_capacity(pages_nodes.len());
    for page in pages_nodes {
        let split_target = page.iter().enumerate().find_map(|(idx, node)| {
            let EvaluatedNode::Table(t) = node else {
                return None;
            };
            let rows = t.props.rows.as_ref()?;
            if rows.len() <= 1 {
                return None;
            }
            let pos = t.position.as_ref()?;
            let rows_per_page = compute_table_rows_per_page(
                pos,
                t.props.show_header,
                t.props.style.as_ref(),
                page_height,
                bottom_margin,
            );
            if rows.len() > rows_per_page {
                Some((idx, rows_per_page))
            } else {
                None
            }
        });

        let Some((table_idx, rows_per_page)) = split_target else {
            result.push(page);
            continue;
        };

        let total_rows = match &page[table_idx] {
            EvaluatedNode::Table(t) => t.props.rows.as_ref().map(|r| r.len()).unwrap_or(0),
            _ => 0,
        };
        let chunk_count = total_rows.div_ceil(rows_per_page);
        for chunk_idx in 0..chunk_count {
            let start = chunk_idx * rows_per_page;
            let end = (start + rows_per_page).min(total_rows);
            let mut new_page = page.clone();
            if let EvaluatedNode::Table(ref mut t) = new_page[table_idx] {
                if let Some(ref mut rows) = t.props.rows {
                    *rows = rows[start..end].to_vec();
                }
                if chunk_idx + 1 < chunk_count {
                    t.props.show_totals = false;
                }
            }
            result.push(new_page);
        }
    }
    result
}

// ── Absolute Position Layout ──────────────────────────────────

fn get_absolute_position(node: &EvaluatedNode) -> Option<crate::model::document::Position> {
    match node {
        EvaluatedNode::Frame(n) => n.props.position.clone(),
        EvaluatedNode::Text(n) => n.props.position.clone(),
        EvaluatedNode::Image(n) => n.props.position.clone(),
        EvaluatedNode::Shape(n) => n.props.position.clone(),
        EvaluatedNode::Table(n) => n.position.clone(),
        EvaluatedNode::Barcode(n) => n.props.position.clone(),
        EvaluatedNode::QRCode(n) => n.props.position.clone(),
        EvaluatedNode::Separator(n) => n.props.position.clone(),
        _ => None,
    }
}

fn build_image_element(
    n: &crate::layout::expr_eval::EvaluatedImage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> Result<ImageElement, DocforgeError> {
    let (mime, data) = match n.props.src.as_deref() {
        Some(src) => crate::render::image_loader::decode_data_uri(src)?
            .unwrap_or_else(|| ("image/png".to_string(), Vec::new())),
        None => ("image/png".to_string(), Vec::new()),
    };

    let fit = n.props.fit.as_deref().unwrap_or("contain");
    let mut draw_x = x;
    let mut draw_y = y;
    let mut draw_w = w;
    let mut draw_h = h;

    if !data.is_empty() && w > 0.0 && h > 0.0 && fit != "fill" {
        if let Ok(reader) =
            image::ImageReader::new(std::io::Cursor::new(&data)).with_guessed_format()
        {
            if let Ok((nat_w, nat_h)) = reader.into_dimensions() {
                if nat_w > 0 && nat_h > 0 {
                    let (fw, fh) =
                        crate::render::image_loader::fit_dimensions(nat_w, nat_h, w, h, fit);
                    draw_x = x + (w - fw) / 2.0;
                    draw_y = y + (h - fh) / 2.0;
                    draw_w = fw;
                    draw_h = fh;
                }
            }
        }
    }

    Ok(ImageElement {
        x: draw_x,
        y: draw_y,
        width: draw_w,
        height: draw_h,
        data,
        mime_type: mime,
    })
}

fn parse_json_dimension(val: &Value, parent_size: f32) -> f32 {
    match val {
        Value::Number(n) => mm_to_pt(n.as_f64().unwrap_or(0.0)),
        Value::String(s) => {
            let s_trimmed = s.trim();
            if s_trimmed.ends_with('%') {
                if let Ok(pct) = s_trimmed[..s_trimmed.len() - 1].parse::<f32>() {
                    parent_size * (pct / 100.0)
                } else {
                    0.0
                }
            } else if s_trimmed.ends_with("px") {
                if let Ok(px) = s_trimmed[..s_trimmed.len() - 2].parse::<f32>() {
                    px * PX_TO_PT
                } else {
                    0.0
                }
            } else if s_trimmed.ends_with("mm") {
                if let Ok(mm) = s_trimmed[..s_trimmed.len() - 2].parse::<f64>() {
                    mm_to_pt(mm)
                } else {
                    0.0
                }
            } else if let Ok(v) = s_trimmed.parse::<f64>() {
                mm_to_pt(v)
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

fn layout_absolute_node(
    node: &EvaluatedNode,
    pos: &crate::model::document::Position,
    margin_left: f32,
    margin_top: f32,
    parent_w: f32,
    parent_h: f32,
) -> Result<Vec<PositionedElement>, DocforgeError> {
    let x = mm_to_pt(pos.x) + margin_left;
    let y = mm_to_pt(pos.y) + margin_top;
    let w = parse_json_dimension(&pos.width, parent_w);
    let h = pos
        .height
        .as_ref()
        .map(|val| parse_json_dimension(val, parent_h))
        .unwrap_or(0.0);

    match node {
        EvaluatedNode::Text(n) => {
            Ok(vec![PositionedElement::Text(build_text_element(
                &n.props, x, y, w, h,
            ))])
        }
        EvaluatedNode::Image(n) => Ok(vec![PositionedElement::Image(build_image_element(
            n, x, y, w, h,
        )?)]),
        EvaluatedNode::Shape(n) => {
            let fill = n.props.fill.as_deref().and_then(Color::from_hex);
            let stroke = n.props.stroke.as_deref().and_then(Color::from_hex);
            Ok(vec![PositionedElement::Rect(RectElement {
                x,
                y,
                width: w,
                height: h,
                fill,
                stroke,
                stroke_width: n.props.stroke_width.unwrap_or(0.0) as f32,
                border_radius: 0.0,
            })])
        }
        EvaluatedNode::Table(t) => layout_table_elements(t, x, y, w, h),
        EvaluatedNode::Barcode(n) => {
            let format = crate::render::barcode_gen::BarcodeFormat::from_str(&n.props.format)
                .unwrap_or(crate::render::barcode_gen::BarcodeFormat::Code128);
            let svg_content =
                crate::render::barcode_gen::generate_barcode_svg(format, &n.props.data, w, h)?;
            Ok(vec![PositionedElement::BarcodeSvg(SvgElement {
                x,
                y,
                width: w,
                height: h,
                svg_content,
            })])
        }
        EvaluatedNode::QRCode(n) => {
            let correction =
                crate::render::barcode_gen::QrErrorCorrection::from_str(&n.props.error_correction);
            let size = if pos.height.is_some() { w.min(h) } else { w };
            let svg_content = crate::render::barcode_gen::generate_qr_svg(
                &n.props.data,
                size,
                correction,
                "#000000",
                "#ffffff",
            )?;
            Ok(vec![PositionedElement::QrCodeSvg(SvgElement {
                x,
                y,
                width: size,
                height: size,
                svg_content,
            })])
        }
        EvaluatedNode::Separator(n) => {
            let col = Color::from_hex(n.props.color.as_deref().unwrap_or("#cccccc"))
                .unwrap_or(Color::new(204, 204, 204));
            let x2 = if n.props.direction == "horizontal" {
                x + w
            } else {
                x
            };
            let y2 = if n.props.direction == "horizontal" {
                y
            } else {
                y + h
            };

            Ok(vec![PositionedElement::Line(LineElement {
                x1: x,
                y1: y,
                x2,
                y2,
                color: col,
                width: n.props.thickness.unwrap_or(1.0) as f32,
            })])
        }
        EvaluatedNode::Frame(n) => {
            let mut elements = Vec::new();
            let mut in_flow_children = Vec::new();

            for child in &n.children {
                if let Some(child_pos) = get_absolute_position(child) {
                    let child_elems = layout_absolute_node(child, &child_pos, x, y, w, h)?;
                    elements.extend(child_elems);
                } else {
                    in_flow_children.push(child);
                }
            }

            if !in_flow_children.is_empty() {
                let mut taffy: taffy::TaffyTree<()> = taffy::TaffyTree::new();
                let mut text_measure_registry: HashMap<taffy::prelude::NodeId, TextProps> =
                    HashMap::new();
                let mut child_ids = Vec::with_capacity(in_flow_children.len());
                for child in &in_flow_children {
                    child_ids.push(build_taffy_node(
                        &mut taffy,
                        child,
                        &mut text_measure_registry,
                    )?);
                }
                let mut container_style = taffy::style::Style {
                    display: taffy::style::Display::Flex,
                    flex_direction: if n.props.layout == "flex" {
                        taffy::style::FlexDirection::Column
                    } else {
                        taffy::style::FlexDirection::Row
                    },
                    size: taffy::geometry::Size {
                        width: taffy::style::Dimension::Length(w),
                        height: taffy::style::Dimension::Length(h),
                    },
                    ..Default::default()
                };
                if let Some(gap) = n.props.gap {
                    container_style.gap = taffy::geometry::Size {
                        width: taffy::style::LengthPercentage::Length(mm_to_pt(gap)),
                        height: taffy::style::LengthPercentage::Length(mm_to_pt(gap)),
                    };
                }
                let root_id = taffy
                    .new_with_children(container_style, &child_ids)
                    .map_err(|e| {
                        DocforgeError::Render(format!("Failed to create frame taffy root: {:?}", e))
                    })?;
                taffy
                    .compute_layout(
                        root_id,
                        taffy::geometry::Size {
                            width: taffy::style::AvailableSpace::Definite(w),
                            height: taffy::style::AvailableSpace::Definite(h),
                        },
                    )
                    .map_err(|e| {
                        DocforgeError::Render(format!("Failed to compute frame layout: {:?}", e))
                    })?;
                for (i, &child_id) in child_ids.iter().enumerate() {
                    if let Some(child_eval) = in_flow_children.get(i) {
                        extract_positioned_elements(
                            &taffy,
                            child_id,
                            child_eval,
                            x,
                            y,
                            &mut elements,
                        )?;
                    }
                }
            }

            Ok(elements)
        }
        EvaluatedNode::Spacer(_) | EvaluatedNode::PageBreak => Ok(vec![]),
        _ => Err(DocforgeError::Render(
            "Unsupported node type for absolute layout".to_string(),
        )),
    }
}

fn substitute_page_vars(template: &str, page: usize, total: usize) -> String {
    let ctx = serde_json::json!({
        "page": page,
        "total": total,
        "pageNumber": page,
        "totalPages": total,
        "$system": {
            "page": page,
            "totalPages": total,
            "pageNumber": page,
        }
    });
    evaluate_expression(template, &ctx)
}

fn format_table_cell(raw_val: Option<&Value>, col: &crate::model::nodes::TableColumnDef) -> String {
    let val = match raw_val {
        Some(v) if !v.is_null() => v,
        _ => return col.default_value.clone().unwrap_or_else(|| "-".to_string()),
    };

    if let Some(ref fmt_spec) = col.format {
        let trimmed = fmt_spec.trim();
        if !trimmed.is_empty() {
            let mut parts = trimmed.split(':');
            let fmt_name = parts.next().unwrap_or("");
            let args: Vec<String> = parts.map(|s| s.to_string()).collect();
            let formatted = format_value(fmt_name, val, &args);
            return match formatted {
                Value::String(s) => s,
                Value::Number(n) => n.to_string(),
                Value::Bool(b) => b.to_string(),
                Value::Null => col.default_value.clone().unwrap_or_else(|| "-".to_string()),
                other => other.to_string(),
            };
        }
    }

    match val {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}

fn compute_column_aggregate(
    rows: &[&Value],
    col: &crate::model::nodes::TableColumnDef,
    total_type: &str,
    is_rtl: bool,
    is_subtotal: bool,
) -> String {
    let nums = || -> Vec<f64> {
        rows.iter()
            .filter_map(|r| resolve_path(r, &col.field))
            .filter_map(|v| match v {
                Value::Number(n) => n.as_f64(),
                Value::String(s) => s.trim().parse::<f64>().ok(),
                _ => None,
            })
            .collect()
    };

    match total_type.to_lowercase().as_str() {
        "sum" => {
            let sum: f64 = nums().into_iter().sum();
            if (sum - sum.round()).abs() < 1e-6 {
                format!("{:.0}", sum.round())
            } else {
                format!("{:.2}", sum)
            }
        }
        "avg" | "average" => {
            let values = nums();
            if !values.is_empty() {
                let avg = values.iter().sum::<f64>() / values.len() as f64;
                format!("{:.2}", avg)
            } else {
                "-".to_string()
            }
        }
        "min" => {
            let values = nums();
            values
                .into_iter()
                .reduce(f64::min)
                .map(|m| {
                    if (m - m.round()).abs() < 1e-6 {
                        format!("{:.0}", m.round())
                    } else {
                        format!("{:.2}", m)
                    }
                })
                .unwrap_or_else(|| "-".to_string())
        }
        "max" => {
            let values = nums();
            values
                .into_iter()
                .reduce(f64::max)
                .map(|m| {
                    if (m - m.round()).abs() < 1e-6 {
                        format!("{:.0}", m.round())
                    } else {
                        format!("{:.2}", m)
                    }
                })
                .unwrap_or_else(|| "-".to_string())
        }
        "count" => rows
            .iter()
            .filter(|r| {
                resolve_path(r, &col.field)
                    .map(|v| !v.is_null())
                    .unwrap_or(false)
            })
            .count()
            .to_string(),
        "label" => {
            if is_subtotal {
                if is_rtl {
                    "المجموع الفرعي".to_string()
                } else {
                    "Subtotal".to_string()
                }
            } else if is_rtl {
                "المجموع".to_string()
            } else {
                "Total".to_string()
            }
        }
        _ => String::new(),
    }
}

fn evaluate_conditional_format_style(
    row: &Value,
    rules: Option<&[crate::model::nodes::ConditionalFormat]>,
) -> (Option<Color>, Option<Color>) {
    let Some(rules) = rules else {
        return (None, None);
    };
    for rule in rules {
        let val = resolve_path(row, &rule.field).unwrap_or(Value::Null);
        let matched = match rule.operator.to_lowercase().as_str() {
            "eq" | "==" => val == rule.value,
            "neq" | "!=" => val != rule.value,
            "gt" | ">" => val
                .as_f64()
                .zip(rule.value.as_f64())
                .is_some_and(|(a, b)| a > b),
            "gte" | ">=" => val
                .as_f64()
                .zip(rule.value.as_f64())
                .is_some_and(|(a, b)| a >= b),
            "lt" | "<" => val
                .as_f64()
                .zip(rule.value.as_f64())
                .is_some_and(|(a, b)| a < b),
            "lte" | "<=" => val
                .as_f64()
                .zip(rule.value.as_f64())
                .is_some_and(|(a, b)| a <= b),
            "contains" => val
                .as_str()
                .zip(rule.value.as_str())
                .is_some_and(|(a, b)| a.contains(b)),
            _ => false,
        };
        if matched {
            let bg = rule
                .style
                .get("backgroundColor")
                .or_else(|| rule.style.get("bgColor"))
                .and_then(Value::as_str)
                .and_then(Color::from_hex);
            let fg = rule
                .style
                .get("color")
                .or_else(|| rule.style.get("textColor"))
                .and_then(Value::as_str)
                .and_then(Color::from_hex);
            return (bg, fg);
        }
    }
    (None, None)
}

/// Computes positioned elements for a table node.
/// Supports dynamic visible columns, row filtering, sorting, grouping with subtotals,
/// nested dot-path field lookup, cell formatters, conditional formatting, and full totals.
pub fn layout_table_elements(
    table: &EvaluatedTable,
    x: f32,
    y: f32,
    table_w: f32,
    table_h: f32,
) -> Result<Vec<PositionedElement>, DocforgeError> {
    let visible_cols: Vec<&crate::model::nodes::TableColumnDef> = table
        .props
        .columns
        .iter()
        .filter(|c| c.is_visible)
        .collect();
    if visible_cols.is_empty() {
        return Ok(Vec::new());
    }
    let cols = &visible_cols;

    let mut elements = Vec::new();
    let num_cols = cols.len();

    // 1. Resolve target table width
    let target_w = if table_w > 0.0 { table_w } else { 500.0 };

    // 2. Compute individual column widths
    let mut col_widths = Vec::with_capacity(num_cols);
    let mut auto_count = 0usize;
    let mut fixed_sum = 0.0f32;

    for col in cols {
        if let Some(ref w_str) = col.width {
            let trimmed = w_str.trim();
            if trimmed.ends_with('%') {
                if let Ok(pct) = trimmed[..trimmed.len() - 1].parse::<f32>() {
                    let w = target_w * (pct / 100.0);
                    col_widths.push(Some(w));
                    fixed_sum += w;
                    continue;
                }
            } else if trimmed.ends_with("px") {
                if let Ok(px) = trimmed[..trimmed.len() - 2].parse::<f32>() {
                    let w = px * PX_TO_PT;
                    col_widths.push(Some(w));
                    fixed_sum += w;
                    continue;
                }
            } else if trimmed.ends_with("mm") {
                if let Ok(mm) = trimmed[..trimmed.len() - 2].parse::<f64>() {
                    let w = mm_to_pt(mm);
                    col_widths.push(Some(w));
                    fixed_sum += w;
                    continue;
                }
            } else if trimmed.ends_with("pt") {
                if let Ok(pt) = trimmed[..trimmed.len() - 2].parse::<f32>() {
                    col_widths.push(Some(pt));
                    fixed_sum += pt;
                    continue;
                }
            } else if let Ok(val) = trimmed.parse::<f64>() {
                let w = mm_to_pt(val);
                col_widths.push(Some(w));
                fixed_sum += w;
                continue;
            }
        }
        col_widths.push(None);
        auto_count += 1;
    }

    // Distribute remaining width to auto columns
    let auto_w = if auto_count > 0 {
        ((target_w - fixed_sum).max(0.0)) / (auto_count as f32)
    } else {
        0.0
    };

    let mut resolved_col_widths: Vec<f32> = col_widths
        .into_iter()
        .map(|w_opt| w_opt.unwrap_or_else(|| auto_w.max(25.0)))
        .collect();

    let raw_table_w: f32 = resolved_col_widths.iter().sum();
    if raw_table_w > target_w && raw_table_w > 0.0 {
        let scale = target_w / raw_table_w;
        for w in &mut resolved_col_widths {
            *w *= scale;
        }
    }

    let actual_table_w: f32 = resolved_col_widths.iter().sum();

    // 3. Direction (RTL vs LTR)
    let is_rtl = table
        .props
        .direction
        .as_deref()
        .or_else(|| {
            table
                .props
                .style
                .as_ref()
                .and_then(|s| s.direction.as_deref())
        })
        .map(|d| d.eq_ignore_ascii_case("rtl"))
        .unwrap_or_else(|| {
            cols.iter().any(|c| {
                c.header
                    .chars()
                    .any(|ch| ('\u{0600}'..='\u{06FF}').contains(&ch))
                    || c.header_ar
                        .as_ref()
                        .map(|ar| ar.chars().any(|ch| ('\u{0600}'..='\u{06FF}').contains(&ch)))
                        .unwrap_or(false)
            })
        });

    let mut col_x = Vec::with_capacity(num_cols);
    if is_rtl {
        let mut accum = 0.0f32;
        for &w in &resolved_col_widths {
            col_x.push(x + actual_table_w - accum - w);
            accum += w;
        }
    } else {
        let mut accum = 0.0f32;
        for &w in &resolved_col_widths {
            col_x.push(x + accum);
            accum += w;
        }
    }

    // 4. Styles
    let style = table.props.style.as_ref();
    let header_bg_col =
        resolve_header_background_color(style.and_then(|s| s.header_bg_color.as_deref()));
    let header_text_col = style
        .and_then(|s| s.header_text_color.as_deref())
        .and_then(Color::from_hex)
        .unwrap_or(Color::new(30, 41, 59)); // #1e293b
    let header_font_size = style.and_then(|s| s.header_font_size).unwrap_or(9.0) as f32;
    let header_font_weight = style
        .and_then(|s| s.header_font_weight.as_deref())
        .map(|w| FontWeight::from_str_opt(Some(w)))
        .unwrap_or(FontWeight::Bold);
    let row_bg_col = style
        .and_then(|s| s.row_bg_color.as_deref())
        .and_then(Color::from_hex);
    let alt_row_bg_col = style
        .and_then(|s| s.alt_row_bg_color.as_deref())
        .and_then(Color::from_hex);
    let mut font_size = style.and_then(|s| s.font_size).unwrap_or(8.5) as f32;
    let table_font_weight = style
        .and_then(|s| s.font_weight.as_deref())
        .map(|w| FontWeight::from_str_opt(Some(w)))
        .unwrap_or(FontWeight::Normal);
    let table_text_color = style
        .and_then(|s| s.text_color.as_deref())
        .and_then(Color::from_hex)
        .unwrap_or(Color::BLACK);
    let col_font_weights: Vec<FontWeight> = cols
        .iter()
        .map(|c| {
            c.font_weight
                .as_deref()
                .map(|w| FontWeight::from_str_opt(Some(w)))
                .unwrap_or(table_font_weight)
        })
        .collect();
    let col_text_colors: Vec<Option<Color>> = cols
        .iter()
        .map(|c| c.text_color.as_deref().and_then(Color::from_hex))
        .collect();
    let font_family = style
        .and_then(|s| s.font_family.as_deref())
        .unwrap_or("Noto Sans Arabic")
        .to_string();
    let mut padding = style.and_then(|s| s.padding).unwrap_or(3.5) as f32;
    let mut header_font_size = header_font_size;
    let mut header_h = style
        .and_then(|s| s.header_height)
        .unwrap_or_else(|| (header_font_size as f64 * 1.35 + padding as f64 * 2.0).max(22.0))
        as f32;
    let mut row_h = style.and_then(|s| s.row_height).unwrap_or(20.0) as f32;

    if table.props.show_header {
        let max_header_lines = cols
            .iter()
            .enumerate()
            .map(|(i, col)| {
                let text = if is_rtl {
                    col.header_ar.as_deref().unwrap_or(&col.header)
                } else {
                    &col.header
                };
                let avail_w = (resolved_col_widths[i] - 2.0 * padding).max(12.0);
                let approx_char_w = (header_font_size * 0.52).max(3.0);
                let chars_per_line = (avail_w / approx_char_w).floor().max(1.0) as usize;
                text.split('\n')
                    .map(|line| line.chars().count().max(1).div_ceil(chars_per_line))
                    .sum::<usize>()
                    .clamp(1, 3)
            })
            .max()
            .unwrap_or(1);
        let min_header_h = (max_header_lines as f32) * (header_font_size * 1.3) + (padding * 2.0);
        header_h = header_h.max(min_header_h);
    }
    let border_color = style
        .and_then(|s| s.border_color.as_deref())
        .and_then(Color::from_hex)
        .unwrap_or(Color::new(148, 163, 184)); // slate-400
    let border_width = style.and_then(|s| s.border_width).unwrap_or(0.75) as f32;
    let show_grid = table.props.show_grid;
    let show_border = table.props.show_border;

    let has_grouped_header = table.props.show_header
        && cols.iter().any(|c| {
            let lbl = if is_rtl {
                c.parent_group_ar.as_deref().or(c.parent_group.as_deref())
            } else {
                c.parent_group.as_deref().or(c.parent_group_ar.as_deref())
            };
            lbl.is_some_and(|s| !s.trim().is_empty())
        });
    let mut group_header_h = if has_grouped_header {
        (header_h * 0.82).max(14.0)
    } else {
        0.0
    };

    let rows_slice = table.props.rows.as_deref().unwrap_or(&[]);
    if table.props.fit_to_bounds && table_h > 0.0 {
        let natural_h = (if table.props.show_header {
            group_header_h + header_h
        } else {
            0.0
        }) + (rows_slice.len() as f32) * row_h
            + (if table.props.show_totals && !rows_slice.is_empty() {
                row_h
            } else {
                0.0
            });
        if natural_h > table_h && natural_h > 0.0 {
            let fit_scale = (table_h / natural_h).clamp(0.42, 1.0);
            group_header_h *= fit_scale;
            header_h *= fit_scale;
            row_h *= fit_scale;
            header_font_size *= fit_scale;
            font_size *= fit_scale;
            padding *= fit_scale;
        }
    }

    let mut current_y = y;

    // 5. Render Header Row (supports 2-level grouped headers via parentGroup / parentGroupAr)
    if table.props.show_header {
        let total_header_h = group_header_h + header_h;
        if let Some(bg) = header_bg_col {
            elements.push(PositionedElement::Rect(RectElement {
                x,
                y: current_y,
                width: actual_table_w,
                height: total_header_h,
                fill: Some(bg),
                stroke: None,
                stroke_width: 0.0,
                border_radius: 0.0,
            }));
        }

        let col_group_label = |c: &crate::model::nodes::TableColumnDef| -> Option<String> {
            let raw = if is_rtl {
                c.parent_group_ar.as_deref().or(c.parent_group.as_deref())
            } else {
                c.parent_group.as_deref().or(c.parent_group_ar.as_deref())
            };
            raw.map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };

        if has_grouped_header {
            let mut gi = 0usize;
            while gi < num_cols {
                let Some(grp) = col_group_label(cols[gi]) else {
                    gi += 1;
                    continue;
                };
                let mut gj = gi + 1;
                while gj < num_cols && col_group_label(cols[gj]).as_deref() == Some(grp.as_str()) {
                    gj += 1;
                }
                let grp_w: f32 = resolved_col_widths[gi..gj].iter().sum();
                let grp_x = if is_rtl { col_x[gj - 1] } else { col_x[gi] };
                elements.push(PositionedElement::Text(TextElement {
                    x: grp_x + padding,
                    y: current_y + padding * 0.5,
                    width: (grp_w - 2.0 * padding).max(1.0),
                    height: (group_header_h - padding).max(header_font_size),
                    content: grp,
                    font_family: font_family.clone(),
                    font_size: (header_font_size * 0.95).max(5.0),
                    font_weight: header_font_weight,
                    font_style: FontStyle::Normal,
                    color: header_text_col,
                    text_align: TextAlign::Center,
                    vertical_align: VerticalAlign::Middle,
                    direction: if is_rtl {
                        TextDirection::Rtl
                    } else {
                        TextDirection::Ltr
                    },
                    line_height: header_font_size * 1.15,
                    clip: true,
                    auto_shrink: true,
                    runs: Vec::new(),
                }));
                if show_grid {
                    elements.push(PositionedElement::Line(LineElement {
                        x1: grp_x,
                        y1: current_y + group_header_h,
                        x2: grp_x + grp_w,
                        y2: current_y + group_header_h,
                        color: border_color,
                        width: border_width * 0.8,
                    }));
                }
                gi = gj;
            }
        }

        for (i, col) in cols.iter().enumerate() {
            let col_w = resolved_col_widths[i];
            let cell_x = col_x[i];
            let text_content = if is_rtl {
                col.header_ar.as_deref().unwrap_or(&col.header)
            } else {
                &col.header
            };

            let align = TextAlign::from_str_opt(
                col.header_alignment.as_deref().or(col.alignment.as_deref()),
            );
            let in_group = has_grouped_header && col_group_label(col).is_some();
            let leaf_y = if has_grouped_header && in_group {
                current_y + group_header_h
            } else {
                current_y
            };
            let leaf_h = if has_grouped_header && !in_group {
                total_header_h
            } else {
                header_h
            };

            elements.push(PositionedElement::Text(TextElement {
                x: cell_x + padding,
                y: leaf_y + padding,
                width: (col_w - 2.0 * padding).max(1.0),
                height: (leaf_h - 2.0 * padding).max(header_font_size),
                content: text_content.to_string(),
                font_family: font_family.clone(),
                font_size: header_font_size,
                font_weight: header_font_weight,
                font_style: FontStyle::Normal,
                color: header_text_col,
                text_align: align,
                vertical_align: VerticalAlign::Middle,
                direction: if is_rtl {
                    TextDirection::Rtl
                } else {
                    TextDirection::Ltr
                },
                line_height: header_font_size * 1.2,
                clip: true,
                auto_shrink: true,
                runs: Vec::new(),
            }));
        }

        current_y += total_header_h;
    }

    // 6. Prepare Rows: Filter -> Sort -> Group (optional)
    let raw_rows = table.props.rows.as_deref().unwrap_or(&[]);
    let mut processed_rows: Vec<&Value> = raw_rows
        .iter()
        .filter(|row| {
            table
                .props
                .filter
                .as_deref()
                .filter(|f| !f.trim().is_empty())
                .map(|f| evaluate_condition(f, row))
                .unwrap_or(true)
        })
        .collect();

    if let Some(ref sort_field) = table.props.sort_by {
        if !sort_field.trim().is_empty() {
            let desc = table
                .props
                .sort_direction
                .as_deref()
                .is_some_and(|d| d.eq_ignore_ascii_case("desc"));
            processed_rows.sort_by(|a, b| {
                let va = resolve_path(a, sort_field);
                let vb = resolve_path(b, sort_field);
                let cmp = match (
                    va.as_ref().and_then(Value::as_f64),
                    vb.as_ref().and_then(Value::as_f64),
                ) {
                    (Some(na), Some(nb)) => {
                        na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal)
                    }
                    _ => {
                        let sa = va.map(|v| v.to_string()).unwrap_or_default();
                        let sb = vb.map(|v| v.to_string()).unwrap_or_default();
                        sa.cmp(&sb)
                    }
                };
                if desc {
                    cmp.reverse()
                } else {
                    cmp
                }
            });
        }
    }

    // Group rows if group_by is specified (preserving first-seen group order)
    let grouped_rows: Vec<(Option<String>, Vec<&Value>)> = if let Some(ref group_field) = table
        .props
        .group_by
        .as_deref()
        .filter(|g| !g.trim().is_empty())
    {
        let mut group_order: Vec<String> = Vec::new();
        let mut group_map: HashMap<String, Vec<&Value>> = HashMap::new();
        for row in &processed_rows {
            let key = resolve_path(row, group_field)
                .map(|v| match v {
                    Value::String(s) => s,
                    Value::Number(n) => n.to_string(),
                    Value::Null => "-".to_string(),
                    other => other.to_string(),
                })
                .unwrap_or_else(|| "-".to_string());
            if !group_map.contains_key(&key) {
                group_order.push(key.clone());
            }
            group_map.entry(key).or_default().push(*row);
        }
        group_order
            .into_iter()
            .map(|k| {
                let items = group_map.remove(&k).unwrap_or_default();
                (Some(k), items)
            })
            .collect()
    } else {
        vec![(None, processed_rows.clone())]
    };

    let mut global_row_idx = 0usize;
    for (group_label_opt, group_items) in &grouped_rows {
        // Render Group Header Row if grouped
        if let Some(group_label) = group_label_opt {
            elements.push(PositionedElement::Rect(RectElement {
                x,
                y: current_y,
                width: actual_table_w,
                height: row_h,
                fill: Some(Color::new(226, 232, 240)),
                stroke: None,
                stroke_width: 0.0,
                border_radius: 0.0,
            }));
            let text_y = current_y + ((row_h - font_size) * 0.35).max(1.0);
            elements.push(PositionedElement::Text(TextElement {
                x: x + padding,
                y: text_y,
                width: (actual_table_w - 2.0 * padding).max(1.0),
                height: row_h,
                content: group_label.clone(),
                font_family: font_family.clone(),
                font_size,
                font_weight: FontWeight::Bold,
                font_style: FontStyle::Normal,
                color: Color::new(15, 23, 42),
                text_align: TextAlign::Start,
                vertical_align: VerticalAlign::Middle,
                direction: if is_rtl {
                    TextDirection::Rtl
                } else {
                    TextDirection::Ltr
                },
                line_height: font_size * 1.2,
                clip: true,
                auto_shrink: false,
                runs: Vec::new(),
            }));
            current_y += row_h;
        }

        // Render Data Rows in this group
        let mut covered_cells: std::collections::HashSet<(usize, usize)> =
            std::collections::HashSet::new();
        for (group_row_idx, row) in group_items.iter().enumerate() {
            let (cond_bg, cond_fg) = evaluate_conditional_format_style(
                row,
                table.props.conditional_formatting.as_deref(),
            );
            let bg = cond_bg.or_else(|| {
                if global_row_idx % 2 == 1 {
                    alt_row_bg_col.or(row_bg_col)
                } else {
                    row_bg_col
                }
            });
            let row_text_color = cond_fg;

            if let Some(fill) = bg {
                elements.push(PositionedElement::Rect(RectElement {
                    x,
                    y: current_y,
                    width: actual_table_w,
                    height: row_h,
                    fill: Some(fill),
                    stroke: None,
                    stroke_width: 0.0,
                    border_radius: 0.0,
                }));
            }

            // Cell contents (supports static `cells` array with colSpan + rowSpan + per-cell styling, or nested dot-paths & col.format)
            if let Some(cells_arr) = row.get("cells").and_then(|v| v.as_array()) {
                let mut col_idx = 0usize;
                let mut cell_cursor = 0usize;
                while col_idx < cols.len() && cell_cursor < cells_arr.len() {
                    if covered_cells.contains(&(group_row_idx, col_idx)) {
                        col_idx += 1;
                        continue;
                    }
                    let cell_val = &cells_arr[cell_cursor];
                    cell_cursor += 1;

                    let (text, span, row_span, cell_bg, cell_fg, cell_fw, cell_align_str) =
                        match cell_val {
                            serde_json::Value::String(s) => {
                                (s.clone(), 1usize, 1usize, None, None, None, None)
                            }
                            serde_json::Value::Object(obj) => {
                                let val_str = obj
                                    .get("value")
                                    .or_else(|| obj.get("content"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_string();
                                let span = obj
                                    .get("colSpan")
                                    .or_else(|| obj.get("colspan"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(1)
                                    .max(1) as usize;
                                let r_span = obj
                                    .get("rowSpan")
                                    .or_else(|| obj.get("rowspan"))
                                    .and_then(|v| v.as_u64())
                                    .unwrap_or(1)
                                    .max(1) as usize;
                                let bg = obj
                                    .get("backgroundColor")
                                    .and_then(|v| v.as_str())
                                    .and_then(Color::from_hex);
                                let fg = obj
                                    .get("color")
                                    .and_then(|v| v.as_str())
                                    .and_then(Color::from_hex);
                                let fw = obj.get("fontWeight").and_then(|v| v.as_str());
                                let al = obj.get("alignment").and_then(|v| v.as_str());
                                (val_str, span, r_span, bg, fg, fw, al)
                            }
                            _ => (String::new(), 1usize, 1usize, None, None, None, None),
                        };

                    let end_col = (col_idx + span).min(cols.len());
                    let end_row = (group_row_idx + row_span).min(group_items.len());
                    let actual_row_span = (end_row - group_row_idx).max(1);
                    for r in (group_row_idx + 1)..end_row {
                        for c in col_idx..end_col {
                            covered_cells.insert((r, c));
                        }
                    }

                    let span_w: f32 = resolved_col_widths[col_idx..end_col].iter().sum();
                    let span_h: f32 = row_h * (actual_row_span as f32);
                    let span_x = if is_rtl {
                        col_x[end_col - 1]
                    } else {
                        col_x[col_idx]
                    };

                    if let Some(bg_fill) = cell_bg {
                        elements.push(PositionedElement::Rect(RectElement {
                            x: span_x,
                            y: current_y,
                            width: span_w,
                            height: span_h,
                            fill: Some(bg_fill),
                            stroke: None,
                            stroke_width: 0.0,
                            border_radius: 0.0,
                        }));
                    }

                    let col = cols[col_idx];
                    let align = TextAlign::from_str_opt(cell_align_str.or(col.alignment.as_deref()));
                    let weight = cell_fw
                        .map(|w| FontWeight::from_str_opt(Some(w)))
                        .unwrap_or(col_font_weights[col_idx]);
                    let color = cell_fg
                        .or(row_text_color)
                        .or(col_text_colors[col_idx])
                        .unwrap_or(table_text_color);

                    elements.push(PositionedElement::Text(TextElement {
                        x: span_x + padding,
                        y: current_y + padding,
                        width: (span_w - 2.0 * padding).max(1.0),
                        height: (span_h - 2.0 * padding).max(font_size),
                        content: text,
                        font_family: font_family.clone(),
                        font_size,
                        font_weight: weight,
                        font_style: FontStyle::Normal,
                        color,
                        text_align: align,
                        vertical_align: VerticalAlign::Middle,
                        direction: if is_rtl {
                            TextDirection::Rtl
                        } else {
                            TextDirection::Ltr
                        },
                        line_height: font_size * 1.2,
                        clip: true,
                        auto_shrink: style.is_some_and(|style| style.auto_shrink),
                        runs: Vec::new(),
                    }));

                    col_idx = end_col;
                }
            } else {
                for (i, col) in cols.iter().enumerate() {
                    let col_w = resolved_col_widths[i];
                    let cell_x = col_x[i];
                    let raw_val = resolve_path(row, &col.field);
                    let formatted = format_table_cell(raw_val.as_ref(), col);
                    let cell_color = row_text_color
                        .or(col_text_colors[i])
                        .unwrap_or(table_text_color);
                    let cell_weight = col_font_weights[i];

                    let align = if let Some(ref a) = col.alignment {
                        TextAlign::from_str_opt(Some(a.as_str()))
                    } else if raw_val.as_ref().map(|v| v.is_number()).unwrap_or(false) {
                        TextAlign::Center
                    } else {
                        TextAlign::Start
                    };

                    elements.push(PositionedElement::Text(TextElement {
                        x: cell_x + padding,
                        y: current_y + padding,
                        width: (col_w - 2.0 * padding).max(1.0),
                        height: (row_h - 2.0 * padding).max(font_size),
                        content: formatted,
                        font_family: font_family.clone(),
                        font_size,
                        font_weight: cell_weight,
                        font_style: FontStyle::Normal,
                        color: cell_color,
                        text_align: align,
                        vertical_align: VerticalAlign::Middle,
                        direction: if is_rtl {
                            TextDirection::Rtl
                        } else {
                            TextDirection::Ltr
                        },
                        line_height: font_size * 1.2,
                        clip: true,
                        auto_shrink: style.is_some_and(|style| style.auto_shrink),
                        runs: Vec::new(),
                    }));
                }
            }

            current_y += row_h;
            global_row_idx += 1;
        }

        // Render Group Subtotal Row if grouped & show_subtotals
        if group_label_opt.is_some() && table.props.show_subtotals && !group_items.is_empty() {
            elements.push(PositionedElement::Rect(RectElement {
                x,
                y: current_y,
                width: actual_table_w,
                height: row_h,
                fill: Some(Color::new(248, 250, 252)),
                stroke: None,
                stroke_width: 0.0,
                border_radius: 0.0,
            }));
            let mut sub_label_placed = false;
            for (i, col) in cols.iter().enumerate() {
                let col_w = resolved_col_widths[i];
                let cell_x = col_x[i];
                let cell_text = if let Some(ref tt) = col.total_type {
                    if tt.eq_ignore_ascii_case("label") {
                        sub_label_placed = true;
                    }
                    compute_column_aggregate(group_items, col, tt, is_rtl, true)
                } else if !sub_label_placed && i == 0 {
                    sub_label_placed = true;
                    if is_rtl {
                        "المجموع الفرعي".to_string()
                    } else {
                        "Subtotal".to_string()
                    }
                } else {
                    String::new()
                };
                if !cell_text.is_empty() {
                    let align = TextAlign::from_str_opt(col.alignment.as_deref());
                    let text_y = current_y + ((row_h - font_size) * 0.35).max(1.0);
                    elements.push(PositionedElement::Text(TextElement {
                        x: cell_x + padding,
                        y: text_y,
                        width: (col_w - 2.0 * padding).max(1.0),
                        height: row_h,
                        content: cell_text,
                        font_family: font_family.clone(),
                        font_size,
                        font_weight: FontWeight::Bold,
                        font_style: FontStyle::Normal,
                        color: Color::new(30, 41, 59),
                        text_align: align,
                        vertical_align: VerticalAlign::Middle,
                        direction: if is_rtl {
                            TextDirection::Rtl
                        } else {
                            TextDirection::Ltr
                        },
                        line_height: font_size * 1.2,
                        clip: true,
                        auto_shrink: false,
                        runs: Vec::new(),
                    }));
                }
            }
            current_y += row_h;
        }
    }

    // 7. Render Totals Row (supports sum, avg/average, count, min, max, label)
    if table.props.show_totals && !processed_rows.is_empty() {
        let totals_h = row_h;
        let totals_bg = Color::new(241, 245, 249);

        elements.push(PositionedElement::Rect(RectElement {
            x,
            y: current_y,
            width: actual_table_w,
            height: totals_h,
            fill: Some(totals_bg),
            stroke: None,
            stroke_width: 0.0,
            border_radius: 0.0,
        }));

        let mut label_placed = false;

        for (i, col) in cols.iter().enumerate() {
            let col_w = resolved_col_widths[i];
            let cell_x = col_x[i];

            let cell_text = if let Some(ref total_type) = col.total_type {
                if total_type.eq_ignore_ascii_case("label") {
                    label_placed = true;
                }
                compute_column_aggregate(&processed_rows, col, total_type, is_rtl, false)
            } else if !label_placed && i == 0 {
                label_placed = true;
                if is_rtl {
                    "المجموع العام".to_string()
                } else {
                    "Total".to_string()
                }
            } else {
                String::new()
            };

            if !cell_text.is_empty() {
                let align = TextAlign::from_str_opt(col.alignment.as_deref());
                let text_y = current_y + ((totals_h - font_size) * 0.35).max(1.0);

                elements.push(PositionedElement::Text(TextElement {
                    x: cell_x + padding,
                    y: text_y,
                    width: (col_w - 2.0 * padding).max(1.0),
                    height: totals_h,
                    content: cell_text,
                    font_family: font_family.clone(),
                    font_size,
                    font_weight: FontWeight::Bold,
                    font_style: FontStyle::Normal,
                    color: Color::new(15, 23, 42),
                    text_align: align,
                    vertical_align: VerticalAlign::Middle,
                    direction: if is_rtl {
                        TextDirection::Rtl
                    } else {
                        TextDirection::Ltr
                    },
                    line_height: font_size * 1.2,
                    clip: true,
                    auto_shrink: false,
                    runs: Vec::new(),
                }));
            }
        }

        current_y += totals_h;
    }

    let total_table_h = current_y - y;

    // 8. Grid Lines
    if show_grid {
        let mut row_cursor_y = y;
        if table.props.show_header {
            row_cursor_y += group_header_h + header_h;
            elements.push(PositionedElement::Line(LineElement {
                x1: x,
                y1: row_cursor_y,
                x2: x + actual_table_w,
                y2: row_cursor_y,
                color: border_color,
                width: border_width,
            }));
        }

        let rendered_body_rows = ((current_y
            - y
            - if table.props.show_header {
                group_header_h + header_h
            } else {
                0.0
            }
            - if table.props.show_totals && !processed_rows.is_empty() {
                row_h
            } else {
                0.0
            })
            / row_h.max(1.0))
        .round()
        .max(0.0) as usize;
        for _ in 0..rendered_body_rows {
            row_cursor_y += row_h;
            elements.push(PositionedElement::Line(LineElement {
                x1: x,
                y1: row_cursor_y,
                x2: x + actual_table_w,
                y2: row_cursor_y,
                color: border_color,
                width: border_width * 0.8,
            }));
        }

        // Vertical divider lines between columns
        for i in 1..num_cols {
            let div_x = if is_rtl { col_x[i - 1] } else { col_x[i] };
            elements.push(PositionedElement::Line(LineElement {
                x1: div_x,
                y1: y,
                x2: div_x,
                y2: current_y,
                color: border_color,
                width: border_width * 0.8,
            }));
        }
    }

    // 9. Outer Border
    if show_border {
        elements.push(PositionedElement::Rect(RectElement {
            x,
            y,
            width: actual_table_w,
            height: total_table_h,
            fill: None,
            stroke: Some(border_color),
            stroke_width: border_width,
            border_radius: 0.0,
        }));
    }

    Ok(elements)
}

// ── Taffy Tree Layout Builder ─────────────────────────────────

fn build_taffy_node(
    taffy: &mut taffy::TaffyTree<()>,
    node: &EvaluatedNode,
    text_measure_registry: &mut HashMap<taffy::prelude::NodeId, TextProps>,
) -> Result<taffy::prelude::NodeId, DocforgeError> {
    let mut style = taffy::style::Style::default();
    style.display = taffy::style::Display::Flex;

    match node {
        EvaluatedNode::Text(n) => {
            style.size.width = taffy::style::Dimension::Auto;
            style.size.height = taffy::style::Dimension::Auto;

            let taffy_node_id = taffy.new_leaf(style).map_err(|e| {
                DocforgeError::Render(format!("Failed to create taffy text node: {:?}", e))
            })?;

            text_measure_registry.insert(taffy_node_id, n.props.clone());
            Ok(taffy_node_id)
        }
        EvaluatedNode::Frame(n) => {
            if n.props.layout == "flex" {
                style.display = taffy::style::Display::Flex;
                style.flex_direction = taffy::style::FlexDirection::Column;
            } else {
                style.display = taffy::style::Display::Flex;
            }

            if let Some(gap) = n.props.gap {
                style.gap = taffy::geometry::Size {
                    width: taffy::style::LengthPercentage::Length(mm_to_pt(gap)),
                    height: taffy::style::LengthPercentage::Length(mm_to_pt(gap)),
                };
            }

            let mut children_ids = Vec::new();
            for child in &n.children {
                // If child is absolutely positioned, Taffy doesn't layout it in flow
                if get_absolute_position(child).is_none() {
                    children_ids.push(build_taffy_node(taffy, child, text_measure_registry)?);
                }
            }

            taffy.new_with_children(style, &children_ids).map_err(|e| {
                DocforgeError::Render(format!("Failed to create taffy frame node: {:?}", e))
            })
        }
        EvaluatedNode::Image(n) => {
            if let Some(iw) = n.props.width {
                style.size.width = taffy::style::Dimension::Length(mm_to_pt(iw));
            }
            if let Some(ih) = n.props.height {
                style.size.height = taffy::style::Dimension::Length(mm_to_pt(ih));
            }
            taffy.new_leaf(style).map_err(|e| {
                DocforgeError::Render(format!("Failed to create taffy image node: {:?}", e))
            })
        }
        EvaluatedNode::Spacer(n) => {
            style.size.width = n
                .props
                .width
                .map(|w| taffy::style::Dimension::Length(mm_to_pt(w)))
                .unwrap_or(taffy::style::Dimension::Auto);
            style.size.height = n
                .props
                .height
                .map(|h| taffy::style::Dimension::Length(mm_to_pt(h)))
                .unwrap_or(taffy::style::Dimension::Auto);
            taffy.new_leaf(style).map_err(|e| {
                DocforgeError::Render(format!("Failed to create taffy spacer node: {:?}", e))
            })
        }
        EvaluatedNode::Separator(n) => {
            let thickness = n.props.thickness.unwrap_or(1.0);
            if n.props.direction == "horizontal" {
                style.size.width = taffy::style::Dimension::Percent(1.0);
                style.size.height = taffy::style::Dimension::Length(thickness as f32);
            } else {
                style.size.width = taffy::style::Dimension::Length(thickness as f32);
                style.size.height = taffy::style::Dimension::Percent(1.0);
            }
            taffy.new_leaf(style).map_err(|e| {
                DocforgeError::Render(format!("Failed to create taffy separator node: {:?}", e))
            })
        }
        EvaluatedNode::Table(t) => {
            style.size.width = taffy::style::Dimension::Percent(1.0);
            let row_h = t
                .props
                .style
                .as_ref()
                .and_then(|s| s.row_height)
                .unwrap_or(20.0);
            let header_h = if t.props.show_header {
                t.props
                    .style
                    .as_ref()
                    .and_then(|s| s.row_height)
                    .unwrap_or(24.0)
            } else {
                0.0
            };
            let rows_count = t.props.rows.as_ref().map(|r| r.len()).unwrap_or(0) as f64;
            let totals_h = if t.props.show_totals { row_h } else { 0.0 };
            let total_h = header_h + (rows_count * row_h) + totals_h;
            style.size.height = taffy::style::Dimension::Length(total_h as f32);

            taffy.new_leaf(style).map_err(|e| {
                DocforgeError::Render(format!("Failed to create taffy table node: {:?}", e))
            })
        }
        _ => {
            // Fallback default leaf node
            taffy.new_leaf(style).map_err(|e| {
                DocforgeError::Render(format!("Failed to create taffy leaf node: {:?}", e))
            })
        }
    }
}

fn measure_text_size(
    content: &str,
    family: &str,
    font_size: f32,
    line_height: f32,
    max_width: f32,
    engine: &LayoutEngine<'_>,
) -> (f32, f32) {
    let mut measurement_fonts = engine.measurement_fonts.borrow_mut();
    let (font_system, shaping_family) =
        measurement_fonts
            .entry(family.to_owned())
            .or_insert_with(|| {
                if let Some(cached_font) = engine.fonts.get_font(
                    family,
                    400,
                    crate::render::font_cache::FontStyleKind::Normal,
                ) {
                    crate::render::font_cache::create_font_system_with_fallbacks(
                        engine.fonts,
                        cached_font,
                    )
                } else {
                    (cosmic_text::FontSystem::new(), family.to_string())
                }
            });

    let attrs = cosmic_text::Attrs::new().family(cosmic_text::Family::Name(shaping_family));
    let metrics = cosmic_text::Metrics::new(font_size, line_height);
    let mut buffer = cosmic_text::Buffer::new(font_system, metrics);

    buffer.set_size(font_system, Some(max_width), None);
    buffer.set_text(font_system, content, attrs, cosmic_text::Shaping::Advanced);
    buffer.shape_until_scroll(font_system, false);

    let mut max_run_width: f32 = 0.0;
    let mut height = 0.0;

    for run in buffer.layout_runs() {
        height = run.line_y + line_height;
        let mut run_w = 0.0;
        for glyph in run.glyphs {
            let right_edge = glyph.x + glyph.w;
            if right_edge > run_w {
                run_w = right_edge;
            }
        }
        if run_w > max_run_width {
            max_run_width = run_w;
        }
    }

    let final_height = if height == 0.0 { line_height } else { height };
    (max_run_width, final_height)
}

fn build_text_element(
    props: &crate::model::nodes::TextProps,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> TextElement {
    let font_size = props.font_size as f32;
    let weight = FontWeight::from_str_opt(props.font_weight.as_deref());
    let font_style = FontStyle::from_str_opt(props.font_style.as_deref());
    let align = TextAlign::from_str_opt(props.text_align.as_deref());
    let vertical_align = VerticalAlign::from_str_opt(props.vertical_align.as_deref());
    let dir = TextDirection::from_str_opt(props.direction.as_deref());
    let col = Color::from_hex(props.color.as_deref().unwrap_or("#000000")).unwrap_or(Color::BLACK);
    let runs = props
        .runs
        .as_ref()
        .map(|spans| {
            spans
                .iter()
                .map(|span| TextRun {
                    text: span.text.clone(),
                    color: span.color.as_deref().and_then(Color::from_hex),
                    font_weight: span
                        .font_weight
                        .as_deref()
                        .map(|w| FontWeight::from_str_opt(Some(w))),
                    font_style: span
                        .font_style
                        .as_deref()
                        .map(|s| FontStyle::from_str_opt(Some(s))),
                    font_size: span.font_size.map(|s| s as f32),
                    text_decoration: span.text_decoration.clone(),
                    background_color: span.background_color.as_deref().and_then(Color::from_hex),
                })
                .collect()
        })
        .unwrap_or_default();

    TextElement {
        x,
        y,
        width,
        height,
        content: props.content.clone(),
        runs,
        font_family: props.font_family.clone(),
        font_size,
        font_weight: weight,
        font_style,
        color: col,
        text_align: align,
        vertical_align,
        direction: dir,
        line_height: resolve_text_line_height(font_size, props.line_height),
        clip: false,
        auto_shrink: false,
    }
}

fn resolve_text_line_height(font_size: f32, line_height: Option<f64>) -> f32 {
    let value = line_height
        .map(|value| value as f32)
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(1.2);

    // The editor stores CSS ratios; retain support for older documents storing point values.
    if value <= 3.0 {
        font_size * value
    } else {
        value
    }
}

// ── Extract Positioned Elements ────────────────────────────────

fn extract_positioned_elements(
    taffy: &taffy::TaffyTree<()>,
    node_id: taffy::prelude::NodeId,
    evaluated_node: &EvaluatedNode,
    accum_x: f32,
    accum_y: f32,
    elements: &mut Vec<PositionedElement>,
) -> Result<(), DocforgeError> {
    let layout = taffy
        .layout(node_id)
        .map_err(|e| DocforgeError::Render(format!("Failed to get layout for node: {:?}", e)))?;

    let abs_x = accum_x + layout.location.x;
    let abs_y = accum_y + layout.location.y;
    let w = layout.size.width;
    let h = layout.size.height;

    match evaluated_node {
        EvaluatedNode::Text(n) => {
            elements.push(PositionedElement::Text(build_text_element(
                &n.props, abs_x, abs_y, w, h,
            )));
        }
        EvaluatedNode::Separator(n) => {
            let col = Color::from_hex(n.props.color.as_deref().unwrap_or("#cccccc"))
                .unwrap_or(Color::new(204, 204, 204));
            let x2 = if n.props.direction == "horizontal" {
                abs_x + w
            } else {
                abs_x
            };
            let y2 = if n.props.direction == "horizontal" {
                abs_y
            } else {
                abs_y + h
            };

            elements.push(PositionedElement::Line(LineElement {
                x1: abs_x,
                y1: abs_y,
                x2,
                y2,
                color: col,
                width: n.props.thickness.unwrap_or(1.0) as f32,
            }));
        }
        EvaluatedNode::Frame(n) => {
            // Recursively extract in-flow children
            let child_nodes = taffy.children(node_id).map_err(|e| {
                DocforgeError::Render(format!("Failed to query Taffy children: {:?}", e))
            })?;

            // Only extract in-flow children (which correspond to non-absolute child nodes)
            let in_flow_child_evals: Vec<&EvaluatedNode> = n
                .children
                .iter()
                .filter(|child| get_absolute_position(child).is_none())
                .collect();

            for (i, &child_node_id) in child_nodes.iter().enumerate() {
                if let Some(eval_child) = in_flow_child_evals.get(i) {
                    extract_positioned_elements(
                        taffy,
                        child_node_id,
                        eval_child,
                        abs_x,
                        abs_y,
                        elements,
                    )?;
                }
            }
        }
        EvaluatedNode::Image(n) => {
            elements.push(PositionedElement::Image(build_image_element(
                n, abs_x, abs_y, w, h,
            )?));
        }
        EvaluatedNode::Table(t) => {
            let table_elems = layout_table_elements(t, abs_x, abs_y, w, h)?;
            elements.extend(table_elems);
        }
        _ => {}
    }

    Ok(())
}

// ── Page Size Resolution Helpers ──────────────────────────────

fn get_page_dimensions(setup: &PageSetup) -> (f32, f32) {
    let (w_mm, h_mm) = if let PageSize::Custom = setup.size {
        let (default_width, default_height) = setup.size.dimensions();
        (
            setup.width.unwrap_or(default_width),
            setup.height.unwrap_or(default_height),
        )
    } else {
        setup.size.dimensions()
    };

    let (w_mm, h_mm) = match setup.orientation {
        Orientation::Portrait => (w_mm, h_mm),
        Orientation::Landscape => (h_mm, w_mm),
    };

    (mm_to_pt(w_mm), mm_to_pt(h_mm))
}

fn resolve_header_background_color(color: Option<&str>) -> Option<Color> {
    match color {
        Some(color) if color.eq_ignore_ascii_case("transparent") => None,
        Some(color) => Color::from_hex(color),
        None => Some(Color::new(241, 245, 249)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::document::*;
    use crate::model::nodes::*;
    use serde_json::json;

    #[test]
    fn table_header_background_can_be_explicitly_transparent() {
        assert!(resolve_header_background_color(Some("transparent")).is_none());
        let default = resolve_header_background_color(None).expect("default color");
        assert_eq!((default.r, default.g, default.b), (241, 245, 249));
        let white = resolve_header_background_color(Some("#ffffff")).expect("parsed hex color");
        assert_eq!((white.r, white.g, white.b), (255, 255, 255));
    }

    #[test]
    fn test_text_line_height_converts_editor_ratio_to_points() {
        assert!((resolve_text_line_height(14.0, Some(1.5)) - 21.0).abs() < 0.01);
        assert!((resolve_text_line_height(12.0, Some(15.0)) - 15.0).abs() < 0.01);
        assert!((resolve_text_line_height(14.0, None) - 16.8).abs() < 0.01);
        assert!((resolve_text_line_height(14.0, Some(f64::NAN)) - 16.8).abs() < 0.01);
    }

    #[test]
    fn page_dimensions_follow_orientation_for_presets_and_custom_sizes() {
        let landscape_a4 = PageSetup {
            size: PageSize::A4,
            width: None,
            height: None,
            orientation: Orientation::Landscape,
            margins: Spacing {
                top: 0.0,
                bottom: 0.0,
                left: 0.0,
                right: 0.0,
            },
            unit: "mm".to_string(),
        };
        let (width, height) = get_page_dimensions(&landscape_a4);
        assert!((width - mm_to_pt(297.0)).abs() < 0.01);
        assert!((height - mm_to_pt(210.0)).abs() < 0.01);

        let landscape_custom = PageSetup {
            size: PageSize::Custom,
            width: Some(100.0),
            height: Some(200.0),
            orientation: Orientation::Landscape,
            margins: Spacing {
                top: 0.0,
                bottom: 0.0,
                left: 0.0,
                right: 0.0,
            },
            unit: "mm".to_string(),
        };
        let (width, height) = get_page_dimensions(&landscape_custom);
        assert!((width - mm_to_pt(200.0)).abs() < 0.01);
        assert!((height - mm_to_pt(100.0)).abs() < 0.01);
    }

    #[test]
    fn test_layout_simple_flex() {
        let setup = PageSetup {
            size: PageSize::A4,
            width: None,
            height: None,
            orientation: Orientation::Portrait,
            margins: Spacing {
                top: 10.0,
                bottom: 10.0,
                left: 10.0,
                right: 10.0,
            },
            unit: "mm".to_string(),
        };

        // Create a root page node containing a Frame layout, containing text nodes
        let frame_node = TemplateNode::Frame(FrameNode {
            id: "frame-1".to_string(),
            name: None,
            position: None,
            props: FrameProps {
                position: None,
                layout: "flex".to_string(),
                alignment: Some("start".to_string()),
                gap: Some(5.0), // 5mm gap
            },
            children: vec![
                TemplateNode::Text(TextNode {
                    id: "text-1".to_string(),
                    name: None,
                    position: None,
                    props: TextProps {
                        content: "Hello {{name}}".to_string(),
                        runs: None,
                        position: None,
                        font_size: 12.0,
                        font_family: "Noto Sans Arabic".to_string(),
                        font_weight: Some("normal".to_string()),
                        font_style: None,
                        color: Some("#ff0000".to_string()),
                        text_align: Some("start".to_string()),
                        vertical_align: None,
                        direction: Some("ltr".to_string()),
                        line_height: Some(15.0),
                    },
                }),
                TemplateNode::Text(TextNode {
                    id: "text-2".to_string(),
                    name: None,
                    position: None,
                    props: TextProps {
                        content: "Orbis TMS".to_string(),
                        runs: None,
                        position: None,
                        font_size: 10.0,
                        font_family: "Noto Sans Arabic".to_string(),
                        font_weight: Some("bold".to_string()),
                        font_style: None,
                        color: Some("#00ff00".to_string()),
                        text_align: Some("center".to_string()),
                        vertical_align: None,
                        direction: Some("ltr".to_string()),
                        line_height: Some(12.0),
                    },
                }),
            ],
        });

        let doc = TemplateDocument {
            version: "1.0".to_string(),
            meta: DocumentMeta {
                id: None,
                name: "Test Doc".to_string(),
                name_ar: None,
                document_type: "CERTIFICATE".to_string(),
                entity_type: "STUDENT".to_string(),
                locale: "en".to_string(),
                page_setup: setup,
            },
            variables: HashMap::new(),
            assets: HashMap::new(),
            pages: Vec::new(),
            root: TemplateNode::Page(PageNode {
                id: "page-root".to_string(),
                name: None,
                children: vec![frame_node],
            }),
        };

        let fonts = FontCache::new("Rubik");
        let engine = LayoutEngine::new(&fonts);
        let context = json!({ "name": "Antigravity" });

        let result = engine
            .layout(&doc, &context)
            .expect("Should successfully layout document");
        assert_eq!(result.pages.len(), 1);
        let page = &result.pages[0];

        // A4 standard width is 210mm (~595pt), height is 297mm (~841pt)
        assert!(page.width_pt > 590.0 && page.width_pt < 600.0);

        // We should have 2 text elements positioned
        let text_elems: Vec<&TextElement> = page
            .elements
            .iter()
            .filter_map(|e| {
                if let PositionedElement::Text(t) = e {
                    Some(t)
                } else {
                    None
                }
            })
            .collect();

        assert_eq!(text_elems.len(), 2);
        assert_eq!(text_elems[0].content, "Hello Antigravity");
        assert_eq!(text_elems[1].content, "Orbis TMS");
    }

    #[test]
    fn test_layout_and_render_integration() {
        let setup = PageSetup {
            size: PageSize::A4,
            width: None,
            height: None,
            orientation: Orientation::Portrait,
            margins: Spacing {
                top: 15.0,
                bottom: 15.0,
                left: 15.0,
                right: 15.0,
            },
            unit: "mm".to_string(),
        };

        let font_candidates = [
            ("Tahoma", "C:\\Windows\\Fonts\\tahoma.ttf"),
            (
                "DejaVu Sans",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ),
            ("Arial", "/System/Library/Fonts/Supplemental/Arial.ttf"),
        ];
        let (font_family, font_path) = font_candidates
            .iter()
            .find(|(_, path)| std::path::Path::new(path).exists())
            .copied()
            .expect("A supported system font must be installed for PDF rendering tests");
        let mut fonts = FontCache::new(font_family);
        fonts
            .load_font_file(
                font_family,
                400,
                crate::render::font_cache::FontStyleKind::Normal,
                font_path,
            )
            .expect("Should load the system font successfully");

        // Layout containing flex container with text, shape, spacer, barcode and qr code
        let frame_node = TemplateNode::Frame(FrameNode {
            id: "flex-container".to_string(),
            name: None,
            position: None,
            props: FrameProps {
                position: None,
                layout: "flex".to_string(),
                alignment: Some("start".to_string()),
                gap: Some(8.0), // 8mm gap
            },
            children: vec![
                // 1. Text node with interpolation (Arabic)
                TemplateNode::Text(TextNode {
                    id: "txt-1".to_string(),
                    name: None,
                    position: None,
                    props: TextProps {
                        content: "مرحبا بك يا {{name}} في نظام Orbis TMS v3 الجديد".to_string(),
                        runs: None,
                        position: None,
                        font_size: 16.0,
                        font_family: font_family.to_string(),
                        font_weight: Some("bold".to_string()),
                        font_style: None,
                        color: Some("#003366".to_string()),
                        text_align: Some("center".to_string()),
                        vertical_align: None,
                        direction: Some("rtl".to_string()),
                        line_height: Some(22.0),
                    },
                }),
                // 2. Spacer
                TemplateNode::Spacer(SpacerNode {
                    id: "space-1".to_string(),
                    props: SpacerProps {
                        height: Some(5.0), // 5mm vertical space
                        width: None,
                    },
                }),
                // 3. Separator
                TemplateNode::Separator(SeparatorNode {
                    id: "sep-1".to_string(),
                    name: None,
                    position: None,
                    props: SeparatorProps {
                        direction: "horizontal".to_string(),
                        color: Some("#0066cc".to_string()),
                        thickness: Some(2.0),
                        position: None,
                    },
                }),
                // 4. Barcode
                TemplateNode::Barcode(BarcodeNode {
                    id: "barcode-1".to_string(),
                    name: None,
                    position: None,
                    props: BarcodeProps {
                        data: "ORBIS-{{std_id}}".to_string(),
                        format: "Code128".to_string(),
                        position: None,
                        height: 15.0, // 15mm high
                        show_text: Some(true),
                        color: Some("#000000".to_string()),
                    },
                }),
                // 5. QR Code
                TemplateNode::QRCode(QRCodeNode {
                    id: "qr-1".to_string(),
                    name: None,
                    position: None,
                    props: QRCodeProps {
                        data: "https://orbis.edu/student/{{std_id}}".to_string(),
                        position: None,
                        size: 30.0, // 30mm square
                        error_correction: "High".to_string(),
                        color: Some("#000000".to_string()),
                        background_color: Some("#ffffff".to_string()),
                    },
                }),
            ],
        });

        let doc = TemplateDocument {
            version: "1.0".to_string(),
            meta: DocumentMeta {
                id: None,
                name: "Integration Test Doc".to_string(),
                name_ar: None,
                document_type: "CERTIFICATE".to_string(),
                entity_type: "STUDENT".to_string(),
                locale: "ar".to_string(),
                page_setup: setup,
            },
            variables: HashMap::new(),
            assets: HashMap::new(),
            pages: Vec::new(),
            root: TemplateNode::Page(PageNode {
                id: "page-root".to_string(),
                children: vec![frame_node],
                name: None,
            }),
        };

        let context = json!({
            "name": "عبد الرحمن",
            "std_id": "99581-2026"
        });

        let engine = LayoutEngine::new(&fonts);
        let layout_result = engine
            .layout(&doc, &context)
            .expect("Should compute full layout");

        // Assert output PageLayout structure
        assert_eq!(layout_result.pages.len(), 1);
        let page = &layout_result.pages[0];

        // Ensure text elements exist and are resolved
        let has_interpolated_text = page.elements.iter().any(|el| {
            if let PositionedElement::Text(t) = el {
                t.content == "مرحبا بك يا عبد الرحمن في نظام Orbis TMS v3 الجديد"
            } else {
                false
            }
        });
        assert!(has_interpolated_text);

        // Render to PDF
        let pdf_output = crate::render::pdf_renderer::render_to_pdf(
            &layout_result,
            &fonts,
            &crate::render::pdf_renderer::PdfRenderConfig::default(),
        )
        .expect("Should render layout result to PDF");

        assert!(!pdf_output.bytes.is_empty());

        let artifact_dir =
            tempfile::tempdir().expect("Should create a temporary artifact directory");
        let pdf_path = artifact_dir.path().join("arabic_layout_poc_proof.pdf");
        std::fs::write(&pdf_path, &pdf_output.bytes)
            .expect("Should successfully write integrated layout PDF to artifact folder");

        println!(
            "PoC layout PDF successfully written to: {}",
            pdf_path.display()
        );
    }

    #[test]
    fn test_layout_table_node_and_render_pdf() {
        use crate::model::document::Spacing;
        use crate::model::nodes::{
            TableColumnDef, TableNode, TableProps, TablePropsWrapper, TableStyle,
        };

        let setup = PageSetup {
            size: PageSize::A4,
            width: None,
            height: None,
            orientation: Orientation::Portrait,
            margins: Spacing {
                top: 15.0,
                bottom: 15.0,
                left: 15.0,
                right: 15.0,
            },
            unit: "mm".to_string(),
        };

        let font_candidates = [
            ("Tahoma", "C:\\Windows\\Fonts\\tahoma.ttf"),
            (
                "DejaVu Sans",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            ),
            ("Arial", "/System/Library/Fonts/Supplemental/Arial.ttf"),
        ];
        let (font_family, font_path) = font_candidates
            .iter()
            .find(|(_, path)| std::path::Path::new(path).exists())
            .copied()
            .expect("A supported system font must be installed for PDF rendering tests");
        let mut fonts = FontCache::new(font_family);
        fonts
            .load_font_file(
                font_family,
                400,
                crate::render::font_cache::FontStyleKind::Normal,
                font_path,
            )
            .expect("Should load the system font successfully");

        let table_props = TableProps {
            columns: vec![
                TableColumnDef {
                    id: "seq".to_string(),
                    kind: None,
                    preview_count: None,
                    header: "م".to_string(),
                    header_ar: Some("م".to_string()),
                    parent_group: None,
                    parent_group_ar: None,
                    field: "seq".to_string(),
                    width: Some("10%".to_string()),
                    alignment: Some("center".to_string()),
                    header_alignment: None,
                    default_value: None,
                    format: None,
                    is_visible: true,
                    total_type: Some("label".to_string()),
                    font_weight: None,
                    text_color: None,
                },
                TableColumnDef {
                    id: "subject".to_string(),
                    kind: None,
                    preview_count: None,
                    header: "المادة".to_string(),
                    header_ar: Some("المادة".to_string()),
                    parent_group: None,
                    parent_group_ar: None,
                    field: "subject".to_string(),
                    width: Some("50%".to_string()),
                    alignment: Some("right".to_string()),
                    header_alignment: Some("center".to_string()),
                    default_value: None,
                    format: None,
                    is_visible: true,
                    total_type: None,
                    font_weight: None,
                    text_color: None,
                },
                TableColumnDef {
                    id: "score".to_string(),
                    kind: None,
                    preview_count: None,
                    header: "الدرجة".to_string(),
                    header_ar: Some("الدرجة".to_string()),
                    parent_group: None,
                    parent_group_ar: None,
                    field: "score".to_string(),
                    width: Some("40%".to_string()),
                    alignment: Some("center".to_string()),
                    header_alignment: None,
                    default_value: None,
                    format: None,
                    is_visible: true,
                    total_type: Some("sum".to_string()),
                    font_weight: None,
                    text_color: None,
                },
            ],
            columns_source: None,
            column_overrides: None,
            data_source: Some("subjects".to_string()),
            rows: None,
            show_header: true,
            show_totals: true,
            show_subtotals: false,
            group_by: None,
            sort_by: None,
            sort_direction: None,
            filter: None,
            repeating_header: false,
            position: Some(Position {
                x: 15.0,
                y: 20.0,
                width: Value::String("180mm".to_string()),
                height: None,
            }),
            show_grid: true,
            show_border: true,
            fit_to_bounds: false,
            direction: Some("rtl".to_string()),
            style: Some(TableStyle {
                auto_shrink: false,
                border_color: Some("#334155".to_string()),
                border_width: Some(1.0),
                header_bg_color: Some("#e2e8f0".to_string()),
                header_text_color: Some("#0f172a".to_string()),
                header_font_size: Some(10.0),
                header_font_weight: Some("bold".to_string()),
                row_bg_color: Some("#ffffff".to_string()),
                alt_row_bg_color: Some("#f8fafc".to_string()),
                font_size: Some(9.0),
                font_weight: None,
                text_color: None,
                font_family: Some(font_family.to_string()),
                header_height: None,
                row_height: Some(22.0),
                padding: Some(4.0),
                direction: Some("rtl".to_string()),
            }),
            conditional_formatting: None,
        };

        let doc = TemplateDocument {
            version: "1.0".to_string(),
            meta: DocumentMeta {
                id: None,
                name: "Academic Certificate Table".to_string(),
                name_ar: None,
                document_type: "CERTIFICATE".to_string(),
                entity_type: "STUDENT".to_string(),
                locale: "ar".to_string(),
                page_setup: setup,
            },
            variables: HashMap::new(),
            assets: HashMap::new(),
            pages: Vec::new(),
            root: TemplateNode::Table(TableNode {
                id: "academic-grades-table".to_string(),
                name: Some("Grades Table".to_string()),
                position: None,
                props: TablePropsWrapper::Typed(table_props),
            }),
        };

        let context = json!({
            "subjects": [
                { "seq": 1, "subject": "القرآن الكريم", "score": 98 },
                { "seq": 2, "subject": "التربية الإسلامية", "score": 94 },
                { "seq": 3, "subject": "اللغة العربية", "score": 91 },
                { "seq": 4, "subject": "الرياضيات", "score": 95 }
            ]
        });

        let engine = LayoutEngine::new(&fonts);
        let layout_result = engine
            .layout(&doc, &context)
            .expect("Should compute table layout");

        assert_eq!(layout_result.pages.len(), 1);
        let page = &layout_result.pages[0];

        // Ensure header text is present
        let has_header_subject = page.elements.iter().any(|el| {
            if let PositionedElement::Text(t) = el {
                t.content == "المادة"
            } else {
                false
            }
        });
        assert!(
            has_header_subject,
            "Table header 'المادة' should be rendered"
        );
        let subject_header = page.elements.iter().find_map(|el| match el {
            PositionedElement::Text(text) if text.content == "المادة" => Some(text),
            _ => None,
        });
        assert_eq!(
            subject_header.map(|text| text.text_align),
            Some(TextAlign::Center)
        );

        // Ensure row content is present
        let has_row_quran = page.elements.iter().any(|el| {
            if let PositionedElement::Text(t) = el {
                t.content == "القرآن الكريم"
            } else {
                false
            }
        });
        assert!(
            has_row_quran,
            "Table row 'القرآن الكريم' should be rendered"
        );
        let subject_cell = page.elements.iter().find_map(|el| match el {
            PositionedElement::Text(text) if text.content == "القرآن الكريم" => {
                Some(text)
            }
            _ => None,
        });
        assert_eq!(
            subject_cell.map(|text| text.text_align),
            Some(TextAlign::Right)
        );

        // Ensure total sum (98 + 94 + 91 + 95 = 378) is computed and present
        let has_total_sum = page.elements.iter().any(|el| {
            if let PositionedElement::Text(t) = el {
                t.content == "378"
            } else {
                false
            }
        });
        assert!(
            has_total_sum,
            "Table totals sum '378' should be computed and rendered"
        );

        // Ensure grid lines and rects are present
        let lines_count = page
            .elements
            .iter()
            .filter(|el| matches!(el, PositionedElement::Line(_)))
            .count();
        assert!(lines_count > 0, "Grid lines should be drawn");

        let rects_count = page
            .elements
            .iter()
            .filter(|el| matches!(el, PositionedElement::Rect(_)))
            .count();
        assert!(rects_count > 0, "Borders and backgrounds should be drawn");

        // Render to genuine PDF
        let pdf_output = crate::render::pdf_renderer::render_to_pdf(
            &layout_result,
            &fonts,
            &crate::render::pdf_renderer::PdfRenderConfig::default(),
        )
        .expect("Should render table to PDF");

        assert!(
            !pdf_output.bytes.is_empty(),
            "PDF bytes should not be empty"
        );
        assert!(
            pdf_output.bytes.starts_with(b"%PDF-"),
            "Output must be valid PDF"
        );
    }

    #[test]
    fn test_multipage_v2_header_footer_watermark_and_dynamic_table_features() {
        let doc_json = serde_json::json!({
            "version": "2.0",
            "meta": {
                "name": "Dynamic Grade Report",
                "documentType": "TERM_CERTIFICATE",
                "entityType": "academic.term_result",
                "locale": "ar",
                "pageSetup": {
                    "size": "A4",
                    "orientation": "portrait",
                    "margins": { "top": 15.0, "bottom": 15.0, "left": 15.0, "right": 15.0 },
                    "unit": "mm"
                }
            },
            "variables": {
                "totalScore": {
                    "source": "$computed",
                    "type": "number",
                    "expression": "sum(rows.score)"
                }
            },
            "pages": [
                {
                    "id": "p1",
                    "children": [
                        {
                            "type": "Header",
                            "id": "hdr1",
                            "props": { "height": 12.0 },
                            "children": [
                                {
                                    "type": "Text",
                                    "id": "hdr-txt",
                                    "props": {
                                        "content": "Orbis Report - Page {{page}} of {{total}}",
                                        "fontSize": 9.0,
                                        "fontFamily": "DejaVuSans"
                                    }
                                }
                            ]
                        },
                        {
                            "type": "Footer",
                            "id": "ftr1",
                            "props": {
                                "height": 12.0,
                                "showPageNumber": true,
                                "pageNumberFormat": "{{page}} / {{total}}"
                            },
                            "children": []
                        },
                        {
                            "type": "Watermark",
                            "id": "wm1",
                            "props": { "watermarkType": "text", "text": "OFFICIAL", "fontSize": 36.0 }
                        },
                        {
                            "type": "Table",
                            "id": "tbl1",
                            "props": {
                                "dataSource": "rows",
                                "showHeader": true,
                                "showTotals": true,
                                "showSubtotals": true,
                                "groupBy": "category",
                                "sortBy": "score",
                                "sortDirection": "desc",
                                "filter": "score >= 50",
                                "columns": [
                                    { "id": "c1", "header": "Subject", "field": "subject.name", "totalType": "label" },
                                    { "id": "c2", "header": "Score", "field": "score", "totalType": "sum" },
                                    { "id": "c3", "header": "Hidden", "field": "secret", "isVisible": false }
                                ]
                            }
                        }
                    ]
                },
                {
                    "id": "p2",
                    "children": [
                        {
                            "type": "Text",
                            "id": "p2-txt",
                            "props": {
                                "content": "Total computed: {{totalScore}}",
                                "fontSize": 12.0,
                                "fontFamily": "DejaVuSans"
                            }
                        }
                    ]
                }
            ]
        });

        let doc: TemplateDocument =
            serde_json::from_value(doc_json).expect("v2.0 doc should parse");
        assert_eq!(doc.pages.len(), 2);

        let ctx = serde_json::json!({
            "rows": [
                { "category": "Science", "subject": { "name": "Physics" }, "score": 90, "secret": "X" },
                { "category": "Science", "subject": { "name": "Chemistry" }, "score": 80, "secret": "Y" },
                { "category": "Arts", "subject": { "name": "History" }, "score": 40, "secret": "Z" },
                { "category": "Arts", "subject": { "name": "Arabic" }, "score": 95, "secret": "W" }
            ]
        });

        let fonts = FontCache::new("DejaVuSans");
        let engine = LayoutEngine::new(&fonts);
        let result = engine.layout(&doc, &ctx).expect("Layout should succeed");

        assert_eq!(result.pages.len(), 2, "Both v2.0 pages must be rendered");

        // Verify page 1 has header with "Page 1 of 2", watermark, grouped table, and filtered out History (40 < 50)
        let p1_texts: Vec<String> = result.pages[0]
            .elements
            .iter()
            .filter_map(|e| match e {
                PositionedElement::Text(t) => Some(t.content.clone()),
                _ => None,
            })
            .collect();
        assert!(p1_texts.iter().any(|t| t.contains("Page 1 of 2")));
        assert!(p1_texts.iter().any(|t| t == "1 / 2"));
        assert!(p1_texts.iter().any(|t| t == "OFFICIAL"));
        assert!(p1_texts.iter().any(|t| t == "Physics"));
        assert!(p1_texts.iter().any(|t| t == "Arabic"));
        assert!(
            !p1_texts.iter().any(|t| t == "History"),
            "Filtered row (score 40 < 50) must be excluded"
        );
        assert!(
            !p1_texts.iter().any(|t| t == "X"),
            "Hidden column must not render"
        );
        // Grand total of filtered rows: 90 + 80 + 95 = 265
        assert!(
            p1_texts.iter().any(|t| t == "265"),
            "Grand total should be 265, got {:?}",
            p1_texts
        );

        // Verify page 2 has computed variable totalScore = 90 + 80 + 40 + 95 = 305
        let p2_texts: Vec<String> = result.pages[1]
            .elements
            .iter()
            .filter_map(|e| match e {
                PositionedElement::Text(t) => Some(t.content.clone()),
                _ => None,
            })
            .collect();
        assert!(p2_texts.iter().any(|t| t.contains("Page 2 of 2")));
        assert!(p2_texts.iter().any(|t| t.contains("305")));
    }

    #[test]
    fn test_absolute_grouped_frame_offsets_children() {
        let doc_json = r#"{
            "version": "2.0",
            "meta": {
                "name": "Group Test",
                "documentType": "certificate",
                "entityType": "student",
                "pageSetup": {
                    "size": "A4",
                    "orientation": "portrait",
                    "margins": { "top": 10, "bottom": 10, "left": 10, "right": 10 }
                }
            },
            "root": {
                "type": "Page",
                "id": "p1",
                "children": [
                    {
                        "type": "Frame",
                        "id": "group-1",
                        "position": { "x": 20, "y": 30, "width": 100, "height": 50 },
                        "props": { "layout": "flex", "gap": 2 },
                        "children": [
                            {
                                "type": "Text",
                                "id": "child-text",
                                "position": { "x": 5, "y": 8, "width": 40, "height": 10 },
                                "props": { "content": "Grouped", "fontSize": 12, "fontFamily": "DejaVuSans" }
                            },
                            {
                                "type": "Text",
                                "id": "inflow-text",
                                "props": { "content": "InFlow", "fontSize": 12, "fontFamily": "DejaVuSans" }
                            }
                        ]
                    }
                ]
            }
        }"#;

        let doc: TemplateDocument = serde_json::from_str(doc_json).expect("valid template");
        let fonts = FontCache::new("DejaVuSans");
        let engine = LayoutEngine::new(&fonts);
        let result = engine
            .layout(&doc, &serde_json::json!({}))
            .expect("grouped Frame absolute layout should succeed");

        assert_eq!(result.pages.len(), 1);
        let texts: Vec<&TextElement> = result.pages[0]
            .elements
            .iter()
            .filter_map(|e| match e {
                PositionedElement::Text(t) => Some(t),
                _ => None,
            })
            .collect();

        assert!(texts.iter().any(|t| t.content == "Grouped"));
        assert!(texts.iter().any(|t| t.content == "InFlow"));

        let grouped = texts.iter().find(|t| t.content == "Grouped").unwrap();
        // frame(20mm) + child(5mm) = 25mm
        let expected_x = mm_to_pt(25.0);
        let expected_y = mm_to_pt(38.0); // 30 + 8
        assert!((grouped.x - expected_x).abs() < 0.1);
        assert!((grouped.y - expected_y).abs() < 0.1);
    }

    #[test]
    fn table_content_weight_and_column_style_override_and_defaults() {
        let doc_json = r##"{
            "version": "2.0",
            "meta": {
                "name": "Table Style Test",
                "documentType": "certificate",
                "entityType": "student",
                "pageSetup": {
                    "size": "A4",
                    "orientation": "portrait",
                    "margins": { "top": 10, "bottom": 10, "left": 10, "right": 10 }
                }
            },
            "root": {
                "type": "Page",
                "id": "p1",
                "children": [
                    {
                        "type": "Table",
                        "id": "tbl",
                        "position": { "x": 10, "y": 10, "width": 180, "height": 80 },
                        "props": {
                            "dataSource": "rows",
                            "showHeader": true,
                            "style": {
                                "fontSize": 10,
                                "fontWeight": "bold",
                                "textColor": "#1e293b",
                                "fontFamily": "DejaVuSans"
                            },
                            "columns": [
                                { "id": "c1", "header": "Name", "field": "name" },
                                { "id": "c2", "header": "Note", "field": "note", "fontWeight": "normal", "textColor": "#dc2626" }
                            ]
                        }
                    }
                ]
            }
        }"##;

        let doc: TemplateDocument = serde_json::from_str(doc_json).expect("valid template");
        let fonts = FontCache::new("DejaVuSans");
        let engine = LayoutEngine::new(&fonts);
        let result = engine
            .layout(
                &doc,
                &serde_json::json!({ "rows": [{ "name": "Ali", "note": "Pass" }] }),
            )
            .expect("table layout should succeed");

        let texts: Vec<&TextElement> = result.pages[0]
            .elements
            .iter()
            .filter_map(|e| match e {
                PositionedElement::Text(t) => Some(t),
                _ => None,
            })
            .collect();

        let ali = texts.iter().find(|t| t.content == "Ali").unwrap();
        assert_eq!(ali.font_weight, FontWeight::Bold);
        assert_eq!((ali.color.r, ali.color.g, ali.color.b), (0x1e, 0x29, 0x3b));

        let pass = texts.iter().find(|t| t.content == "Pass").unwrap();
        assert_eq!(pass.font_weight, FontWeight::Normal);
        assert_eq!(
            (pass.color.r, pass.color.g, pass.color.b),
            (0xdc, 0x26, 0x26)
        );
    }

    #[test]
    fn grouped_headers_and_rowspan_layout_correctly() {
        let doc_json = r##"{
            "version": "1.0",
            "meta": {
                "name": "Grouped + RowSpan",
                "documentType": "CERTIFICATE",
                "entityType": "STUDENT",
                "locale": "ar",
                "pageSetup": { "size": "A4", "orientation": "portrait", "margins": { "top": 10, "right": 10, "bottom": 10, "left": 10 } }
            },
            "variables": {},
            "assets": {},
            "root": {
                "type": "Page",
                "id": "p1",
                "children": [
                    {
                        "type": "Table",
                        "id": "t1",
                        "position": { "x": 10, "y": 20, "width": 190, "height": 90 },
                        "props": {
                            "direction": "rtl",
                            "showHeader": true,
                            "columns": [
                                { "id": "sub", "header": "Subject", "headerAr": "المادة", "field": "sub", "width": "40%" },
                                { "id": "cw", "header": "CW", "headerAr": "محصلة", "parentGroupAr": "الفصل الأول", "field": "cw", "width": "30%" },
                                { "id": "ex", "header": "Exam", "headerAr": "اختبار", "parentGroupAr": "الفصل الأول", "field": "ex", "width": "30%" }
                            ],
                            "staticRows": [
                                { "cells": [{ "value": "الرياضيات", "rowSpan": 2 }, "20", "30"] },
                                { "cells": ["18", "28"] }
                            ]
                        }
                    }
                ]
            }
        }"##;

        let doc: TemplateDocument = serde_json::from_str(doc_json).expect("valid template");
        let fonts = FontCache::new("DejaVuSans");
        let engine = LayoutEngine::new(&fonts);
        let result = engine
            .layout(&doc, &serde_json::json!({}))
            .expect("grouped table layout should succeed");

        let texts: Vec<&TextElement> = result.pages[0]
            .elements
            .iter()
            .filter_map(|e| match e {
                PositionedElement::Text(t) => Some(t),
                _ => None,
            })
            .collect();

        let grp = texts.iter().find(|t| t.content == "الفصل الأول").unwrap();
        let sub_hdr = texts.iter().find(|t| t.content == "المادة").unwrap();
        // Ungrouped leaf header spans vertically across group + leaf header height
        assert!(sub_hdr.height > grp.height);

        let math = texts.iter().find(|t| t.content == "الرياضيات").unwrap();
        let cell_20 = texts.iter().find(|t| t.content == "20").unwrap();
        let cell_18 = texts.iter().find(|t| t.content == "18").unwrap();
        assert!(math.height > cell_20.height * 1.5);
        assert!(cell_18.y > cell_20.y);
    }
}
