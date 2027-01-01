// ═══════════════════════════════════════════════════════════════
// docforge-engine — Expression Evaluator for Node Tree
// Pre-evaluates template node tree to generate absolute layout nodes.
// Resolves repeaters, conditionals and template string variables.
// ═══════════════════════════════════════════════════════════════

use crate::expr::evaluator::{evaluate_condition, evaluate_expression, resolve_path};
use crate::model::nodes::*;
use serde_json::Value;
use std::collections::HashMap;

fn with_deferred_page_vars(context: &Value) -> Value {
    let mut cloned = context.clone();
    if let Value::Object(ref mut map) = cloned {
        map.insert("page".into(), Value::String("{{page}}".into()));
        map.insert("total".into(), Value::String("{{total}}".into()));
        map.insert("pageNumber".into(), Value::String("{{pageNumber}}".into()));
        map.insert("totalPages".into(), Value::String("{{totalPages}}".into()));
    }
    cloned
}

fn resolve_brand_color(color: &mut Option<String>, context: &Value) {
    let Some(raw) = color.as_deref().map(str::trim) else {
        return;
    };
    let is_org_primary =
        raw == "org-primary" || raw == "{{$org.primary_color}}" || raw == "{{org.primary_color}}";
    if is_org_primary {
        let brand = ["$org", "org"]
            .iter()
            .filter_map(|key| context.get(key).and_then(|org| org.get("primary_color")))
            .filter_map(Value::as_str)
            .find(|value| {
                value.len() == 7
                    && value.starts_with('#')
                    && value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            });
        *color = Some(brand.unwrap_or("#1e3a8a").to_owned());
    } else if raw.contains("{{") {
        let evaluated = evaluate_expression(raw, context);
        if !evaluated.trim().is_empty() {
            *color = Some(evaluated);
        }
    }
}

#[derive(Debug, Clone)]
pub enum EvaluatedNode {
    Page(EvaluatedPage),
    Frame(EvaluatedFrame),
    Grid(EvaluatedGrid),
    Text(EvaluatedText),
    Image(EvaluatedImage),
    Shape(EvaluatedShape),
    Table(EvaluatedTable),
    Barcode(EvaluatedBarcode),
    QRCode(EvaluatedQRCode),
    Separator(EvaluatedSeparator),
    Spacer(EvaluatedSpacer),
    PageBreak,
    Header(EvaluatedHeader),
    Footer(EvaluatedFooter),
    Watermark(EvaluatedWatermark),
}

#[derive(Debug, Clone)]
pub struct EvaluatedPage {
    pub id: String,
    pub name: Option<String>,
    pub children: Vec<EvaluatedNode>,
}

#[derive(Debug, Clone)]
pub struct EvaluatedFrame {
    pub id: String,
    pub name: Option<String>,
    pub props: FrameProps,
    pub children: Vec<EvaluatedNode>,
}

#[derive(Debug, Clone)]
pub struct EvaluatedGrid {
    pub id: String,
    pub name: Option<String>,
    pub props: GridProps,
    pub children: Vec<EvaluatedNode>,
}

#[derive(Debug, Clone)]
pub struct EvaluatedText {
    pub id: String,
    pub name: Option<String>,
    pub props: TextProps,
}

#[derive(Debug, Clone)]
pub struct EvaluatedImage {
    pub id: String,
    pub name: Option<String>,
    pub props: ImageProps,
}

#[derive(Debug, Clone)]
pub struct EvaluatedShape {
    pub id: String,
    pub name: Option<String>,
    pub props: ShapeProps,
}

#[derive(Debug, Clone)]
pub struct EvaluatedTable {
    pub id: String,
    pub name: Option<String>,
    pub position: Option<crate::model::document::Position>,
    pub props: TableProps,
}

#[derive(Debug, Clone)]
pub struct EvaluatedBarcode {
    pub id: String,
    pub name: Option<String>,
    pub props: BarcodeProps,
}

#[derive(Debug, Clone)]
pub struct EvaluatedQRCode {
    pub id: String,
    pub name: Option<String>,
    pub props: QRCodeProps,
}

#[derive(Debug, Clone)]
pub struct EvaluatedSeparator {
    pub id: String,
    pub name: Option<String>,
    pub props: SeparatorProps,
}

