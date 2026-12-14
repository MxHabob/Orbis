//! Lightweight QTI 2.1/3.0 XML parser for question bank interoperability.

use crate::models::QuestionType;
use roxmltree::Document;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedQtiQuestion {
    pub identifier: String,
    pub title: String,
    pub question_type: QuestionType,
    pub prompt_text: String,
}

/// Parse a QTI `assessmentItem` XML document into an Orbis question descriptor.
pub fn parse_qti_assessment_item(xml: &str) -> Result<ImportedQtiQuestion, String> {
    let doc = Document::parse(xml).map_err(|err| format!("Invalid QTI XML: {err}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "assessmentItem" {
        return Err("Expected <assessmentItem> root element".to_string());
    }

    let identifier = root
        .attribute("identifier")
        .unwrap_or("qti-item")
        .to_string();
    let title = root.attribute("title").unwrap_or(&identifier).to_string();

    let has_choice = doc
        .descendants()
        .any(|n| n.tag_name().name() == "choiceInteraction");
    let has_extended_text = doc
        .descendants()
        .any(|n| n.tag_name().name() == "extendedTextInteraction");
    let has_text_entry = doc
        .descendants()
        .any(|n| n.tag_name().name() == "textEntryInteraction");

    let question_type = if has_choice {
        let max_choices = doc
            .descendants()
            .find(|n| n.tag_name().name() == "choiceInteraction")
            .and_then(|n| n.attribute("maxChoices"))
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(1);
        if max_choices > 1 {
            QuestionType::McqMulti
        } else {
            QuestionType::McqSingle
        }
    } else if has_extended_text {
        QuestionType::Essay
    } else if has_text_entry {
        QuestionType::ShortAnswer
    } else {
        QuestionType::McqSingle
    };

    let prompt_text = doc
        .descendants()
        .find(|n| n.tag_name().name() == "prompt")
        .and_then(|n| n.text())
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    Ok(ImportedQtiQuestion {
        identifier,
        title,
        question_type,
        prompt_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_qti_choice_item() {
        let xml = r#"
        <assessmentItem identifier="Q1" title="Capital of Yemen">
          <itemBody>
            <choiceInteraction responseIdentifier="RESPONSE" maxChoices="1">
              <prompt>What is the capital of Yemen?</prompt>
            </choiceInteraction>
          </itemBody>
        </assessmentItem>"#;

        let item = parse_qti_assessment_item(xml).expect("valid QTI XML");
        assert_eq!(item.identifier, "Q1");
        assert_eq!(item.question_type, QuestionType::McqSingle);
        assert_eq!(item.prompt_text, "What is the capital of Yemen?");
    }
}
