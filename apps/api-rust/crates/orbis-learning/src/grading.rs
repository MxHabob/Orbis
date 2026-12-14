//! Auto-grading and Assessment Synchronization Engine for ORBIS LEARNING.

use crate::models::{
    GradedAnswer, QuestionType, QuizGradingPolicy, QuizQuestionSpec, StudentAnswerInput,
};
use rust_decimal::Decimal;
use std::collections::BTreeSet;

/// Grade a single student answer against a question specification.
pub fn grade_answer(spec: &QuizQuestionSpec, input: &StudentAnswerInput) -> GradedAnswer {
    match spec.question_type {
        QuestionType::McqSingle | QuestionType::TrueFalse => {
            let expected = spec.answer_key.get("correct").and_then(|v| v.as_str());
            let actual = input.answer.get("selected").and_then(|v| v.as_str());
            let is_correct = matches!((expected, actual), (Some(e), Some(a)) if e == a);
            GradedAnswer {
                question_id: spec.question_id,
                auto_graded: true,
                is_correct: Some(is_correct),
                awarded_points: if is_correct {
                    spec.max_points
                } else {
                    Decimal::ZERO
                },
            }
        }
        QuestionType::McqMulti => {
            let expected_set: BTreeSet<&str> = spec
                .answer_key
                .get("correct_set")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();
            let actual_set: BTreeSet<&str> = input
                .answer
                .get("selected_set")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();

            let is_correct = !expected_set.is_empty() && expected_set == actual_set;
            GradedAnswer {
                question_id: spec.question_id,
                auto_graded: true,
                is_correct: Some(is_correct),
                awarded_points: if is_correct {
                    spec.max_points
                } else {
                    Decimal::ZERO
                },
            }
        }
        QuestionType::Numeric => {
            let expected = spec.answer_key.get("value").and_then(|v| v.as_f64());
            let tolerance = spec
                .answer_key
                .get("tolerance")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .abs();
            let actual = input.answer.get("value").and_then(|v| v.as_f64());

            let is_correct = match (expected, actual) {
                (Some(e), Some(a)) => (e - a).abs() <= tolerance,
                _ => false,
            };
            GradedAnswer {
                question_id: spec.question_id,
                auto_graded: true,
                is_correct: Some(is_correct),
                awarded_points: if is_correct {
                    spec.max_points
                } else {
                    Decimal::ZERO
                },
            }
        }
        QuestionType::ShortAnswer | QuestionType::Essay | QuestionType::Matching => GradedAnswer {
            question_id: spec.question_id,
            auto_graded: false,
            is_correct: None,
            awarded_points: Decimal::ZERO,
        },
    }
}

/// Aggregate multiple quiz attempt scores according to the quiz grading policy.
pub fn resolve_attempt_score(policy: QuizGradingPolicy, attempt_scores: &[Decimal]) -> Decimal {
    if attempt_scores.is_empty() {
        return Decimal::ZERO;
    }
    match policy {
        QuizGradingPolicy::Highest => attempt_scores
            .iter()
            .copied()
            .max()
            .unwrap_or(Decimal::ZERO),
        QuizGradingPolicy::Latest => attempt_scores.last().copied().unwrap_or(Decimal::ZERO),
        QuizGradingPolicy::Average => {
            let sum: Decimal = attempt_scores.iter().copied().sum();
            sum / Decimal::from(attempt_scores.len())
        }
    }
}

/// Scale an LMS raw score (`score / raw_max`) into an ERP `AssessmentInstrument` scale (`target_max`).
pub fn scale_score_for_assessment(
    raw_score: Decimal,
    raw_max: Decimal,
    target_max: Decimal,
) -> Decimal {
    if raw_max <= Decimal::ZERO || target_max <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    ((raw_score / raw_max) * target_max).round_dp(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use uuid::Uuid;

    #[test]
    fn grades_mcq_and_numeric_with_tolerance() {
        let q1 = QuizQuestionSpec {
            question_id: Uuid::new_v4(),
            question_type: QuestionType::McqSingle,
            max_points: Decimal::new(5, 0),
            answer_key: json!({ "correct": "B" }),
        };
        let res1 = grade_answer(
            &q1,
            &StudentAnswerInput {
                question_id: q1.question_id,
                answer: json!({ "selected": "B" }),
            },
        );
        assert!(res1.auto_graded);
        assert_eq!(res1.is_correct, Some(true));
        assert_eq!(res1.awarded_points, Decimal::new(5, 0));

        let q2 = QuizQuestionSpec {
            question_id: Uuid::new_v4(),
            question_type: QuestionType::Numeric,
            max_points: Decimal::new(10, 0),
            answer_key: json!({ "value": 3.14, "tolerance": 0.02 }),
        };
        let res2 = grade_answer(
            &q2,
            &StudentAnswerInput {
                question_id: q2.question_id,
                answer: json!({ "value": 3.15 }),
            },
        );
        assert_eq!(res2.is_correct, Some(true));
        assert_eq!(res2.awarded_points, Decimal::new(10, 0));
    }

    #[test]
    fn resolves_attempt_policies_and_scales_to_erp() {
        let scores = [
            Decimal::new(60, 0),
            Decimal::new(90, 0),
            Decimal::new(75, 0),
        ];
        assert_eq!(
            resolve_attempt_score(QuizGradingPolicy::Highest, &scores),
            Decimal::new(90, 0)
        );
        assert_eq!(
            resolve_attempt_score(QuizGradingPolicy::Latest, &scores),
            Decimal::new(75, 0)
        );
        assert_eq!(
            resolve_attempt_score(QuizGradingPolicy::Average, &scores),
            Decimal::new(75, 0)
        );
        assert_eq!(
            scale_score_for_assessment(
                Decimal::new(18, 0),
                Decimal::new(20, 0),
                Decimal::new(100, 0)
            ),
            Decimal::new(90, 0)
        );
    }
}