#[derive(Debug, Clone)]
pub struct EvaluatedSpacer {
    pub id: String,
    pub props: SpacerProps,
}

#[derive(Debug, Clone)]
pub struct EvaluatedHeader {
    pub id: String,
    pub name: Option<String>,
    pub props: HeaderProps,
    pub children: Vec<EvaluatedNode>,
}

#[derive(Debug, Clone)]
pub struct EvaluatedFooter {
    pub id: String,
    pub name: Option<String>,
    pub props: FooterProps,
    pub children: Vec<EvaluatedNode>,
}

#[derive(Debug, Clone)]
pub struct EvaluatedWatermark {
    pub id: String,
    pub props: WatermarkProps,
}

/// Evaluates a template node tree against a JSON data context to produce a resolved layout node tree.
pub fn evaluate_node_tree(node: &TemplateNode, context: &Value) -> Vec<EvaluatedNode> {
    match node {
        TemplateNode::Page(n) => {
            let mut children = Vec::new();
            for child in &n.children {
                children.extend(evaluate_node_tree(child, context));
            }
            vec![EvaluatedNode::Page(EvaluatedPage {
                id: n.id.clone(),
                name: n.name.clone(),
                children,
            })]
        }
        TemplateNode::Frame(n) => {
            let mut props = n.props.clone();
            props.position = props.position.or_else(|| n.position.clone());
            let mut children = Vec::new();
            for child in &n.children {
                children.extend(evaluate_node_tree(child, context));
            }
            vec![EvaluatedNode::Frame(EvaluatedFrame {
                id: n.id.clone(),
                name: n.name.clone(),
                props,
                children,
            })]
        }
        TemplateNode::Grid(n) => {
            let mut children = Vec::new();
            for child in &n.children {
                children.extend(evaluate_node_tree(child, context));
            }
            vec![EvaluatedNode::Grid(EvaluatedGrid {
                id: n.id.clone(),
                name: n.name.clone(),
                props: n.props.clone(),
                children,
            })]
        }
        TemplateNode::Text(n) => {
            let mut props = n.props.clone();
            props.position = props.position.or_else(|| n.position.clone());
            resolve_brand_color(&mut props.color, context);
            if let Some(ref mut runs) = props.runs {
                let mut combined = String::new();
                for span in runs.iter_mut() {
                    span.text = evaluate_expression(&span.text, context);
                    resolve_brand_color(&mut span.color, context);
                    resolve_brand_color(&mut span.background_color, context);
                    combined.push_str(&span.text);
                }
                props.content = combined;
            } else {
                props.content = evaluate_expression(&props.content, context);
            }
            vec![EvaluatedNode::Text(EvaluatedText {
                id: n.id.clone(),
                name: n.name.clone(),
                props,
            })]
        }
        TemplateNode::Image(n) => {
            let mut props = n.props.clone();
            props.position = props.position.or_else(|| n.position.clone());
            if let Some(expression) = props
                .expression
                .as_deref()
                .filter(|expression| !expression.trim().is_empty())
            {
                props.src = Some(evaluate_expression(expression, context));
            } else if let Some(ref src) = props.src {
                props.src = Some(evaluate_expression(src, context));
            }
            vec![EvaluatedNode::Image(EvaluatedImage {
                id: n.id.clone(),
                name: n.name.clone(),
                props,
            })]
        }
        TemplateNode::Shape(n) => {
            let mut props = n.props.clone();
            props.position = props.position.or_else(|| n.position.clone());
            resolve_brand_color(&mut props.fill, context);
            resolve_brand_color(&mut props.stroke, context);
            vec![EvaluatedNode::Shape(EvaluatedShape {
                id: n.id.clone(),
                name: n.name.clone(),
                props,
            })]
        }
        TemplateNode::Table(n) => {
            let mut props = n.props.clone().into_typed();
            let position = props.position.clone().or_else(|| n.position.clone());
            if let Some(ref mut style) = props.style {
                resolve_brand_color(&mut style.header_bg_color, context);
                resolve_brand_color(&mut style.header_text_color, context);
                resolve_brand_color(&mut style.border_color, context);
                resolve_brand_color(&mut style.text_color, context);
            }

            // If props.columns_source is provided, resolve dynamic columns from context
            if let Some(ref cols_source) = props.columns_source {
                if let Some(val) = resolve_path(context, cols_source) {
                    if let Ok(dynamic_cols) = serde_json::from_value::<
                        Vec<crate::model::nodes::TableColumnDef>,
                    >(val.clone())
                    {
                        props.columns = resolve_dynamic_table_columns(&props.columns, dynamic_cols);
                    }
                }
            }

            if let Some(ref overrides) = props.column_overrides {
                apply_column_overrides(&mut props.columns, overrides);
            }

            // If props.data_source is provided, resolve rows from data_source in context
            if let Some(ref data_source) = props.data_source {
                if let Some(val) = resolve_path(context, data_source) {
                    if let Value::Array(arr) = val {
                        props.rows = Some(arr);
                    }
                }
            } else if let Some(ref mut static_rows) = props.rows {
                evaluate_static_table_rows(static_rows, context);
            }

            vec![EvaluatedNode::Table(EvaluatedTable {
                id: n.id.clone(),
                name: n.name.clone(),
                position,
                props,
            })]
        }
        TemplateNode::Barcode(n) => {
            let mut props = n.props.clone();
            props.position = props.position.or_else(|| n.position.clone());
            props.data = evaluate_expression(&props.data, context);
            vec![EvaluatedNode::Barcode(EvaluatedBarcode {
                id: n.id.clone(),
                name: n.name.clone(),
                props,
            })]
        }
        TemplateNode::QRCode(n) => {
            let mut props = n.props.clone();
            props.position = props.position.or_else(|| n.position.clone());
            props.data = evaluate_expression(&props.data, context);
            vec![EvaluatedNode::QRCode(EvaluatedQRCode {
                id: n.id.clone(),
                name: n.name.clone(),
                props,
            })]
        }
        TemplateNode::Separator(n) => {
            let mut props = n.props.clone();
            props.position = props.position.or_else(|| n.position.clone());
            resolve_brand_color(&mut props.color, context);
            vec![EvaluatedNode::Separator(EvaluatedSeparator {
                id: n.id.clone(),
                name: n.name.clone(),
                props,
            })]
        }
        TemplateNode::Spacer(n) => {
            vec![EvaluatedNode::Spacer(EvaluatedSpacer {
                id: n.id.clone(),
                props: n.props.clone(),
            })]
        }
        TemplateNode::PageBreak(_) => {
            vec![EvaluatedNode::PageBreak]
        }
        TemplateNode::Header(n) => {
            let hf_ctx = with_deferred_page_vars(context);
            let mut children = Vec::new();
            for child in &n.children {
                children.extend(evaluate_node_tree(child, &hf_ctx));
            }
            vec![EvaluatedNode::Header(EvaluatedHeader {
                id: n.id.clone(),
                name: n.name.clone(),
                props: n.props.clone(),
                children,
            })]
        }
        TemplateNode::Footer(n) => {
            let hf_ctx = with_deferred_page_vars(context);
            let mut children = Vec::new();
            for child in &n.children {
                children.extend(evaluate_node_tree(child, &hf_ctx));
            }
            vec![EvaluatedNode::Footer(EvaluatedFooter {
                id: n.id.clone(),
                name: n.name.clone(),
                props: n.props.clone(),
                children,
            })]
        }
        TemplateNode::Watermark(n) => {
            let mut props = n.props.clone();
            if let Some(ref text) = props.text {
                props.text = Some(evaluate_expression(text, context));
            }
            vec![EvaluatedNode::Watermark(EvaluatedWatermark {
                id: n.id.clone(),
                props,
            })]
        }
        TemplateNode::Conditional(n) => {
            let cond_true = evaluate_condition(&n.props.condition, context);
            if cond_true {
                let mut results = Vec::new();
                for child in &n.children {
                    results.extend(evaluate_node_tree(child, context));
                }
                results
            } else if let Some(ref else_children) = n.else_children {
                let mut results = Vec::new();
                for child in else_children {
                    results.extend(evaluate_node_tree(child, context));
                }
                results
            } else {
                Vec::new()
            }
        }

        TemplateNode::Repeater(n) => {
            let mut results = Vec::new();
            let data_val = resolve_path(context, &n.props.data_source).unwrap_or(Value::Null);

            if let Value::Array(arr) = data_val {
                for (idx, item) in arr.iter().enumerate() {
                    // Create scoped context
                    let mut scoped_ctx = context.clone();
                    if let Value::Object(ref mut map) = scoped_ctx {
                        map.insert(n.props.item_variable.clone(), item.clone());
                        if let Some(ref idx_var) = n.props.index_variable {
                            map.insert(idx_var.clone(), Value::Number(idx.into()));
                        }
                    }

                    // Evaluate children in this scoped context
                    for child in &n.children {
                        results.extend(evaluate_node_tree(child, &scoped_ctx));
                    }
                }
            }

            results
        }
        TemplateNode::ComponentRef(n) => {
            // Components resolution would ideally search template registry.
            // For PoC / basic engine we log a warning or pass through empty
            tracing::warn!(
                "Component references not fully supported in standalone PoC layout engine (id: {})",
                n.props.component_id
            );
            Vec::new()
        }
    }
}

