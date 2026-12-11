// ═══════════════════════════════════════════════════════════════
// docforge-engine — Expression Evaluator for Node Tree
// Pre-evaluates template node tree to generate absolute layout nodes.
// Resolves repeaters, conditionals and template string variables.
// ═══════════════════════════════════════════════════════════════

use crate::expr::evaluator::{evaluate_condition, evaluate_expression, resolve_path};
use crate::model::nodes::*;
use serde_json::Value;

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
    if color.as_deref() != Some("org-primary") {
        return;
    }
    let brand = ["$org", "org"]
        .iter()
        .filter_map(|key| context.get(key).and_then(|org| org.get("primary_color")))
        .filter_map(Value::as_str)
        .find(|value| {
            value.len() == 7
                && value.starts_with('#')
                && value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        });
    *color = Some(brand.unwrap_or("#475569").to_owned());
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
            props.content = evaluate_expression(&props.content, context);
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

            // If props.columns_source is provided, resolve dynamic columns from context
            if let Some(ref cols_source) = props.columns_source {
                if let Some(val) = resolve_path(context, cols_source) {
                    if let Ok(dynamic_cols) = serde_json::from_value::<
                        Vec<crate::model::nodes::TableColumnDef>,
                    >(val.clone())
                    {
                        if !dynamic_cols.is_empty() {
                            let static_cols = props.columns.clone();
                            let static_by_field: std::collections::HashMap<
                                String,
                                crate::model::nodes::TableColumnDef,
                            > = static_cols
                                .iter()
                                .filter(|col| !col.field.trim().is_empty())
                                .map(|col| (col.field.clone(), col.clone()))
                                .collect();

                            let mut merged =
                                Vec::with_capacity(dynamic_cols.len() + static_cols.len());
                            let mut seen_dynamic_fields = std::collections::HashSet::new();
                            for mut dynamic_col in dynamic_cols {
                                seen_dynamic_fields.insert(dynamic_col.field.clone());
                                if let Some(static_col) = static_by_field.get(&dynamic_col.field) {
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
                                    dynamic_col.width =
                                        static_col.width.clone().or(dynamic_col.width);
                                    dynamic_col.alignment =
                                        static_col.alignment.clone().or(dynamic_col.alignment);
                                    dynamic_col.header_alignment = static_col
                                        .header_alignment
                                        .clone()
                                        .or(dynamic_col.header_alignment);
                                    dynamic_col.is_visible = static_col.is_visible;
                                }
                                merged.push(dynamic_col);
                            }
                            for static_col in static_cols {
                                if !seen_dynamic_fields.contains(&static_col.field) {
                                    merged.push(static_col);
                                }
                            }
                            props.columns = merged;
                        }
                    }
                }
            }

            // If props.data_source is provided, resolve rows from data_source in context
            if let Some(ref data_source) = props.data_source {
                if let Some(val) = resolve_path(context, data_source) {
                    if let Value::Array(arr) = val {
                        props.rows = Some(arr);
                    }
                }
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
}