fn merge_static_override(
    mut dynamic_col: crate::model::nodes::TableColumnDef,
    static_col: &crate::model::nodes::TableColumnDef,
) -> crate::model::nodes::TableColumnDef {
    if !static_col.header.trim().is_empty() {
        dynamic_col.header = static_col.header.clone();
    }
    if !static_col
        .header_ar
        .as_deref()
        .unwrap_or("")
        .trim()
        .is_empty()
    {
        dynamic_col.header_ar = static_col.header_ar.clone();
    }
    dynamic_col.width = static_col.width.clone().or(dynamic_col.width);
    dynamic_col.alignment = static_col.alignment.clone().or(dynamic_col.alignment);
    dynamic_col.header_alignment = static_col
        .header_alignment
        .clone()
        .or(dynamic_col.header_alignment);
    dynamic_col.is_visible = static_col.is_visible;
    dynamic_col
}

fn divide_slot_width(slot_width: Option<&str>, count: usize) -> Option<String> {
    let count = count.max(1) as f64;
    let raw = slot_width?.trim();
    if let Some(pct_str) = raw.strip_suffix('%') {
        if let Ok(pct) = pct_str.trim().parse::<f64>() {
            if pct > 0.0 {
                return Some(format!("{:.3}%", pct / count));
            }
        }
    } else if let Some(mm_str) = raw.strip_suffix("mm") {
        if let Ok(mm) = mm_str.trim().parse::<f64>() {
            if mm > 0.0 {
                return Some(format!("{:.3}mm", mm / count));
            }
        }
    }
    None
}

fn resolve_dynamic_table_columns(
    template_cols: &[crate::model::nodes::TableColumnDef],
    dynamic_cols: Vec<crate::model::nodes::TableColumnDef>,
) -> Vec<crate::model::nodes::TableColumnDef> {
    let has_slot = template_cols
        .iter()
        .any(|c| c.kind.as_deref() == Some("dynamic-slot"));

    if dynamic_cols.is_empty() {
        return template_cols
            .iter()
            .filter(|c| c.kind.as_deref() != Some("dynamic-slot"))
            .cloned()
            .collect();
    }

    if !has_slot {
        let static_by_field: HashMap<String, crate::model::nodes::TableColumnDef> = template_cols
            .iter()
            .filter(|col| !col.field.trim().is_empty())
            .map(|col| (col.field.clone(), col.clone()))
            .collect();

        let mut merged = Vec::with_capacity(dynamic_cols.len() + template_cols.len());
        let mut seen_dynamic_fields = std::collections::HashSet::new();
        for dynamic_col in dynamic_cols {
            seen_dynamic_fields.insert(dynamic_col.field.clone());
            if let Some(static_col) = static_by_field.get(&dynamic_col.field) {
                merged.push(merge_static_override(dynamic_col, static_col));
            } else {
                merged.push(dynamic_col);
            }
        }
        for static_col in template_cols {
            if !seen_dynamic_fields.contains(&static_col.field) {
                merged.push(static_col.clone());
            }
        }
        return merged;
    }

    let static_fields: std::collections::HashSet<String> = template_cols
        .iter()
        .filter(|c| c.kind.as_deref() != Some("dynamic-slot") && !c.field.trim().is_empty())
        .map(|c| c.field.clone())
        .collect();

    let mut dynamic_by_field: HashMap<String, crate::model::nodes::TableColumnDef> = HashMap::new();
    let mut unanchored_dynamic = Vec::new();
    for dyn_col in dynamic_cols {
        if static_fields.contains(&dyn_col.field) {
            dynamic_by_field.insert(dyn_col.field.clone(), dyn_col);
        } else {
            unanchored_dynamic.push(dyn_col);
        }
    }

    let mut resolved = Vec::with_capacity(template_cols.len() + unanchored_dynamic.len());
    let mut slot_expanded = false;

    for col in template_cols {
        if col.kind.as_deref() == Some("dynamic-slot") {
            if !col.is_visible || slot_expanded {
                continue;
            }
            slot_expanded = true;
            let slice_width = divide_slot_width(col.width.as_deref(), unanchored_dynamic.len());
            for mut dyn_col in unanchored_dynamic.iter().cloned() {
                if let Some(ref w) = slice_width {
                    dyn_col.width = Some(w.clone());
                }
                if col.alignment.is_some() {
                    dyn_col.alignment = col.alignment.clone();
                }
                if col.header_alignment.is_some() {
                    dyn_col.header_alignment = col.header_alignment.clone();
                }
                if col.font_weight.is_some() {
                    dyn_col.font_weight = col.font_weight.clone();
                }
                if col.text_color.is_some() {
                    dyn_col.text_color = col.text_color.clone();
                }
                resolved.push(dyn_col);
            }
        } else if let Some(dyn_match) = dynamic_by_field.remove(&col.field) {
            resolved.push(merge_static_override(dyn_match, col));
        } else {
            resolved.push(col.clone());
        }
    }

    resolved
}

fn apply_column_overrides(
    columns: &mut [crate::model::nodes::TableColumnDef],
    overrides: &HashMap<String, crate::model::nodes::TableColumnOverride>,
) {
    for col in columns.iter_mut() {
        let ov = overrides.get(&col.field).or_else(|| {
            (!col.id.is_empty())
                .then(|| overrides.get(&col.id))
                .flatten()
        });
        let Some(ov) = ov else {
            continue;
        };
        if let Some(ref header) = ov.header {
            col.header = header.clone();
        }
        if let Some(ref header_ar) = ov.header_ar {
            col.header_ar = Some(header_ar.clone());
        }
        if let Some(ref pg) = ov.parent_group {
            col.parent_group = Some(pg.clone());
        }
        if let Some(ref pg_ar) = ov.parent_group_ar {
            col.parent_group_ar = Some(pg_ar.clone());
        }
        if let Some(visible) = ov.is_visible {
            col.is_visible = visible;
        }
        if let Some(ref width) = ov.width {
            col.width = Some(width.clone());
        }
        if let Some(ref align) = ov.alignment {
            col.alignment = Some(align.clone());
        }
        if let Some(ref h_align) = ov.header_alignment {
            col.header_alignment = Some(h_align.clone());
        }
        if let Some(ref fw) = ov.font_weight {
            col.font_weight = Some(fw.clone());
        }
        if let Some(ref tc) = ov.text_color {
            col.text_color = Some(tc.clone());
        }
        if let Some(ref tt) = ov.total_type {
            col.total_type = Some(tt.clone());
        }
        if let Some(ref fmt) = ov.format {
            col.format = Some(fmt.clone());
        }
    }
}

fn evaluate_static_table_rows(rows: &mut [Value], context: &Value) {
    for row in rows.iter_mut() {
        match row {
            Value::Object(map) => {
                if let Some(Value::Array(cells)) = map.get_mut("cells") {
                    for cell in cells.iter_mut() {
                        match cell {
                            Value::String(s) => {
                                *s = evaluate_expression(s, context);
                            }
                            Value::Object(cell_obj) => {
                                if let Some(Value::String(v)) = cell_obj.get_mut("value") {
                                    *v = evaluate_expression(v, context);
                                }
                            }
                            _ => {}
                        }
                    }
                } else {
                    for val in map.values_mut() {
                        if let Value::String(s) = val {
                            *s = evaluate_expression(s, context);
                        }
                    }
                }
            }
            Value::Array(cells) => {
                for cell in cells.iter_mut() {
                    if let Value::String(s) = cell {
                        *s = evaluate_expression(s, context);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn image_source_expression_resolves_from_context() {
        let image: TemplateNode = serde_json::from_value(json!({
            "type": "Image",
            "id": "student-photo",
            "props": {
                "expression": "{{student.avatar_url}}",
                "src": "data:image/png;base64,ZmFsbGJhY2s="
            }
        }))
        .unwrap();
        let context = json!({
            "student": {
                "avatar_url": "data:image/png;base64,cGhvdG8="
            }
        });

        let evaluated = evaluate_node_tree(&image, &context);
        let EvaluatedNode::Image(image) = &evaluated[0] else {
            panic!("expected evaluated image node");
        };
        assert_eq!(
            image.props.src.as_deref(),
            Some("data:image/png;base64,cGhvdG8=")
        );
    }

    #[test]
    fn dynamic_table_columns_preserve_custom_static_columns() {
        let table: TemplateNode = serde_json::from_value(json!({
            "type": "Table",
            "id": "grades",
            "props": {
                "columnsSource": "tableColumns",
                "columns": [
                    { "header": "Student Name", "headerAr": "اسم الطالب", "field": "studentName", "width": "22%", "alignment": "start" },
                    { "header": "GPA", "headerAr": "المعدل", "field": "gpa", "width": "8%", "alignment": "center" }
                ],
                "dataSource": "rows"
            }
        }))
        .unwrap();
        let context = json!({
            "tableColumns": [
                { "header": "Student Name", "headerAr": "اسم الطالب", "field": "studentName", "width": "31%", "alignment": "start" },
                { "header": "Written", "headerAr": "التحريري", "field": "comp_written", "width": "10%", "alignment": "center" },
                { "header": "Notes", "headerAr": "الملاحظات", "field": "notes", "width": "8%", "alignment": "start" }
            ],
            "rows": []
        });

        let evaluated = evaluate_node_tree(&table, &context);
        let EvaluatedNode::Table(table) = &evaluated[0] else {
            panic!("expected evaluated table node");
        };
        assert_eq!(table.props.columns.len(), 4);
        assert_eq!(table.props.columns[0].field, "studentName");
        assert_eq!(table.props.columns[0].width.as_deref(), Some("22%"));
        assert_eq!(table.props.columns[1].field, "comp_written");
        assert_eq!(table.props.columns[2].field, "notes");
        assert_eq!(table.props.columns[3].field, "gpa");
    }

    #[test]
    fn dynamic_slot_expands_in_place_and_divides_width_budget() {
        let table: TemplateNode = serde_json::from_value(json!({
            "type": "Table",
            "id": "custom-register",
            "props": {
                "columnsSource": "tableColumns",
                "columns": [
                    { "header": "#", "field": "index", "width": "5%" },
                    { "header": "Name", "field": "studentName", "width": "25%", "alignment": "start" },
                    { "kind": "dynamic-slot", "header": "Dynamic", "field": "$dynamic", "width": "40%", "alignment": "center", "headerAlignment": "center" },
                    { "header": "Notes", "field": "notes", "width": "30%" }
                ],
                "dataSource": "rows"
            }
        }))
        .unwrap();
        let context = json!({
            "tableColumns": [
                { "header": "Name", "field": "studentName", "width": "50%" },
                { "header": "Midterm", "field": "midterm" },
                { "header": "Lab", "field": "lab" },
                { "header": "Notes", "field": "notes", "width": "10%" }
            ],
            "rows": []
        });

        let evaluated = evaluate_node_tree(&table, &context);
        let EvaluatedNode::Table(table) = &evaluated[0] else {
            panic!("expected evaluated table node");
        };
        assert_eq!(table.props.columns.len(), 5);
        assert_eq!(table.props.columns[0].field, "index");
        assert_eq!(table.props.columns[1].field, "studentName");
        assert_eq!(table.props.columns[1].width.as_deref(), Some("25%"));
        assert_eq!(table.props.columns[2].field, "midterm");
        assert_eq!(table.props.columns[2].width.as_deref(), Some("20.000%"));
        assert_eq!(table.props.columns[3].field, "lab");
        assert_eq!(table.props.columns[3].width.as_deref(), Some("20.000%"));
        assert_eq!(table.props.columns[4].field, "notes");
        assert_eq!(table.props.columns[4].width.as_deref(), Some("30%"));
    }

    #[test]
    fn text_runs_evaluate_expressions_and_sync_content() {
        let text: TemplateNode = serde_json::from_value(json!({
            "type": "Text",
            "id": "rich-1",
            "props": {
                "content": "",
                "fontSize": 12,
                "fontFamily": "Noto Sans Arabic",
                "direction": "rtl",
                "verticalAlign": "center",
                "fontStyle": "italic",
                "runs": [
                    { "text": "الترتيب: ", "color": "#000000", "fontWeight": "bold" },
                    { "text": "{{summary.rankText}}", "color": "#b91c1c", "fontWeight": "bold" }
                ]
            }
        }))
        .unwrap();
        let context = json!({
            "summary": { "rankText": "الثاني مكرر" }
        });

        let evaluated = evaluate_node_tree(&text, &context);
        let EvaluatedNode::Text(node) = &evaluated[0] else {
            panic!("expected evaluated text node");
        };
        assert_eq!(node.props.content, "الترتيب: الثاني مكرر");
        let runs = node.props.runs.as_ref().expect("runs preserved");
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].text, "الترتيب: ");
        assert_eq!(runs[1].text, "الثاني مكرر");
        assert_eq!(runs[1].color.as_deref(), Some("#b91c1c"));
        assert_eq!(node.props.vertical_align.as_deref(), Some("center"));
        assert_eq!(node.props.font_style.as_deref(), Some("italic"));
    }

    #[test]
    fn column_overrides_rename_and_hide_dynamic_table_columns() {
        let table: TemplateNode = serde_json::from_value(json!({
            "type": "Table",
            "id": "grades-table",
            "props": {
                "columnsSource": "tableColumns",
                "columns": [
                    { "header": "Subject", "headerAr": "المادة", "field": "subjectName", "width": "40%" },
                    { "kind": "dynamic-slot", "header": "Dynamic", "field": "$dynamic", "width": "60%" }
                ],
                "columnOverrides": {
                    "t1_total": { "headerAr": "المجموع", "header": "Total" },
                    "t1_exam": { "isVisible": false }
                },
                "dataSource": "subjects"
            }
        }))
        .unwrap();
        let context = json!({
            "tableColumns": [
                { "header": "S1 Exam", "headerAr": "اختبار ف1", "field": "t1_exam" },
                { "header": "S1 Total", "headerAr": "مجموع ف1", "field": "t1_total" }
            ],
            "subjects": []
        });

        let evaluated = evaluate_node_tree(&table, &context);
        let EvaluatedNode::Table(t) = &evaluated[0] else {
            panic!("expected evaluated table");
        };
        let exam = t
            .props
            .columns
            .iter()
            .find(|c| c.field == "t1_exam")
            .unwrap();
        assert!(!exam.is_visible);
        let total = t
            .props
            .columns
            .iter()
            .find(|c| c.field == "t1_total")
            .unwrap();
        assert_eq!(total.header_ar.as_deref(), Some("المجموع"));
        assert_eq!(total.header, "Total");
    }

    #[test]
    fn static_freeform_table_evaluates_cell_expressions() {
        let table: TemplateNode = serde_json::from_value(json!({
            "type": "Table",
            "id": "freeform-1",
            "props": {
                "columns": [
                    { "header": "A", "field": "c1", "width": "50%" },
                    { "header": "B", "field": "c2", "width": "50%" }
                ],
                "staticRows": [
                    {
                        "cells": [
                            { "value": "المجموع: {{summary.totalScore}}", "colSpan": 2, "backgroundColor": "#f1f5f9", "color": "#1e293b" }
                        ]
                    }
                ]
            }
        }))
        .unwrap();
        let context = json!({ "summary": { "totalScore": 343 } });

        let evaluated = evaluate_node_tree(&table, &context);
        let EvaluatedNode::Table(t) = &evaluated[0] else {
            panic!("expected evaluated table");
        };
        let rows = t.props.rows.as_ref().unwrap();
        let cell = &rows[0]["cells"][0];
        assert_eq!(cell["value"].as_str(), Some("المجموع: 343"));
        assert_eq!(cell["colSpan"].as_u64(), Some(2));
    }
}
