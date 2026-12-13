pub use orbis_domain::entities::academic_calculation::{AstNode, WeightedItem};
use orbis_domain::entities::academic_calculation::{
    CalculatedMeasure, CalculatedOutcome, CalculationInput, CalculationPlan, CalculationResult,
    CalculationUnit, OutcomePolicy, RoundingRule, WeightedMeasure,
};
#[allow(unused_imports)] // ComponentScore used by tests via super::*
use orbis_domain::entities::academic_policy::{
    AcademicPolicy, AcademicStatus, CalculationTrace, CalculationTraceStep, ComponentScore,
    PeriodAssessmentResult, PeriodComponentScores, RoundingMode, SubjectAnnualResult,
    SubjectTermResult, TermAnnualContribution, TiePolicy,
};
use orbis_domain::entities::entity_profile::TermWeightConfig;
use orbis_domain::errors::DomainError;
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use std::collections::HashMap;

pub struct CalcEngine {
    pub context: HashMap<String, Decimal>,
}

const MAX_DEPTH: usize = 64;

impl CalcEngine {
    pub fn new() -> Self {
        Self {
            context: HashMap::new(),
        }
    }

    pub fn set_variable(&mut self, name: &str, value: Decimal) {
        self.context.insert(name.to_string(), value);
    }

    pub fn evaluate(&self, node: &AstNode) -> Result<Decimal, DomainError> {
        self.evaluate_inner(node, 0)
    }

    fn evaluate_inner(&self, node: &AstNode, depth: usize) -> Result<Decimal, DomainError> {
        if depth > MAX_DEPTH {
            return Err(DomainError::Validation(format!(
                "Calculation formula exceeded maximum recursion depth ({})",
                MAX_DEPTH
            )));
        }
        match node {
            AstNode::Literal { value } => Ok(*value),
            AstNode::MeasureLiteral { value, .. } => Ok(*value),
            AstNode::Variable { name } => self.context.get(name).copied().ok_or_else(|| {
                DomainError::Validation(format!(
                    "Variable '{}' not found in evaluation context",
                    name
                ))
            }),
            AstNode::Add {
                operands,
                left,
                right,
            } => {
                let mut ops = operands.clone();
                if let Some(l) = left {
                    ops.insert(0, *l.clone());
                }
                if let Some(r) = right {
                    ops.push(*r.clone());
                }
                if ops.is_empty() {
                    return Err(empty_operand_error("addition"));
                }
                let mut sum = Decimal::ZERO;
                for op in &ops {
                    sum = sum
                        .checked_add(self.evaluate_inner(op, depth + 1)?)
                        .ok_or_else(|| arithmetic_overflow("addition"))?;
                }
                Ok(sum)
            }
            AstNode::Subtract { left, right } => {
                let l = self.evaluate_inner(left, depth + 1)?;
                let r = self.evaluate_inner(right, depth + 1)?;
                l.checked_sub(r)
                    .ok_or_else(|| arithmetic_overflow("subtraction"))
            }
            AstNode::Multiply {
                operands,
                left,
                right,
            } => {
                let mut ops = operands.clone();
                if let Some(l) = left {
                    ops.insert(0, *l.clone());
                }
                if let Some(r) = right {
                    ops.push(*r.clone());
                }
                if ops.is_empty() {
                    return Err(empty_operand_error("multiplication"));
                }
                let mut prod = Decimal::ONE;
                for op in &ops {
                    prod = prod
                        .checked_mul(self.evaluate_inner(op, depth + 1)?)
                        .ok_or_else(|| arithmetic_overflow("multiplication"))?;
                }
                Ok(prod)
            }
            AstNode::Divide { left, right } => {
                let l = self.evaluate_inner(left, depth + 1)?;
                let r = self.evaluate_inner(right, depth + 1)?;
                if r == Decimal::ZERO {
                    return Err(DomainError::Validation(
                        "Division by zero in calculation formula".to_string(),
                    ));
                }
                l.checked_div(r)
                    .ok_or_else(|| arithmetic_overflow("division"))
            }
            AstNode::Max { operands } => {
                if operands.is_empty() {
                    return Err(empty_operand_error("maximum"));
                }
                let mut max_val: Option<Decimal> = None;
                for op in operands {
                    let val = self.evaluate_inner(op, depth + 1)?;
                    max_val = Some(match max_val {
                        Some(current) => current.max(val),
                        None => val,
                    });
                }
                max_val.ok_or_else(|| empty_operand_error("maximum"))
            }
            AstNode::Min { operands } => {
                if operands.is_empty() {
                    return Err(empty_operand_error("minimum"));
                }
                let mut min_val: Option<Decimal> = None;
                for op in operands {
                    let val = self.evaluate_inner(op, depth + 1)?;
                    min_val = Some(match min_val {
                        Some(current) => current.min(val),
                        None => val,
                    });
                }
                min_val.ok_or_else(|| empty_operand_error("minimum"))
            }
            AstNode::Average { operands } => {
                if operands.is_empty() {
                    return Err(empty_operand_error("average"));
                }
                let mut sum = Decimal::ZERO;
                for op in operands {
                    sum = sum
                        .checked_add(self.evaluate_inner(op, depth + 1)?)
                        .ok_or_else(|| arithmetic_overflow("average"))?;
                }
                let count = Decimal::from(operands.len());
                sum.checked_div(count)
                    .ok_or_else(|| arithmetic_overflow("average"))
            }
            AstNode::WeightedSum { items, normalize } => {
                if items.is_empty() {
                    return Err(empty_operand_error("weighted sum"));
                }
                let mut sum = Decimal::ZERO;
                let mut total_weight = Decimal::ZERO;
                for item in items {
                    if item.weight < Decimal::ZERO {
                        return Err(DomainError::Validation(
                            "Weighted calculation terms cannot have negative weights".into(),
                        ));
                    }
                    let val = self.evaluate_inner(&item.node, depth + 1)?;
                    let weighted = val
                        .checked_mul(item.weight)
                        .ok_or_else(|| arithmetic_overflow("weighted multiplication"))?;
                    sum = sum
                        .checked_add(weighted)
                        .ok_or_else(|| arithmetic_overflow("weighted sum"))?;
                    total_weight = total_weight
                        .checked_add(item.weight)
                        .ok_or_else(|| arithmetic_overflow("weight total"))?;
                }
                if total_weight == Decimal::ZERO {
                    return Err(DomainError::Validation(
                        "Weighted calculations require a positive total weight".into(),
                    ));
                }
                if *normalize {
                    sum.checked_div(total_weight)
                        .ok_or_else(|| arithmetic_overflow("weighted average"))
                } else {
                    Ok(sum)
                }
            }
            AstNode::Convert {
                value,
                factor,
                offset,
                ..
            } => {
                if factor.is_zero() {
                    return Err(DomainError::Validation(
                        "Calculation conversion factor must not be zero".into(),
                    ));
                }
                self.evaluate_inner(value, depth + 1)?
                    .checked_mul(*factor)
                    .and_then(|converted| converted.checked_add(*offset))
                    .ok_or_else(|| arithmetic_overflow("conversion"))
            }
        }
    }
}

fn arithmetic_overflow(operation: &str) -> DomainError {
    DomainError::Validation(format!("Decimal overflow while evaluating {operation}"))
}

fn empty_operand_error(operation: &str) -> DomainError {
    DomainError::Validation(format!(
        "Calculation {operation} requires at least one operand"
    ))
}

fn validate_name(name: &str, kind: &str) -> Result<(), DomainError> {
    if name.trim().is_empty() {
        return Err(DomainError::Validation(format!("{kind} name is required")));
    }
    Ok(())
}

fn validate_unit(unit: &CalculationUnit) -> Result<(), DomainError> {
    if matches!(
        unit,
        CalculationUnit::Custom { scale: name } | CalculationUnit::Score { scale: name }
            if name.trim().is_empty()
    ) {
        return Err(DomainError::Validation(
            "Custom and score units must have a non-empty name".into(),
        ));
    }
    Ok(())
}

fn infer_unit(
    node: &AstNode,
    input_units: &HashMap<&str, CalculationUnit>,
    depth: usize,
) -> Result<CalculationUnit, DomainError> {
    if depth > MAX_DEPTH {
        return Err(DomainError::Validation(format!(
            "Calculation formula exceeded maximum recursion depth ({MAX_DEPTH})"
        )));
    }

    match node {
        AstNode::Literal { .. } => Ok(CalculationUnit::Dimensionless),
        AstNode::MeasureLiteral { unit, .. } => {
            validate_unit(unit)?;
            Ok(unit.clone())
        }
        AstNode::Variable { name } => input_units.get(name.as_str()).cloned().ok_or_else(|| {
            DomainError::Validation(format!(
                "Calculation formula references unknown input '{}'",
                name
            ))
        }),
        AstNode::Add {
            operands,
            left,
            right,
        } => {
            let mut nodes: Vec<&AstNode> = operands.iter().collect();
            if let Some(left) = left {
                nodes.insert(0, left);
            }
            if let Some(right) = right {
                nodes.push(right);
            }
            infer_same_unit(&nodes, input_units, depth, "addition")
        }
        AstNode::Subtract { left, right } => {
            let left = infer_unit(left, input_units, depth + 1)?;
            let right = infer_unit(right, input_units, depth + 1)?;
            ensure_same_unit(left, right, "subtraction")
        }
        AstNode::Multiply {
            operands,
            left,
            right,
        } => {
            let mut nodes: Vec<&AstNode> = operands.iter().collect();
            if let Some(left) = left {
                nodes.insert(0, left);
            }
            if let Some(right) = right {
                nodes.push(right);
            }
            if nodes.is_empty() {
                return Err(empty_operand_error("multiplication"));
            }
            let mut result = CalculationUnit::Dimensionless;
            for node in nodes {
                let unit = infer_unit(node, input_units, depth + 1)?;
                if result == CalculationUnit::Dimensionless {
                    result = unit;
                } else if unit != CalculationUnit::Dimensionless && unit != result {
                    return Err(DomainError::Validation(
                        "Multiplication of two dimensional measures requires an explicit derived unit"
                            .into(),
                    ));
                }
            }
            Ok(result)
        }
        AstNode::Divide { left, right } => {
            let numerator = infer_unit(left, input_units, depth + 1)?;
            let denominator = infer_unit(right, input_units, depth + 1)?;
            if denominator == CalculationUnit::Dimensionless {
                Ok(numerator)
            } else if numerator == denominator {
                Ok(CalculationUnit::Dimensionless)
            } else {
                Err(DomainError::Validation(format!(
                    "Cannot divide measures with units {:?} and {:?} without an explicit conversion",
                    numerator, denominator
                )))
            }
        }
        AstNode::Max { operands } => infer_same_unit(
            operands.iter().collect::<Vec<_>>().as_slice(),
            input_units,
            depth,
            "maximum",
        ),
        AstNode::Min { operands } => infer_same_unit(
            operands.iter().collect::<Vec<_>>().as_slice(),
            input_units,
            depth,
            "minimum",
        ),
        AstNode::Average { operands } => infer_same_unit(
            operands.iter().collect::<Vec<_>>().as_slice(),
            input_units,
            depth,
            "average",
        ),
        AstNode::WeightedSum { items, .. } => {
            if items.is_empty() {
                return Err(empty_operand_error("weighted sum"));
            }
            let mut total_weight = Decimal::ZERO;
            for item in items {
                if item.weight < Decimal::ZERO {
                    return Err(DomainError::Validation(
                        "Weighted calculation terms cannot have negative weights".into(),
                    ));
                }
                total_weight = total_weight
                    .checked_add(item.weight)
                    .ok_or_else(|| arithmetic_overflow("weight total"))?;
            }
            if total_weight == Decimal::ZERO {
                return Err(DomainError::Validation(
                    "Weighted calculations require a positive total weight".into(),
                ));
            }
            let nodes: Vec<&AstNode> = items.iter().map(|item| &item.node).collect();
            infer_same_unit(&nodes, input_units, depth, "weighted sum")
        }
        AstNode::Convert {
            value,
            from,
            to,
            factor,
            ..
        } => {
            validate_unit(from)?;
            validate_unit(to)?;
            if factor.is_zero() {
                return Err(DomainError::Validation(
                    "Calculation conversion factor must not be zero".into(),
                ));
            }
            let actual = infer_unit(value, input_units, depth + 1)?;
            if actual != *from {
                return Err(DomainError::Validation(format!(
                    "Conversion expected unit {:?}, but its value has unit {:?}",
                    from, actual
                )));
            }
            Ok(to.clone())
        }
    }
}

fn infer_same_unit(
    nodes: &[&AstNode],
    input_units: &HashMap<&str, CalculationUnit>,
    depth: usize,
    operation: &str,
) -> Result<CalculationUnit, DomainError> {
    if nodes.is_empty() {
        return Err(empty_operand_error(operation));
    }
    let mut units = nodes
        .iter()
        .map(|node| infer_unit(node, input_units, depth + 1));
    let Some(first) = units.next() else {
        return Err(empty_operand_error(operation));
    };
    let first = first?;
    for unit in units {
        let unit = unit?;
        if unit != first {
            return Err(DomainError::Validation(format!(
                "Calculation {operation} requires compatible units; found {:?} and {:?}",
                first, unit
            )));
        }
    }
    Ok(first)
}

fn ensure_same_unit(
    left: CalculationUnit,
    right: CalculationUnit,
    operation: &str,
) -> Result<CalculationUnit, DomainError> {
    if left != right {
        return Err(DomainError::Validation(format!(
            "Calculation {operation} requires compatible units; found {:?} and {:?}",
            left, right
        )));
    }
    Ok(left)
}

/// Applies rounding according to the specified policy and decimal precision.
pub fn apply_rounding(value: Decimal, mode: RoundingMode, dp: u32) -> Decimal {
    match mode {
        RoundingMode::RoundHalfUp => {
            value.round_dp_with_strategy(dp, RoundingStrategy::MidpointAwayFromZero)
        }
        RoundingMode::RoundUp => value.round_dp_with_strategy(dp, RoundingStrategy::AwayFromZero),
        RoundingMode::RoundDown => value.round_dp_with_strategy(dp, RoundingStrategy::ToZero),
        RoundingMode::Truncate => value.trunc_with_scale(dp),
    }
}

/// Authoritative School Academic Calculation Service.
pub struct AcademicCalculationEngine;

impl AcademicCalculationEngine {
    pub fn validate_plan(plan: &CalculationPlan) -> Result<(), DomainError> {
        if plan.version == 0 {
            return Err(DomainError::Validation(
                "Calculation plan version must be greater than zero".into(),
            ));
        }
        if plan.outputs.is_empty() {
            return Err(DomainError::Validation(
                "Calculation plan must declare at least one output".into(),
            ));
        }

        let mut known_units = HashMap::new();
        for input in &plan.inputs {
            validate_name(&input.name, "Calculation input")?;
            validate_unit(&input.unit)?;
            if input
                .minimum
                .zip(input.maximum)
                .is_some_and(|(minimum, maximum)| maximum < minimum)
            {
                return Err(DomainError::Validation(format!(
                    "Input '{}' maximum must be greater than or equal to minimum",
                    input.name
                )));
            }
            if known_units
                .insert(input.name.as_str(), input.unit.clone())
                .is_some()
            {
                return Err(DomainError::Validation(format!(
                    "Duplicate calculation input '{}'",
                    input.name
                )));
            }
        }

        let mut output_names = std::collections::HashSet::new();
        for output in &plan.outputs {
            validate_name(&output.name, "Calculation output")?;
            validate_unit(&output.unit)?;
            if !output_names.insert(output.name.as_str())
                || known_units.contains_key(output.name.as_str())
            {
                return Err(DomainError::Validation(format!(
                    "Calculation output '{}' conflicts with another input or output",
                    output.name
                )));
            }
            if output.rounding.is_some_and(|rule| rule.decimal_places > 28) {
                return Err(DomainError::Validation(
                    "Calculation outputs support at most 28 decimal places".into(),
                ));
            }
            let expression_unit = infer_unit(&output.expression, &known_units, 0)?;
            if expression_unit != output.unit {
                return Err(DomainError::Validation(format!(
                    "Output '{}' declares unit {:?}, but its expression produces {:?}",
                    output.name, output.unit, expression_unit
                )));
            }
            known_units.insert(output.name.as_str(), output.unit.clone());
        }

        Ok(())
    }

    pub fn calculate_plan(
        plan: &CalculationPlan,
        values: &HashMap<String, Decimal>,
    ) -> Result<CalculationResult, DomainError> {
        Self::validate_plan(plan)?;
        let inputs_by_name: HashMap<&str, &CalculationInput> = plan
            .inputs
            .iter()
            .map(|input| (input.name.as_str(), input))
            .collect();

        if let Some(unknown) = values
            .keys()
            .find(|name| !inputs_by_name.contains_key(name.as_str()))
        {
            return Err(DomainError::Validation(format!(
                "Unknown calculation input '{}'",
                unknown
            )));
        }

        let mut evaluator = CalcEngine::new();
        for input in &plan.inputs {
            let Some(value) = values.get(&input.name) else {
                if input.is_required {
                    return Err(DomainError::Validation(format!(
                        "Required calculation input '{}' is missing",
                        input.name
                    )));
                }
                continue;
            };
            if input.minimum.is_some_and(|minimum| *value < minimum)
                || input.maximum.is_some_and(|maximum| *value > maximum)
            {
                return Err(DomainError::Validation(format!(
                    "Calculation input '{}' is outside its declared range",
                    input.name
                )));
            }
            evaluator.set_variable(&input.name, *value);
        }

        let mut outputs = Vec::with_capacity(plan.outputs.len());
        for output in &plan.outputs {
            let mut value = evaluator.evaluate(&output.expression)?;
            if let Some(rounding) = output.rounding {
                value = apply_rounding(value, rounding.mode, rounding.decimal_places);
            }
            evaluator.set_variable(&output.name, value);
            outputs.push(CalculatedMeasure {
                name: output.name.clone(),
                unit: output.unit.clone(),
                value,
            });
        }

        Ok(CalculationResult {
            policy_version: plan.version,
            outputs,
        })
    }

    pub fn evaluate_outcome(
        value: Decimal,
        unit: &CalculationUnit,
        policy: &OutcomePolicy,
    ) -> Result<CalculatedOutcome, DomainError> {
        validate_unit(&policy.unit)?;
        if unit != &policy.unit {
            return Err(DomainError::Validation(
                "Outcome policy unit does not match the calculated measure".into(),
            ));
        }
        if policy
            .pass_at_or_above
            .zip(policy.honors_at_or_above)
            .is_some_and(|(pass, honors)| honors < pass)
            || (policy.honors_at_or_above.is_some() && policy.pass_at_or_above.is_none())
        {
            return Err(DomainError::Validation(
                "An honors threshold must not be lower than, and requires, a passing threshold"
                    .into(),
            ));
        }
        let mut codes = std::collections::HashSet::new();
        let mut thresholds = std::collections::HashSet::new();
        for band in &policy.grade_bands {
            validate_name(&band.code, "Grade band code")?;
            validate_name(&band.label, "Grade band label")?;
            if !codes.insert(band.code.as_str()) || !thresholds.insert(band.minimum_score) {
                return Err(DomainError::Validation(
                    "Grade band codes and minimum scores must be unique".into(),
                ));
            }
        }

        let grade_code = policy
            .grade_bands
            .iter()
            .filter(|band| value >= band.minimum_score)
            .max_by_key(|band| band.minimum_score)
            .map(|band| band.code.clone());
        Ok(CalculatedOutcome {
            is_passed: policy.pass_at_or_above.map(|threshold| value >= threshold),
            is_honors: policy
                .honors_at_or_above
                .map(|threshold| value >= threshold),
            grade_code,
        })
    }

    pub fn calculate_weighted_average(
        measures: &[WeightedMeasure],
        rounding: Option<RoundingRule>,
    ) -> Result<Decimal, DomainError> {
        if let Some(rule) = rounding
            && rule.decimal_places > 28
        {
            return Err(DomainError::Validation(
                "Weighted average supports at most 28 decimal places".into(),
            ));
        }

        let mut weighted_total = Decimal::ZERO;
        let mut total_weight = Decimal::ZERO;
        for measure in measures {
            if measure.weight < Decimal::ZERO {
                return Err(DomainError::Validation(
                    "Weighted average weights cannot be negative".into(),
                ));
            }
            if !measure.included {
                continue;
            }
            weighted_total = weighted_total
                .checked_add(
                    measure
                        .value
                        .checked_mul(measure.weight)
                        .ok_or_else(|| arithmetic_overflow("weighted average multiplication"))?,
                )
                .ok_or_else(|| arithmetic_overflow("weighted average total"))?;
            total_weight = total_weight
                .checked_add(measure.weight)
                .ok_or_else(|| arithmetic_overflow("weighted average weight total"))?;
        }
        if total_weight <= Decimal::ZERO {
            return Err(DomainError::Validation(
                "Weighted average requires a positive included weight".into(),
            ));
        }

        let average = weighted_total
            .checked_div(total_weight)
            .ok_or_else(|| arithmetic_overflow("weighted average division"))?;
        Ok(rounding.map_or(average, |rule| {
            apply_rounding(average, rule.mode, rule.decimal_places)
        }))
    }

    /// Raw unrounded monthly/period component sum (each component capped at its max_score).
    pub fn calculate_monthly_total_raw(breakdown: &PeriodComponentScores) -> Decimal {
        breakdown
            .components
            .iter()
            .map(|c| c.score.max(Decimal::ZERO).min(c.max_score))
            .sum()
    }

    /// Compatibility adapter for legacy period score DTOs.
    pub fn calculate_monthly_total(
        breakdown: &PeriodComponentScores,
        policy: &AcademicPolicy,
    ) -> Result<Decimal, DomainError> {
        let raw = Self::calculate_monthly_total_raw(breakdown);
        Ok(apply_rounding(
            raw,
            policy.rounding_mode,
            policy.decimal_places,
        ))
    }

    /// Compatibility adapter that maps the legacy term DTO to a general calculation plan.
    /// Preserves full Decimal precision through all intermediate steps unless
    /// `policy.round_intermediate_results` is explicitly enabled, and attaches a
    /// complete `CalculationTrace` for explainability.
    pub fn calculate_subject_term_result(
        subject_id: uuid::Uuid,
        subject_code: String,
        subject_name: String,
        subject_name_ar: Option<String>,
        credit_hours: Decimal,
        monthly_results: Vec<PeriodAssessmentResult>,
        term_final_exam: Option<Decimal>,
        policy: &AcademicPolicy,
    ) -> Result<SubjectTermResult, DomainError> {
        Self::calculate_subject_term_result_with_exam_max(
            subject_id,
            subject_code,
            subject_name,
            subject_name_ar,
            credit_hours,
            monthly_results,
            term_final_exam,
            term_final_exam.map(|_| policy.exam_max_score),
            policy,
        )
    }

    /// Calculate with the actual maximum recorded for this final exam. This
    /// keeps relative country/institution conditions correct when exam scales vary.
    pub fn calculate_subject_term_result_with_exam_max(
        subject_id: uuid::Uuid,
        subject_code: String,
        subject_name: String,
        subject_name_ar: Option<String>,
        credit_hours: Decimal,
        monthly_results: Vec<PeriodAssessmentResult>,
        term_final_exam: Option<Decimal>,
        recorded_exam_max: Option<Decimal>,
        policy: &AcademicPolicy,
    ) -> Result<SubjectTermResult, DomainError> {
        Self::calculate_subject_term_result_with_exam_status(
            subject_id,
            subject_code,
            subject_name,
            subject_name_ar,
            credit_hours,
            monthly_results,
            term_final_exam,
            recorded_exam_max,
            None,
            policy,
        )
    }

    pub fn calculate_subject_term_result_with_exam_status(
        subject_id: uuid::Uuid,
        subject_code: String,
        subject_name: String,
        subject_name_ar: Option<String>,
        credit_hours: Decimal,
        monthly_results: Vec<PeriodAssessmentResult>,
        term_final_exam: Option<Decimal>,
        recorded_exam_max: Option<Decimal>,
        exam_entry_status: Option<orbis_domain::entities::grade::GradeEntryStatus>,
        policy: &AcademicPolicy,
    ) -> Result<SubjectTermResult, DomainError> {
        let mut monthly_totals_raw = Vec::with_capacity(monthly_results.len());
        let mut monthly_total_max = Decimal::from(100);
        let mut trace_steps = Vec::new();

        for par in &monthly_results {
            let raw_month = Self::calculate_monthly_total_raw(&par.breakdown);
            let rounded_month =
                apply_rounding(raw_month, policy.rounding_mode, policy.decimal_places);
            let used_month = if policy.round_intermediate_results {
                rounded_month
            } else {
                raw_month
            };
            monthly_totals_raw.push(used_month);
            if par.breakdown.total_max > Decimal::ZERO {
                monthly_total_max = par.breakdown.total_max;
            }
            trace_steps.push(CalculationTraceStep {
                label: format!("Period {} total", par.period_name),
                label_ar: par
                    .period_name_ar
                    .as_ref()
                    .map(|ar| format!("مجموع فترة {}", ar)),
                formula: "sum(min(component.score, component.max_score))".into(),
                raw_value: raw_month,
                rounded_value: rounded_month,
                weight: None,
                max_value: Some(par.breakdown.total_max),
            });
        }

        let coursework_max = policy.coursework_max_score;
        let exam_max = policy.exam_max_score;
        let term_final_exam_max = recorded_exam_max
            .filter(|maximum| *maximum > Decimal::ZERO)
            .unwrap_or(exam_max);
        let term_max = if policy.term_max_score > Decimal::ZERO {
            policy.term_max_score
        } else {
            coursework_max + exam_max
        };

        // Step 1: Monthly average (unrounded unless round_intermediate_results == true)
        let raw_monthly_avg = if monthly_totals_raw.is_empty() {
            Decimal::ZERO
        } else {
            let sum: Decimal = monthly_totals_raw.iter().copied().sum();
            sum / Decimal::from(monthly_totals_raw.len())
        };
        let display_monthly_avg =
            apply_rounding(raw_monthly_avg, policy.rounding_mode, policy.decimal_places);
        let effective_monthly_avg = if policy.round_intermediate_results {
            display_monthly_avg
        } else {
            raw_monthly_avg
        };
        trace_steps.push(CalculationTraceStep {
            label: "Monthly average".into(),
            label_ar: Some("متوسط الأشهر".into()),
            formula: format!("avg({} sub-periods)", monthly_totals_raw.len()),
            raw_value: raw_monthly_avg,
            rounded_value: display_monthly_avg,
            weight: None,
            max_value: Some(monthly_total_max),
        });

        // Step 2: Weighted coursework contribution
        let raw_monthly_contribution = if monthly_total_max > Decimal::ZERO {
            ((effective_monthly_avg / monthly_total_max) * coursework_max)
                .max(Decimal::ZERO)
                .min(coursework_max)
        } else {
            Decimal::ZERO
        };
        let display_monthly_contribution = apply_rounding(
            raw_monthly_contribution,
            policy.rounding_mode,
            policy.decimal_places,
        );
        let effective_monthly_contribution = if policy.round_intermediate_results {
            display_monthly_contribution
        } else {
            raw_monthly_contribution
        };
        trace_steps.push(CalculationTraceStep {
            label: "Coursework contribution".into(),
            label_ar: Some("محصلة أعمال السنة".into()),
            formula: format!("(monthly_avg / {}) * {}", monthly_total_max, coursework_max),
            raw_value: raw_monthly_contribution,
            rounded_value: display_monthly_contribution,
            weight: Some(coursework_max),
            max_value: Some(coursework_max),
        });

        // Step 3: Capped term exam + raw term total
        let normalized_exam_score = term_final_exam.map(|score| {
            if term_final_exam_max > Decimal::ZERO {
                (score / term_final_exam_max) * exam_max
            } else {
                Decimal::ZERO
            }
        });
        let capped_exam = normalized_exam_score
            .unwrap_or(Decimal::ZERO)
            .max(Decimal::ZERO)
            .min(exam_max);
        let raw_term_total = (effective_monthly_contribution + capped_exam).min(term_max);
        let term_total =
            apply_rounding(raw_term_total, policy.rounding_mode, policy.decimal_places);
        let effective_term_total = if policy.round_intermediate_results {
            term_total
        } else {
            raw_term_total
        };
        trace_steps.push(CalculationTraceStep {
            label: "Term total".into(),
            label_ar: Some("مجموع الفصل الدراسي".into()),
            formula: format!(
                "coursework_contribution + min((term_exam / {}) * {}, {})",
                term_final_exam_max, exam_max, exam_max
            ),
            raw_value: raw_term_total,
            rounded_value: term_total,
            weight: None,
            max_value: Some(term_max),
        });

        // Step 4: Final percentage (rounded at output boundary)
        let raw_percentage = if term_max > Decimal::ZERO {
            (effective_term_total / term_max) * Decimal::from(100)
        } else {
            Decimal::ZERO
        };
        let percentage =
            apply_rounding(raw_percentage, policy.rounding_mode, policy.decimal_places);
        trace_steps.push(CalculationTraceStep {
            label: "Term percentage".into(),
            label_ar: Some("النسبة المئوية للفصل".into()),
            formula: format!("(term_total / {}) * 100", term_max),
            raw_value: raw_percentage,
            rounded_value: percentage,
            weight: None,
            max_value: Some(Decimal::from(100)),
        });

        use orbis_domain::entities::grade::GradeEntryStatus;
        let is_exempt_exam = exam_entry_status == Some(GradeEntryStatus::Exempt);
        let is_excused_exam = exam_entry_status == Some(GradeEntryStatus::Excused);
        let is_absent_exam = exam_entry_status == Some(GradeEntryStatus::Absent);
        let is_deprived_exam = exam_entry_status == Some(GradeEntryStatus::Deprived);

        let passing_threshold = policy.effective_passing_threshold(subject_id, &subject_code);
        let counts_in_total =
            policy.subject_counts_in_total(subject_id, &subject_code) && !is_exempt_exam;
        let counts_in_gpa =
            policy.subject_counts_in_gpa(subject_id, &subject_code) && !is_exempt_exam;

        let is_incomplete = term_final_exam.is_none() || is_excused_exam;
        let exam_percentage = term_final_exam.map(|score| {
            if term_final_exam_max > Decimal::ZERO {
                (score / term_final_exam_max) * Decimal::from(100)
            } else {
                Decimal::ZERO
            }
        });
        let relative_exam_gate =
            policy.effective_minimum_final_exam_percentage(subject_id, &subject_code);
        let failed_min_exam = !is_exempt_exam
            && !is_excused_exam
            && !is_absent_exam
            && !is_deprived_exam
            && term_final_exam.is_some_and(|score| {
                !policy.meets_final_exam_requirement(
                    subject_id,
                    &subject_code,
                    score,
                    term_final_exam_max,
                )
            });

        let status = if is_deprived_exam {
            AcademicStatus::Deprived
        } else if is_absent_exam {
            AcademicStatus::Absent
        } else if is_incomplete {
            AcademicStatus::Incomplete
        } else if is_exempt_exam {
            AcademicStatus::Passed
        } else if failed_min_exam {
            AcademicStatus::Failed
        } else if percentage >= policy.honors_threshold_percentage {
            AcademicStatus::PassedWithHonors
        } else if percentage >= passing_threshold {
            AcademicStatus::Passed
        } else {
            AcademicStatus::Failed
        };

        let eval = policy.evaluate_subject_percentage(
            subject_id,
            &subject_code,
            percentage,
            failed_min_exam || is_deprived_exam || is_absent_exam,
        );
        let letter_grade = eval.letter_grade;
        let mut trace_notes = Vec::new();
        if failed_min_exam {
            trace_notes.push("Failed minimum final examination score requirement".into());
        }
        if let (Some(minimum), Some(percentage)) = (relative_exam_gate, exam_percentage) {
            trace_steps.push(CalculationTraceStep {
                label: "Final exam minimum percentage".into(),
                label_ar: Some("الحد الأدنى النسبي للاختبار النهائي".into()),
                formula: format!(
                    "({} / {}) * 100 >= {}",
                    term_final_exam.unwrap_or_default(),
                    term_final_exam_max,
                    minimum
                ),
                raw_value: percentage,
                rounded_value: apply_rounding(
                    percentage,
                    policy.rounding_mode,
                    policy.decimal_places,
                ),
                weight: None,
                max_value: Some(Decimal::from(100)),
            });
        }
        if !counts_in_total {
            trace_notes.push("Excluded from overall total by policy".into());
        }

        let trace = CalculationTrace {
            policy_version: policy.policy_version,
            rounding_mode: policy.rounding_mode,
            decimal_places: policy.decimal_places,
            round_intermediate_results: policy.round_intermediate_results,
            steps: trace_steps,
            notes: trace_notes,
        };

        Ok(SubjectTermResult {
            subject_id,
            subject_code,
            subject_name,
            subject_name_ar,
            credit_hours,
            monthly_results,
            monthly_average: display_monthly_avg,
            monthly_contribution: display_monthly_contribution,
            monthly_contribution_max: coursework_max,
            term_final_exam,
            term_final_exam_max,
            term_total,
            term_max,
            percentage,
            letter_grade: (status != AcademicStatus::Incomplete).then_some(letter_grade),
            status,
            counts_in_total,
            counts_in_gpa,
            original_score: None,
            grace_marks_applied: None,
            is_resit: false,
            trace: Some(trace),
        })
    }

    /// General N-term annual subject calculation supporting any number of terms
    /// and custom per-term weights from the Entity Profile (2-term, trimester, quarter,
    /// semester + summer, etc.). Keeps full Decimal precision until final output rounding.
    pub fn calculate_subject_annual_result_multi_term(
        subject_id: uuid::Uuid,
        subject_code: String,
        subject_name: String,
        subject_name_ar: Option<String>,
        credit_hours: Decimal,
        terms: Vec<(
            Option<uuid::Uuid>,
            TermWeightConfig,
            Option<SubjectTermResult>,
        )>,
        policy: &AcademicPolicy,
    ) -> Result<SubjectAnnualResult, DomainError> {
        let mut contributions = Vec::with_capacity(terms.len());
        let mut trace_steps = Vec::new();
        let mut raw_annual_total = Decimal::ZERO;
        let mut configured_weight_sum = Decimal::ZERO;
        let mut any_term_present = false;
        let mut incomplete_term = false;
        let mut deprived_term = false;

        for (period_id, weight_cfg, term_res) in terms {
            incomplete_term |= match term_res.as_ref() {
                Some(result) => result.status == AcademicStatus::Incomplete,
                None => !weight_cfg.is_optional,
            };
            if term_res
                .as_ref()
                .is_some_and(|result| result.status == AcademicStatus::Deprived)
                && !weight_cfg.is_optional
            {
                deprived_term = true;
            }
            if !weight_cfg.is_optional {
                configured_weight_sum += weight_cfg.weight;
            } else if term_res.is_some() && weight_cfg.weight > Decimal::ZERO {
                configured_weight_sum += weight_cfg.weight;
            }

            let (raw_score, raw_max, weighted_raw) = if let Some(ref res) = term_res {
                any_term_present = true;
                // Prefer unrounded raw term_total from trace when !round_intermediate_results
                // and term_total has not been manually overridden after trace generation.
                let term_raw = if !policy.round_intermediate_results {
                    res.trace
                        .as_ref()
                        .and_then(|t| t.steps.iter().find(|s| s.label == "Term total"))
                        .filter(|s| s.rounded_value == res.term_total)
                        .map(|s| s.raw_value)
                        .unwrap_or(res.term_total)
                } else {
                    res.term_total
                };
                let contribution =
                    if res.term_max > Decimal::ZERO && weight_cfg.weight > Decimal::ZERO {
                        if res.term_max == weight_cfg.weight {
                            term_raw
                        } else {
                            (term_raw / res.term_max) * weight_cfg.weight
                        }
                    } else {
                        Decimal::ZERO
                    };
                (term_raw, res.term_max, contribution)
            } else {
                (Decimal::ZERO, policy.term_max_score, Decimal::ZERO)
            };

            let display_weighted =
                apply_rounding(weighted_raw, policy.rounding_mode, policy.decimal_places);
            let effective_weighted = if policy.round_intermediate_results {
                display_weighted
            } else {
                weighted_raw
            };
            raw_annual_total += effective_weighted;

            trace_steps.push(CalculationTraceStep {
                label: format!("Term {} contribution", weight_cfg.name),
                label_ar: Some(format!("محصلة {}", weight_cfg.name_ar)),
                formula: format!("(term_raw / {}) * weight({})", raw_max, weight_cfg.weight),
                raw_value: weighted_raw,
                rounded_value: display_weighted,
                weight: Some(weight_cfg.weight),
                max_value: Some(weight_cfg.weight),
            });

            contributions.push(TermAnnualContribution {
                period_id,
                term_code: weight_cfg.code,
                term_name: weight_cfg.name,
                term_name_ar: Some(weight_cfg.name_ar),
                weight: weight_cfg.weight,
                raw_score,
                raw_max,
                weighted_contribution: display_weighted,
                result: term_res,
            });
        }

        let annual_max = if policy.annual_max_score > Decimal::ZERO {
            policy.annual_max_score
        } else if configured_weight_sum > Decimal::ZERO {
            configured_weight_sum
        } else {
            Decimal::from(100)
        };

        // Normalize if configured weights sum differs from annual_max
        let normalized_raw_total =
            if configured_weight_sum > Decimal::ZERO && configured_weight_sum != annual_max {
                (raw_annual_total / configured_weight_sum) * annual_max
            } else {
                raw_annual_total
            }
            .min(annual_max);

        let annual_total = apply_rounding(
            normalized_raw_total,
            policy.rounding_mode,
            policy.decimal_places,
        );
        let effective_annual = if policy.round_intermediate_results {
            annual_total
        } else {
            normalized_raw_total
        };
        let raw_percentage = if annual_max > Decimal::ZERO {
            (effective_annual / annual_max) * Decimal::from(100)
        } else {
            Decimal::ZERO
        };
        let percentage =
            apply_rounding(raw_percentage, policy.rounding_mode, policy.decimal_places);

        trace_steps.push(CalculationTraceStep {
            label: "Annual total".into(),
            label_ar: Some("المجموع السنوي".into()),
            formula: format!("sum(term_contributions) / max({})", annual_max),
            raw_value: normalized_raw_total,
            rounded_value: annual_total,
            weight: None,
            max_value: Some(annual_max),
        });
        trace_steps.push(CalculationTraceStep {
            label: "Annual percentage".into(),
            label_ar: Some("النسبة المئوية السنوية".into()),
            formula: format!("(annual_total / {}) * 100", annual_max),
            raw_value: raw_percentage,
            rounded_value: percentage,
            weight: None,
            max_value: Some(Decimal::from(100)),
        });

        let passing_threshold = policy.effective_passing_threshold(subject_id, &subject_code);
        let counts_in_total = policy.subject_counts_in_total(subject_id, &subject_code);
        let counts_in_gpa = policy.subject_counts_in_gpa(subject_id, &subject_code);

        let status = if deprived_term {
            AcademicStatus::Deprived
        } else if !any_term_present || incomplete_term {
            AcademicStatus::Incomplete
        } else if percentage >= policy.honors_threshold_percentage {
            AcademicStatus::PassedWithHonors
        } else if percentage >= passing_threshold {
            AcademicStatus::Passed
        } else {
            AcademicStatus::Failed
        };

        let letter_grade = policy
            .evaluate_subject_percentage(
                subject_id,
                &subject_code,
                percentage,
                deprived_term,
            )
            .letter_grade;
        let term_1_result = contributions.first().and_then(|c| c.result.clone());
        let term_2_result = contributions.get(1).and_then(|c| c.result.clone());

        let trace = CalculationTrace {
            policy_version: policy.policy_version,
            rounding_mode: policy.rounding_mode,
            decimal_places: policy.decimal_places,
            round_intermediate_results: policy.round_intermediate_results,
            steps: trace_steps,
            notes: Vec::new(),
        };

        let any_resit = contributions
            .iter()
            .any(|c| c.result.as_ref().is_some_and(|r| r.is_resit));
        Ok(SubjectAnnualResult {
            subject_id,
            subject_code,
            subject_name,
            subject_name_ar,
            credit_hours,
            term_1_result,
            term_2_result,
            term_results: contributions,
            annual_total,
            annual_max,
            percentage,
            letter_grade: (status != AcademicStatus::Incomplete).then_some(letter_grade),
            status,
            counts_in_total,
            counts_in_gpa,
            original_score: None,
            grace_marks_applied: None,
            is_resit: any_resit,
            trace: Some(trace),
        })
    }

    /// Compatibility adapter that maps the legacy 2-term annual DTO to the N-term engine.
    pub fn calculate_subject_annual_result(
        subject_id: uuid::Uuid,
        subject_code: String,
        subject_name: String,
        subject_name_ar: Option<String>,
        credit_hours: Decimal,
        term_1_result: Option<SubjectTermResult>,
        term_2_result: Option<SubjectTermResult>,
        policy: &AcademicPolicy,
    ) -> Result<SubjectAnnualResult, DomainError> {
        let half = policy.annual_max_score / Decimal::from(2);
        let w1 = policy
            .term_weights
            .first()
            .cloned()
            .unwrap_or(TermWeightConfig {
                code: "T1".into(),
                name: "Term 1".into(),
                name_ar: "الفصل الأول".into(),
                weight: half,
                is_optional: false,
            });
        let w2 = policy
            .term_weights
            .get(1)
            .cloned()
            .unwrap_or(TermWeightConfig {
                code: "T2".into(),
                name: "Term 2".into(),
                name_ar: "الفصل الثاني".into(),
                weight: half,
                is_optional: false,
            });
        Self::calculate_subject_annual_result_multi_term(
            subject_id,
            subject_code,
            subject_name,
            subject_name_ar,
            credit_hours,
            vec![(None, w1, term_1_result), (None, w2, term_2_result)],
            policy,
        )
    }

    /// Calculates a vocational training module result combining theory, practical skills, and mandatory competency gate.
    pub fn calculate_vocational_module_result(
        subject_id: uuid::Uuid,
        subject_code: String,
        subject_name: String,
        subject_name_ar: Option<String>,
        theory_score: Option<Decimal>,
        practical_score: Option<Decimal>,
        competency_mastered: bool,
        policy: &AcademicPolicy,
    ) -> Result<SubjectTermResult, DomainError> {
        let theory = theory_score.unwrap_or(Decimal::ZERO);
        let practical = practical_score.unwrap_or(Decimal::ZERO);
        let theory_max = policy.coursework_max_score; // e.g. 40
        let practical_max = policy.exam_max_score; // e.g. 60
        let total_max = theory_max + practical_max;

        let total_score = theory.min(theory_max) + practical.min(practical_max);
        let percentage = if total_max > Decimal::ZERO {
            apply_rounding(
                (total_score / total_max) * Decimal::from(100),
                policy.rounding_mode,
                policy.decimal_places,
            )
        } else {
            Decimal::ZERO
        };

        let is_incomplete = theory_score.is_none() || practical_score.is_none();
        let min_practical_met = policy.meets_final_exam_requirement(
            subject_id,
            &subject_code,
            practical,
            practical_max,
        );

        let status = if is_incomplete {
            AcademicStatus::Incomplete
        } else if !competency_mastered || !min_practical_met {
            AcademicStatus::Failed
        } else if percentage >= policy.honors_threshold_percentage {
            AcademicStatus::PassedWithHonors
        } else if percentage >= policy.passing_threshold_percentage {
            AcademicStatus::Passed
        } else {
            AcademicStatus::Failed
        };

        let letter_grade = Self::resolve_letter_grade(percentage, policy);
        let counts_in_total = policy.subject_counts_in_total(subject_id, &subject_code);
        let counts_in_gpa = policy.subject_counts_in_gpa(subject_id, &subject_code);

        Ok(SubjectTermResult {
            subject_id,
            subject_code,
            subject_name,
            subject_name_ar,
            credit_hours: Decimal::from(3),
            monthly_results: vec![],
            monthly_average: theory,
            monthly_contribution: theory,
            monthly_contribution_max: theory_max,
            term_final_exam: practical_score,
            term_final_exam_max: practical_max,
            term_total: total_score,
            term_max: total_max,
            percentage,
            letter_grade: (status != AcademicStatus::Incomplete).then_some(letter_grade),
            status,
            counts_in_total,
            counts_in_gpa,
            original_score: None,
            grace_marks_applied: None,
            is_resit: false,
            trace: None,
        })
    }

    // ═══════════════════════════════════════════════════════════════
    // Certificate Examination (Thanawiya / Basic Certificate)
    // ═══════════════════════════════════════════════════════════════

    /// Resolves the cumulative prior-year contribution score.
    ///
    /// Implements the verified Sana'a MoE formula:
    ///   cumulative = avg(prior_year_annual_scores) / divisor
    ///
    /// For Thanawiya (Grade 12):
    ///   - prior_year_annual_scores = [Grade 9 annual, Grade 10 annual, Grade 11 annual]
    ///   - Each out of 100
    ///   - divisor = 5 (100 → 20 scale)
    ///   - Result: max 20 points
    ///
    /// Returns `None` if no prior-year scores are available.
    pub fn resolve_cumulative_score(
        prior_year_annual_scores: &[Decimal],
        cumulative_max_score: Decimal,
        annual_max_score: Decimal,
        policy: &AcademicPolicy,
    ) -> Option<Decimal> {
        if prior_year_annual_scores.is_empty() || annual_max_score == Decimal::ZERO {
            return None;
        }

        let sum: Decimal = prior_year_annual_scores.iter().copied().sum();
        let count = Decimal::from(prior_year_annual_scores.len());
        let average = sum / count;

        // Normalize: average (out of annual_max) → cumulative_max scale
        // e.g., avg=80 out of 100, cumulative_max=20 → 80/100*20 = 16
        let cumulative = (average / annual_max_score) * cumulative_max_score;
        let rounded = apply_rounding(cumulative, policy.rounding_mode, policy.decimal_places);
        Some(rounded.min(cumulative_max_score))
    }

    /// Calculates a certificate examination result for a single subject.
    ///
    /// Combines the ministerial exam score and the cumulative prior-year
    /// contribution into a final certificate score.
    ///
    /// For Yemen Thanawiya (Grade 12):
    ///   - exam_score: out of 80 (ministerial exam)
    ///   - cumulative_score: out of 20 (resolved from prior years)
    ///   - total: out of 100
    pub fn calculate_certificate_result(
        subject_id: uuid::Uuid,
        subject_code: String,
        subject_name: String,
        subject_name_ar: Option<String>,
        credit_hours: Decimal,
        exam_score: Option<Decimal>,
        cumulative_score: Option<Decimal>,
        policy: &AcademicPolicy,
    ) -> Result<SubjectTermResult, DomainError> {
        let exam_max = policy.certificate_exam_max_score; // 80
        let cumul_max = policy.certificate_cumulative_max_score; // 20
        let total_max = exam_max + cumul_max; // 100

        let exam = exam_score.unwrap_or(Decimal::ZERO).min(exam_max);
        let cumul = cumulative_score.unwrap_or(Decimal::ZERO).min(cumul_max);
        let total_score = exam + cumul;

        let percentage = if total_max > Decimal::ZERO {
            apply_rounding(
                (total_score / total_max) * Decimal::from(100),
                policy.rounding_mode,
                policy.decimal_places,
            )
        } else {
            Decimal::ZERO
        };

        let is_incomplete = exam_score.is_none();
        let status = if is_incomplete {
            AcademicStatus::Incomplete
        } else if percentage >= policy.honors_threshold_percentage {
            AcademicStatus::PassedWithHonors
        } else if percentage >= policy.passing_threshold_percentage {
            AcademicStatus::Passed
        } else {
            AcademicStatus::Failed
        };

        let letter_grade = Self::resolve_letter_grade(percentage, policy);
        let counts_in_total = policy.subject_counts_in_total(subject_id, &subject_code);
        let counts_in_gpa = policy.subject_counts_in_gpa(subject_id, &subject_code);

        // Map onto SubjectTermResult — reuse the existing structure:
        //   monthly_contribution = cumulative_score (prior-year contribution)
        //   term_final_exam = exam_score (ministerial exam)
        //   term_total = total (certificate result)
        Ok(SubjectTermResult {
            subject_id,
            subject_code,
            subject_name,
            subject_name_ar,
            credit_hours,
            monthly_results: vec![], // No monthly breakdown for certificates
            monthly_average: cumul,  // cumulative score
            monthly_contribution: cumul,
            monthly_contribution_max: cumul_max,
            term_final_exam: exam_score,
            term_final_exam_max: exam_max,
            term_total: total_score,
            term_max: total_max,
            percentage,
            letter_grade: (status != AcademicStatus::Incomplete).then_some(letter_grade),
            status,
            counts_in_total,
            counts_in_gpa,
            original_score: None,
            grace_marks_applied: None,
            is_resit: false,
            trace: None,
        })
    }

    /// Computes policy-driven ranks, including exact fractional tie ranks.
    pub fn compute_rankings<T: Copy + Eq + std::hash::Hash>(
        items: &[(T, Decimal)],
        tie_policy: TiePolicy,
    ) -> Vec<(T, Decimal)> {
        let mut sorted = items.to_vec();
        sorted.sort_by(|left, right| right.1.cmp(&left.1));

        let mut results = Vec::with_capacity(sorted.len());
        let mut start = 0;
        let mut dense_rank = 0u32;
        while start < sorted.len() {
            let mut end = start + 1;
            while end < sorted.len() && sorted[end].1 == sorted[start].1 {
                end += 1;
            }
            dense_rank += 1;
            let rank = match tie_policy {
                TiePolicy::StandardCompetition => Decimal::from(start + 1),
                TiePolicy::Dense => Decimal::from(dense_rank),
                TiePolicy::Fractional => {
                    (Decimal::from(start + 1) + Decimal::from(end)) / Decimal::from(2)
                }
            };
            results.extend(sorted[start..end].iter().map(|(id, _)| (*id, rank)));
            start = end;
        }

        results
    }

    pub fn compute_rankings_legacy<T: Copy + Eq + std::hash::Hash>(
        items: &[(T, Decimal)],
        tie_policy: TiePolicy,
    ) -> Result<Vec<(T, u32)>, DomainError> {
        Self::compute_rankings(items, tie_policy)
            .into_iter()
            .map(|(id, rank)| {
                rank.to_u32()
                    .map(|integer_rank| (id, integer_rank))
                    .ok_or_else(|| {
                        DomainError::Validation(
                            "Fractional ranks require the typed decimal result contract".into(),
                        )
                    })
            })
            .collect()
    }

    /// Computes percentile rank (0.00–100.00) strictly separate from numeric rank.
    /// Percentile = ((count of students with strictly lower score + 0.5 * count tied) / N) * 100.
    /// For N == 1, returns 100.00.
    pub fn compute_percentile_ranks<T: Copy + Eq + std::hash::Hash>(
        items: &[(T, Decimal)],
        policy: &AcademicPolicy,
    ) -> Vec<(T, Decimal)> {
        let n = items.len();
        if n == 0 {
            return Vec::new();
        }
        if n == 1 {
            return vec![(
                items[0].0,
                apply_rounding(
                    Decimal::from(100),
                    policy.rounding_mode,
                    policy.decimal_places,
                ),
            )];
        }
        let n_dec = Decimal::from(n);
        let half = Decimal::new(5, 1);
        let hundred = Decimal::from(100);
        items
            .iter()
            .map(|(id, score)| {
                let below = items.iter().filter(|(_, other)| other < score).count();
                let equal = items.iter().filter(|(_, other)| other == score).count();
                let raw = ((Decimal::from(below) + half * Decimal::from(equal)) / n_dec) * hundred;
                let rounded = apply_rounding(raw, policy.rounding_mode, policy.decimal_places);
                (*id, rounded)
            })
            .collect()
    }

    /// Evaluates overall student academic status based on subject failures, resit policy,
    /// deprivation, and overall percentage.
    /// Returns `(AcademicStatus, failed_subjects_count, is_resit_eligible)`.
    pub fn evaluate_overall_student_status(
        subject_statuses: &[(uuid::Uuid, &str, AcademicStatus)],
        overall_percentage: Decimal,
        policy: &AcademicPolicy,
    ) -> (AcademicStatus, usize, bool) {
        if subject_statuses.is_empty() {
            return (AcademicStatus::Incomplete, 0, false);
        }

        let any_deprived = subject_statuses.iter().any(|(id, code, st)| {
            *st == AcademicStatus::Deprived && policy.subject_affects_promotion(*id, code)
        });
        if any_deprived {
            let failed = subject_statuses
                .iter()
                .filter(|(id, code, st)| {
                    matches!(st, AcademicStatus::Failed | AcademicStatus::Deprived)
                        && policy.subject_affects_promotion(*id, code)
                })
                .count();
            return (AcademicStatus::Deprived, failed, false);
        }

        let any_incomplete = subject_statuses.iter().any(|(id, code, st)| {
            *st == AcademicStatus::Incomplete && policy.subject_affects_promotion(*id, code)
        });

        let promotion_subjects_count = subject_statuses
            .iter()
            .filter(|(id, code, _)| policy.subject_affects_promotion(*id, code))
            .count();

        let absent_count = subject_statuses
            .iter()
            .filter(|(id, code, st)| {
                *st == AcademicStatus::Absent && policy.subject_affects_promotion(*id, code)
            })
            .count();

        let failed_count = subject_statuses
            .iter()
            .filter(|(id, code, st)| {
                matches!(*st, AcademicStatus::Failed | AcademicStatus::Absent)
                    && policy.subject_affects_promotion(*id, code)
            })
            .count();

        if promotion_subjects_count > 0 && absent_count == promotion_subjects_count {
            return (AcademicStatus::Absent, absent_count, policy.resit_enabled);
        }

        if any_incomplete {
            return (AcademicStatus::Incomplete, failed_count, false);
        }

        if failed_count == 0 {
            if overall_percentage >= policy.honors_threshold_percentage {
                (AcademicStatus::PassedWithHonors, 0, false)
            } else if overall_percentage >= policy.passing_threshold_percentage {
                (AcademicStatus::Passed, 0, false)
            } else if policy.resit_enabled {
                (AcademicStatus::ResitEligible, 0, true)
            } else {
                (AcademicStatus::Failed, 0, false)
            }
        } else if policy.max_failed_subjects_for_conditional_pass > 0
            && failed_count <= policy.max_failed_subjects_for_conditional_pass
            && overall_percentage >= policy.passing_threshold_percentage
        {
            (
                AcademicStatus::ConditionalPass,
                failed_count,
                policy.resit_enabled,
            )
        } else if policy.resit_enabled && failed_count <= policy.max_failed_subjects_for_resit {
            (AcademicStatus::ResitEligible, failed_count, true)
        } else {
            (AcademicStatus::Failed, failed_count, false)
        }
    }

    /// Apply automatic borderline grace marks (درجات الرأفة) to term subject results.
    ///
    /// Prioritizes subjects closest to the passing threshold so limited student grace
    /// budgets rescue as many borderline subjects as possible.
    pub fn apply_grace_marks_to_term_results(
        results: &mut [SubjectTermResult],
        policy: &AcademicPolicy,
    ) {
        let gp = &policy.grace_marks_policy;
        if !gp.enabled || gp.max_grace_per_subject <= Decimal::ZERO || gp.max_subjects_eligible == 0
        {
            return;
        }
        let mut remaining_student_grace = gp.max_total_grace_per_student;
        let mut subjects_helped = 0usize;

        let mut candidates: Vec<(usize, Decimal)> = results
            .iter()
            .enumerate()
            .filter_map(|(idx, r)| {
                if !r.counts_in_total
                    || matches!(
                        r.status,
                        AcademicStatus::Passed
                            | AcademicStatus::PassedWithHonors
                            | AcademicStatus::Deprived
                            | AcademicStatus::Incomplete
                    )
                    || r.term_max <= Decimal::ZERO
                    || r.percentage < gp.min_eligible_percentage
                {
                    return None;
                }
                // Respect mandatory final-exam minimum gates: grace marks cannot rescue
                // a subject that failed the minimum final exam threshold.
                let failed_min_exam = r.term_final_exam.is_some_and(|score| {
                    let abs_fail = policy
                        .minimum_final_exam_score
                        .is_some_and(|min_score| score < min_score);
                    let pct_fail = policy.minimum_final_exam_percentage.is_some_and(|min_pct| {
                        r.term_final_exam_max > Decimal::ZERO
                            && ((score / r.term_final_exam_max) * Decimal::from(100)) < min_pct
                    });
                    abs_fail || pct_fail
                });
                if failed_min_exam {
                    return None;
                }
                let threshold = policy.effective_passing_threshold(r.subject_id, &r.subject_code);
                let target_score = (threshold / Decimal::from(100)) * r.term_max;
                let needed = (target_score - r.term_total).max(Decimal::ZERO);
                if needed > Decimal::ZERO && needed <= gp.max_grace_per_subject {
                    Some((idx, needed))
                } else {
                    None
                }
            })
            .collect();

        candidates.sort_by(|a, b| a.1.cmp(&b.1));

        for (idx, needed) in candidates {
            if subjects_helped >= gp.max_subjects_eligible || remaining_student_grace < needed {
                break;
            }
            let r = &mut results[idx];
            let original = r.term_total;
            let new_total = (original + needed).min(r.term_max);
            let applied = new_total - original;
            if applied <= Decimal::ZERO {
                continue;
            }
            r.original_score = Some(original);
            r.grace_marks_applied = Some(applied);
            r.term_total = apply_rounding(new_total, policy.rounding_mode, policy.decimal_places);
            let raw_pct = (r.term_total / r.term_max) * Decimal::from(100);
            r.percentage = apply_rounding(raw_pct, policy.rounding_mode, policy.decimal_places);
            let threshold = policy.effective_passing_threshold(r.subject_id, &r.subject_code);
            if r.percentage < threshold {
                r.term_total = original;
                r.original_score = None;
                r.grace_marks_applied = None;
                let orig_pct = (original / r.term_max) * Decimal::from(100);
                r.percentage =
                    apply_rounding(orig_pct, policy.rounding_mode, policy.decimal_places);
                continue;
            }
            r.letter_grade = Some(
                policy
                    .evaluate_subject_percentage(r.subject_id, &r.subject_code, r.percentage, false)
                    .letter_grade,
            );
            r.status = AcademicStatus::Passed;
            if let Some(trace) = r.trace.as_mut() {
                trace.steps.push(CalculationTraceStep {
                    label: "Automatic grace marks applied".into(),
                    label_ar: Some("إضافة درجات رأفة تلقائية".into()),
                    formula: format!("{original} + {applied} = {}", r.term_total),
                    raw_value: new_total,
                    rounded_value: r.term_total,
                    weight: None,
                    max_value: Some(r.term_max),
                });
            }
            remaining_student_grace -= applied;
            subjects_helped += 1;
        }
    }

    /// Apply automatic borderline grace marks (درجات الرأفة) to annual subject results.
    pub fn apply_grace_marks_to_annual_results(
        results: &mut [SubjectAnnualResult],
        policy: &AcademicPolicy,
    ) {
        let gp = &policy.grace_marks_policy;
        if !gp.enabled || gp.max_grace_per_subject <= Decimal::ZERO || gp.max_subjects_eligible == 0
        {
            return;
        }
        let mut remaining_student_grace = gp.max_total_grace_per_student;
        let mut subjects_helped = 0usize;

        let mut candidates: Vec<(usize, Decimal)> = results
            .iter()
            .enumerate()
            .filter_map(|(idx, r)| {
                if !r.counts_in_total
                    || matches!(
                        r.status,
                        AcademicStatus::Passed
                            | AcademicStatus::PassedWithHonors
                            | AcademicStatus::Deprived
                            | AcademicStatus::Incomplete
                            | AcademicStatus::Absent
                    )
                    || r.annual_max <= Decimal::ZERO
                    || r.percentage < gp.min_eligible_percentage
                {
                    return None;
                }
                let threshold = policy.effective_passing_threshold(r.subject_id, &r.subject_code);
                let target_score = (threshold / Decimal::from(100)) * r.annual_max;
                let needed = (target_score - r.annual_total).max(Decimal::ZERO);
                if needed > Decimal::ZERO && needed <= gp.max_grace_per_subject {
                    Some((idx, needed))
                } else {
                    None
                }
            })
            .collect();

        candidates.sort_by(|a, b| a.1.cmp(&b.1));

        for (idx, needed) in candidates {
            if subjects_helped >= gp.max_subjects_eligible || remaining_student_grace < needed {
                break;
            }
            let r = &mut results[idx];
            let original = r.annual_total;
            let new_total = (original + needed).min(r.annual_max);
            let applied = new_total - original;
            if applied <= Decimal::ZERO {
                continue;
            }
            let rounded_total =
                apply_rounding(new_total, policy.rounding_mode, policy.decimal_places);
            let raw_pct = (rounded_total / r.annual_max) * Decimal::from(100);
            let rounded_pct = apply_rounding(raw_pct, policy.rounding_mode, policy.decimal_places);
            let threshold = policy.effective_passing_threshold(r.subject_id, &r.subject_code);
            if rounded_pct < threshold {
                continue;
            }
            r.original_score = Some(original);
            r.grace_marks_applied = Some(applied);
            r.annual_total = rounded_total;
            r.percentage = rounded_pct;
            r.letter_grade = Some(
                policy
                    .evaluate_subject_percentage(r.subject_id, &r.subject_code, r.percentage, false)
                    .letter_grade,
            );
            r.status = AcademicStatus::Passed;
            if let Some(trace) = r.trace.as_mut() {
                trace.steps.push(CalculationTraceStep {
                    label: "Automatic grace marks applied".into(),
                    label_ar: Some("إضافة درجات رأفة تلقائية".into()),
                    formula: format!("{original} + {applied} = {}", r.annual_total),
                    raw_value: new_total,
                    rounded_value: r.annual_total,
                    weight: None,
                    max_value: Some(r.annual_max),
                });
            }
            remaining_student_grace -= applied;
            subjects_helped += 1;
        }
    }

    /// Cap a passing resit / October round score according to `ResitPolicy::score_cap_percentage`.
    pub fn apply_resit_cap(score: Decimal, max_score: Decimal, policy: &AcademicPolicy) -> Decimal {
        let Some(cap_pct) = policy.resit_policy.score_cap_percentage else {
            return score;
        };
        if max_score <= Decimal::ZERO {
            return score;
        }
        let cap_score = ((cap_pct / Decimal::from(100)) * max_score).min(max_score);
        if score > cap_score {
            apply_rounding(cap_score, policy.rounding_mode, policy.decimal_places)
        } else {
            score
        }
    }

    /// Apply a resit / October supplementary exam score to a subject term result.
    /// When `policy.resit_enabled` is true, normalizes the resit score to `res.term_max`,
    /// applies `ResitPolicy::score_cap_percentage` if the student passes, updates
    /// `term_total`, `percentage`, `letter_grade`, `status`, and marks `is_resit = true`.
    pub fn apply_resit_result_to_term(
        res: &mut SubjectTermResult,
        resit_score: Decimal,
        resit_max: Decimal,
        is_absent_or_deprived: bool,
        policy: &AcademicPolicy,
    ) {
        if !policy.resit_enabled || resit_max <= Decimal::ZERO || res.term_max <= Decimal::ZERO {
            return;
        }
        res.original_score.get_or_insert(res.term_total);
        res.is_resit = true;
        res.grace_marks_applied = None;

        if is_absent_or_deprived {
            res.term_total = Decimal::ZERO;
            res.percentage = Decimal::ZERO;
            res.status = AcademicStatus::Failed;
            res.letter_grade = Some(policy.evaluate_percentage(Decimal::ZERO).letter_grade);
            return;
        }

        let scaled = if resit_max == res.term_max {
            resit_score
        } else {
            (resit_score / resit_max) * res.term_max
        };
        let threshold = policy.effective_passing_threshold(res.subject_id, &res.subject_code);
        let raw_pct = (scaled / res.term_max) * Decimal::from(100);
        let capped = if raw_pct >= threshold {
            Self::apply_resit_cap(scaled, res.term_max, policy)
        } else {
            scaled
        };
        let final_total = apply_rounding(
            capped.min(res.term_max),
            policy.rounding_mode,
            policy.decimal_places,
        );
        let pct = apply_rounding(
            (final_total / res.term_max) * Decimal::from(100),
            policy.rounding_mode,
            policy.decimal_places,
        );
        let eval = policy.evaluate_subject_percentage(res.subject_id, &res.subject_code, pct, false);
        res.term_total = final_total;
        res.percentage = pct;
        res.status = if eval.is_passed {
            AcademicStatus::Passed
        } else {
            AcademicStatus::Failed
        };
        res.letter_grade = Some(eval.letter_grade);
    }

    /// Resolve letter grade using the configurable grade bands from AcademicPolicy.
    /// Falls back to the policy's evaluate_percentage, which already uses grade_bands.
    pub fn resolve_letter_grade(percentage: Decimal, policy: &AcademicPolicy) -> String {
        policy.evaluate_percentage(percentage).letter_grade
    }

    /// Legacy fallback for contexts without a policy reference.
    /// Prefer `resolve_letter_grade(percentage, policy)` when policy is available.
    pub fn resolve_letter_grade_default(percentage: Decimal) -> String {
        Self::resolve_letter_grade(percentage, &AcademicPolicy::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_domain::entities::academic_calculation::{
        CalculationInput, CalculationOutput, GradeBand, OutcomePolicy, RoundingRule,
    };
    use uuid::Uuid;

    fn d(s: &str) -> Decimal {
        Decimal::from_str_exact(s).unwrap()
    }

    fn score_unit(scale: &str) -> CalculationUnit {
        CalculationUnit::Score {
            scale: scale.into(),
        }
    }

    #[test]
    fn typed_plan_calculates_weighted_outputs_with_version_and_units() {
        let unit = score_unit("percentage");
        let plan = CalculationPlan {
            version: 3,
            inputs: vec![
                CalculationInput {
                    name: "coursework".into(),
                    unit: unit.clone(),
                    minimum: Some(d("0")),
                    maximum: Some(d("100")),
                    is_required: true,
                },
                CalculationInput {
                    name: "practical".into(),
                    unit: unit.clone(),
                    minimum: Some(d("0")),
                    maximum: Some(d("100")),
                    is_required: true,
                },
            ],
            outputs: vec![CalculationOutput {
                name: "overall".into(),
                unit,
                expression: AstNode::WeightedSum {
                    items: vec![
                        WeightedItem {
                            node: AstNode::Variable {
                                name: "coursework".into(),
                            },
                            weight: d("0.4"),
                        },
                        WeightedItem {
                            node: AstNode::Variable {
                                name: "practical".into(),
                            },
                            weight: d("0.6"),
                        },
                    ],
                    normalize: true,
                },
                rounding: Some(RoundingRule {
                    mode: RoundingMode::RoundHalfUp,
                    decimal_places: 2,
                }),
            }],
        };
        let values = HashMap::from([
            ("coursework".into(), d("80")),
            ("practical".into(), d("90")),
        ]);

        let result = AcademicCalculationEngine::calculate_plan(&plan, &values).unwrap();
        assert_eq!(result.policy_version, 3);
        assert_eq!(result.outputs[0].value, d("86"));
        assert_eq!(result.outputs[0].unit, score_unit("percentage"));
    }

    #[test]
    fn institutional_profiles_cover_optional_months_credits_and_competencies() {
        let monthly_school = CalculationPlan {
            version: 1,
            inputs: vec![
                CalculationInput {
                    name: "month_1".into(),
                    unit: score_unit("percent"),
                    minimum: Some(d("0")),
                    maximum: Some(d("100")),
                    is_required: true,
                },
                CalculationInput {
                    name: "month_2".into(),
                    unit: score_unit("percent"),
                    minimum: Some(d("0")),
                    maximum: Some(d("100")),
                    is_required: true,
                },
            ],
            outputs: vec![CalculationOutput {
                name: "term".into(),
                unit: score_unit("percent"),
                expression: AstNode::Average {
                    operands: vec![
                        AstNode::Variable {
                            name: "month_1".into(),
                        },
                        AstNode::Variable {
                            name: "month_2".into(),
                        },
                    ],
                },
                rounding: None,
            }],
        };
        let monthly_result = AcademicCalculationEngine::calculate_plan(
            &monthly_school,
            &HashMap::from([("month_1".into(), d("80")), ("month_2".into(), d("90"))]),
        )
        .unwrap();
        assert_eq!(monthly_result.outputs[0].value, d("85"));

        let school_without_months = CalculationPlan {
            version: 1,
            inputs: vec![
                CalculationInput {
                    name: "coursework".into(),
                    unit: score_unit("percent"),
                    minimum: Some(d("0")),
                    maximum: Some(d("100")),
                    is_required: true,
                },
                CalculationInput {
                    name: "exam".into(),
                    unit: score_unit("percent"),
                    minimum: Some(d("0")),
                    maximum: Some(d("100")),
                    is_required: true,
                },
            ],
            outputs: vec![CalculationOutput {
                name: "final".into(),
                unit: score_unit("percent"),
                expression: AstNode::WeightedSum {
                    items: vec![
                        WeightedItem {
                            node: AstNode::Variable {
                                name: "coursework".into(),
                            },
                            weight: d("0.4"),
                        },
                        WeightedItem {
                            node: AstNode::Variable {
                                name: "exam".into(),
                            },
                            weight: d("0.6"),
                        },
                    ],
                    normalize: true,
                },
                rounding: None,
            }],
        };
        let school_result = AcademicCalculationEngine::calculate_plan(
            &school_without_months,
            &HashMap::from([("coursework".into(), d("80")), ("exam".into(), d("90"))]),
        )
        .unwrap();
        assert_eq!(school_result.outputs[0].value, d("86"));

        let university_gpa = AcademicCalculationEngine::calculate_weighted_average(
            &[
                WeightedMeasure {
                    value: d("3.7"),
                    weight: d("4"),
                    included: true,
                },
                WeightedMeasure {
                    value: d("3.3"),
                    weight: d("2"),
                    included: true,
                },
            ],
            None,
        )
        .unwrap();
        assert_eq!(university_gpa, d("3.5666666666666666666666666667"));

        let competency_unit = CalculationUnit::Custom {
            scale: "competency-level".into(),
        };
        let institute = CalculationPlan {
            version: 1,
            inputs: vec![
                CalculationInput {
                    name: "practical".into(),
                    unit: score_unit("practical-rubric"),
                    minimum: Some(d("1")),
                    maximum: Some(d("5")),
                    is_required: true,
                },
                CalculationInput {
                    name: "competency".into(),
                    unit: competency_unit.clone(),
                    minimum: Some(d("1")),
                    maximum: Some(d("4")),
                    is_required: true,
                },
            ],
            outputs: vec![
                CalculationOutput {
                    name: "practical-result".into(),
                    unit: score_unit("practical-rubric"),
                    expression: AstNode::Variable {
                        name: "practical".into(),
                    },
                    rounding: None,
                },
                CalculationOutput {
                    name: "competency-result".into(),
                    unit: competency_unit,
                    expression: AstNode::Variable {
                        name: "competency".into(),
                    },
                    rounding: None,
                },
            ],
        };
        let institute_result = AcademicCalculationEngine::calculate_plan(
            &institute,
            &HashMap::from([
                ("practical".into(), d("4.5")),
                ("competency".into(), d("3")),
            ]),
        )
        .unwrap();
        assert_eq!(institute_result.outputs[0].value, d("4.5"));
        assert_eq!(
            institute_result.outputs[1].unit,
            CalculationUnit::Custom {
                scale: "competency-level".into(),
            }
        );
        assert_eq!(institute_result.outputs[1].value, d("3"));
    }

    #[test]
    fn typed_plan_requires_explicit_scale_conversion() {
        let source_unit = score_unit("out_of_20");
        let target_unit = score_unit("percentage");
        let plan = CalculationPlan {
            version: 1,
            inputs: vec![CalculationInput {
                name: "exam".into(),
                unit: source_unit.clone(),
                minimum: Some(d("0")),
                maximum: Some(d("20")),
                is_required: true,
            }],
            outputs: vec![CalculationOutput {
                name: "converted".into(),
                unit: target_unit.clone(),
                expression: AstNode::Convert {
                    value: Box::new(AstNode::Variable {
                        name: "exam".into(),
                    }),
                    from: source_unit,
                    to: target_unit,
                    factor: d("5"),
                    offset: Decimal::ZERO,
                },
                rounding: None,
            }],
        };
        let values = HashMap::from([("exam".into(), d("17"))]);

        let result = AcademicCalculationEngine::calculate_plan(&plan, &values).unwrap();
        assert_eq!(result.outputs[0].value, d("85"));
    }

    #[test]
    fn typed_plan_rejects_incompatible_units_unknown_references_and_bad_inputs() {
        let percent = score_unit("percentage");
        let points = score_unit("points");
        let mut plan = CalculationPlan {
            version: 1,
            inputs: vec![
                CalculationInput {
                    name: "left".into(),
                    unit: percent.clone(),
                    minimum: Some(d("0")),
                    maximum: Some(d("100")),
                    is_required: true,
                },
                CalculationInput {
                    name: "right".into(),
                    unit: points,
                    minimum: Some(d("0")),
                    maximum: Some(d("100")),
                    is_required: true,
                },
            ],
            outputs: vec![CalculationOutput {
                name: "sum".into(),
                unit: percent,
                expression: AstNode::Add {
                    operands: vec![
                        AstNode::Variable {
                            name: "left".into(),
                        },
                        AstNode::Variable {
                            name: "right".into(),
                        },
                    ],
                    left: None,
                    right: None,
                },
                rounding: None,
            }],
        };
        assert!(AcademicCalculationEngine::validate_plan(&plan).is_err());

        plan.outputs[0].expression = AstNode::Variable {
            name: "missing".into(),
        };
        assert!(AcademicCalculationEngine::validate_plan(&plan).is_err());

        plan.outputs[0].expression = AstNode::Variable {
            name: "left".into(),
        };
        let values = HashMap::from([("left".into(), d("101")), ("right".into(), d("50"))]);
        assert!(AcademicCalculationEngine::calculate_plan(&plan, &values).is_err());
    }

    #[test]
    fn typed_plan_reports_division_by_zero() {
        let score = score_unit("points");
        let plan = CalculationPlan {
            version: 1,
            inputs: vec![
                CalculationInput {
                    name: "score".into(),
                    unit: score.clone(),
                    minimum: None,
                    maximum: None,
                    is_required: true,
                },
                CalculationInput {
                    name: "divisor".into(),
                    unit: CalculationUnit::Dimensionless,
                    minimum: None,
                    maximum: None,
                    is_required: true,
                },
            ],
            outputs: vec![CalculationOutput {
                name: "result".into(),
                unit: score,
                expression: AstNode::Divide {
                    left: Box::new(AstNode::Variable {
                        name: "score".into(),
                    }),
                    right: Box::new(AstNode::Variable {
                        name: "divisor".into(),
                    }),
                },
                rounding: None,
            }],
        };
        let values = HashMap::from([("score".into(), d("10")), ("divisor".into(), Decimal::ZERO)]);

        assert!(AcademicCalculationEngine::calculate_plan(&plan, &values).is_err());
    }

    /// Helper to create a standard school monthly breakdown.
    fn school_breakdown(hw: &str, oral: &str, att: &str, written: &str) -> PeriodComponentScores {
        let mut b = PeriodComponentScores {
            components: vec![
                ComponentScore {
                    code: "HW".into(),
                    name: "Homework".into(),
                    name_ar: None,
                    score: d(hw),
                    max_score: d("20"),
                },
                ComponentScore {
                    code: "ORAL".into(),
                    name: "Oral".into(),
                    name_ar: None,
                    score: d(oral),
                    max_score: d("20"),
                },
                ComponentScore {
                    code: "ATT".into(),
                    name: "Attendance".into(),
                    name_ar: None,
                    score: d(att),
                    max_score: d("20"),
                },
                ComponentScore {
                    code: "EXAM_M".into(),
                    name: "Written".into(),
                    name_ar: None,
                    score: d(written),
                    max_score: d("40"),
                },
            ],
            total: Decimal::ZERO,
            total_max: d("100"),
        };
        b.compute_total();
        b
    }

    /// Helper to wrap a breakdown into a PeriodAssessmentResult.
    fn month_result(
        code: &str,
        name: &str,
        breakdown: PeriodComponentScores,
    ) -> PeriodAssessmentResult {
        PeriodAssessmentResult {
            period_id: Uuid::new_v4(),
            period_code: code.into(),
            period_name: name.into(),
            period_name_ar: None,
            breakdown,
        }
    }

    #[test]
    fn test_monthly_assessment_calculation() {
        let policy = AcademicPolicy::default();
        let breakdown = school_breakdown("18", "17", "19", "35");

        let total =
            AcademicCalculationEngine::calculate_monthly_total(&breakdown, &policy).unwrap();
        assert_eq!(total, d("89.00"));
    }

    #[test]
    fn test_school_term_normalized_calculation_exact_prompt_example() {
        let policy = AcademicPolicy {
            rounding_mode: RoundingMode::RoundHalfUp,
            decimal_places: 2,
            ..Default::default()
        };

        // Month 1 = 82 (20+20+20+22)
        let m1 = month_result("M1", "Month 1", school_breakdown("20", "20", "20", "22"));
        // Month 2 = 91 (20+20+20+31)
        let m2 = month_result("M2", "Month 2", school_breakdown("20", "20", "20", "31"));
        // Month 3 = 87 (20+20+20+27)
        let m3 = month_result("M3", "Month 3", school_breakdown("20", "20", "20", "27"));

        let final_exam = Some(d("24")); // 24 / 30

        let result = AcademicCalculationEngine::calculate_subject_term_result(
            Uuid::new_v4(),
            "MATH101".into(),
            "Mathematics".into(),
            Some("الرياضيات".into()),
            d("3"),
            vec![m1, m2, m3],
            final_exam,
            &policy,
        )
        .unwrap();

        // Monthly average: (82 + 91 + 87) / 3 = 86.6666... -> rounded to 86.67
        assert_eq!(result.monthly_average, d("86.67"));
        // Normalized contribution: 86.6666... / 100 * 20 = 17.3333... -> rounded to 17.33
        assert_eq!(result.monthly_contribution, d("17.33"));
        // Term total: 17.3333... + 24 = 41.3333... -> rounded to 41.33 / 50
        assert_eq!(result.term_total, d("41.33"));
        assert_eq!(result.term_max, d("50"));
        // Percentage: 41.333... / 50 * 100 = 82.67%
        assert_eq!(result.percentage, d("82.67"));
        assert_eq!(result.status, AcademicStatus::Passed);
        assert_eq!(result.letter_grade, Some("B".to_string()));
    }

    #[test]
    fn test_annual_aggregation() {
        let policy = AcademicPolicy::default();

        let mut t1 = AcademicCalculationEngine::calculate_subject_term_result(
            Uuid::new_v4(),
            "MATH101".into(),
            "Mathematics".into(),
            None,
            d("3"),
            vec![],
            Some(d("25")),
            &policy,
        )
        .unwrap();
        t1.term_total = d("41.33");

        let mut t2 = t1.clone();
        t2.term_total = d("45.00");

        let annual = AcademicCalculationEngine::calculate_subject_annual_result(
            t1.subject_id,
            t1.subject_code.clone(),
            t1.subject_name.clone(),
            None,
            d("3"),
            Some(t1),
            Some(t2),
            &policy,
        )
        .unwrap();

        assert_eq!(annual.annual_total, d("86.33"));
        assert_eq!(annual.percentage, d("86.33"));
        assert_eq!(annual.status, AcademicStatus::PassedWithHonors);
        assert_eq!(annual.letter_grade, Some("B".to_string()));
    }

    #[test]
    fn annual_result_stays_incomplete_when_a_required_term_is_missing() {
        let policy = AcademicPolicy::default();
        let term = AcademicCalculationEngine::calculate_subject_term_result(
            Uuid::new_v4(),
            "MATH".into(),
            "Mathematics".into(),
            None,
            Decimal::ONE,
            vec![],
            Some(d("25")),
            &policy,
        )
        .unwrap();
        let annual = AcademicCalculationEngine::calculate_subject_annual_result(
            term.subject_id,
            term.subject_code.clone(),
            term.subject_name.clone(),
            None,
            Decimal::ONE,
            Some(term),
            None,
            &policy,
        )
        .unwrap();
        assert_eq!(annual.status, AcademicStatus::Incomplete);
        assert!(annual.letter_grade.is_none());
    }

    #[test]
    fn test_rankings_standard_competition_and_dense() {
        let scores = vec![
            ("StudentA", d("95")),
            ("StudentB", d("90")),
            ("StudentC", d("90")),
            ("StudentD", d("85")),
        ];

        let std_rank =
            AcademicCalculationEngine::compute_rankings(&scores, TiePolicy::StandardCompetition);
        assert_eq!(
            std_rank,
            vec![
                ("StudentA", d("1")),
                ("StudentB", d("2")),
                ("StudentC", d("2")),
                ("StudentD", d("4")),
            ]
        );

        let dense_rank = AcademicCalculationEngine::compute_rankings(&scores, TiePolicy::Dense);
        assert_eq!(
            dense_rank,
            vec![
                ("StudentA", d("1")),
                ("StudentB", d("2")),
                ("StudentC", d("2")),
                ("StudentD", d("3")),
            ]
        );

        let fractional_rank =
            AcademicCalculationEngine::compute_rankings(&scores, TiePolicy::Fractional);
        assert_eq!(
            fractional_rank,
            vec![
                ("StudentA", d("1")),
                ("StudentB", d("2.5")),
                ("StudentC", d("2.5")),
                ("StudentD", d("4")),
            ]
        );
    }

    #[test]
    fn rounding_is_applied_after_aggregation_and_respects_midpoint_policy() {
        let unit = score_unit("percentage");
        let plan = CalculationPlan {
            version: 1,
            inputs: vec![
                CalculationInput {
                    name: "first".into(),
                    unit: unit.clone(),
                    minimum: None,
                    maximum: None,
                    is_required: true,
                },
                CalculationInput {
                    name: "second".into(),
                    unit: unit.clone(),
                    minimum: None,
                    maximum: None,
                    is_required: true,
                },
            ],
            outputs: vec![CalculationOutput {
                name: "average".into(),
                unit,
                expression: AstNode::Average {
                    operands: vec![
                        AstNode::Variable {
                            name: "first".into(),
                        },
                        AstNode::Variable {
                            name: "second".into(),
                        },
                    ],
                },
                rounding: Some(RoundingRule {
                    mode: RoundingMode::RoundHalfUp,
                    decimal_places: 2,
                }),
            }],
        };
        let values = HashMap::from([("first".into(), d("1.004")), ("second".into(), d("1.005"))]);
        let result = AcademicCalculationEngine::calculate_plan(&plan, &values).unwrap();
        assert_eq!(result.outputs[0].value, d("1.00"));
        assert_eq!(
            apply_rounding(d("86.665"), RoundingMode::RoundHalfUp, 2),
            d("86.67")
        );
        assert_eq!(
            apply_rounding(d("1.231"), RoundingMode::RoundUp, 2),
            d("1.24")
        );
        assert_eq!(
            apply_rounding(d("1.239"), RoundingMode::RoundDown, 2),
            d("1.23")
        );
        assert_eq!(
            apply_rounding(d("1.239"), RoundingMode::Truncate, 2),
            d("1.23")
        );
    }

    #[test]
    fn pass_grade_and_honors_rules_are_institution_defined() {
        let unit = score_unit("institutional_points");
        let policy = OutcomePolicy {
            unit: unit.clone(),
            pass_at_or_above: Some(d("42")),
            honors_at_or_above: Some(d("88")),
            grade_bands: vec![
                GradeBand {
                    code: "P".into(),
                    label: "Pass".into(),
                    label_ar: None,
                    minimum_score: d("42"),
                },
                GradeBand {
                    code: "M".into(),
                    label: "Merit".into(),
                    label_ar: None,
                    minimum_score: d("70"),
                },
                GradeBand {
                    code: "D".into(),
                    label: "Distinction".into(),
                    label_ar: None,
                    minimum_score: d("88"),
                },
            ],
        };

        let outcome = AcademicCalculationEngine::evaluate_outcome(d("88"), &unit, &policy).unwrap();
        assert_eq!(outcome.is_passed, Some(true));
        assert_eq!(outcome.is_honors, Some(true));
        assert_eq!(outcome.grade_code.as_deref(), Some("D"));
        let failed =
            AcademicCalculationEngine::evaluate_outcome(d("41.99"), &unit, &policy).unwrap();
        assert_eq!(failed.is_passed, Some(false));
        assert_eq!(failed.grade_code, None);
        let passing_boundary =
            AcademicCalculationEngine::evaluate_outcome(d("42"), &unit, &policy).unwrap();
        assert_eq!(passing_boundary.is_passed, Some(true));
        assert_eq!(passing_boundary.grade_code.as_deref(), Some("P"));
    }

    #[test]
    fn credit_weighted_average_obeys_inclusion_and_rounding() {
        let measures = [
            WeightedMeasure {
                value: d("3.7"),
                weight: d("4"),
                included: true,
            },
            WeightedMeasure {
                value: d("2.8"),
                weight: d("2"),
                included: true,
            },
            WeightedMeasure {
                value: d("0"),
                weight: d("3"),
                included: false,
            },
        ];
        let average = AcademicCalculationEngine::calculate_weighted_average(
            &measures,
            Some(RoundingRule {
                mode: RoundingMode::RoundHalfUp,
                decimal_places: 3,
            }),
        )
        .unwrap();
        assert_eq!(average, d("3.4"));
        assert!(
            AcademicCalculationEngine::calculate_weighted_average(
                &[WeightedMeasure {
                    value: d("4"),
                    weight: Decimal::ZERO,
                    included: true,
                }],
                None,
            )
            .is_err()
        );
    }

    // ═══════════════════════════════════════════════════════════
    // Certificate calculation tests
    // ═══════════════════════════════════════════════════════════

    #[test]
    fn test_cumulative_score_resolution_thanawiya_example() {
        // Worked example from MoE: avg of 80/100 across 3 years → 16/20
        let policy = AcademicPolicy {
            rounding_mode: RoundingMode::RoundHalfUp,
            decimal_places: 2,
            ..Default::default()
        };
        let prior_scores = vec![d("80"), d("85"), d("75")]; // avg = 80
        let result = AcademicCalculationEngine::resolve_cumulative_score(
            &prior_scores,
            d("20"),  // cumulative_max
            d("100"), // annual_max
            &policy,
        );
        assert_eq!(result, Some(d("16.00")));
    }

    #[test]
    fn test_cumulative_score_empty_returns_none() {
        let policy = AcademicPolicy::default();
        let result =
            AcademicCalculationEngine::resolve_cumulative_score(&[], d("20"), d("100"), &policy);
        assert_eq!(result, None);
    }

    #[test]
    fn test_certificate_result_thanawiya_passed() {
        let policy = AcademicPolicy {
            rounding_mode: RoundingMode::RoundHalfUp,
            decimal_places: 2,
            certificate_exam_max_score: d("80"),
            certificate_cumulative_max_score: d("20"),
            ..Default::default()
        };
        let result = AcademicCalculationEngine::calculate_certificate_result(
            Uuid::new_v4(),
            "MATH".into(),
            "Mathematics".into(),
            Some("الرياضيات".into()),
            d("1"),
            Some(d("75")), // exam: 75/80
            Some(d("16")), // cumulative: 16/20
            &policy,
        )
        .unwrap();

        assert_eq!(result.term_total, d("91")); // 75 + 16 = 91
        assert_eq!(result.term_max, d("100")); // 80 + 20
        assert_eq!(result.percentage, d("91.00"));
        assert_eq!(result.status, AcademicStatus::PassedWithHonors);
    }

    #[test]
    fn test_certificate_result_failed() {
        let policy = AcademicPolicy {
            rounding_mode: RoundingMode::RoundHalfUp,
            decimal_places: 2,
            certificate_exam_max_score: d("80"),
            certificate_cumulative_max_score: d("20"),
            ..Default::default()
        };
        let result = AcademicCalculationEngine::calculate_certificate_result(
            Uuid::new_v4(),
            "PHYS".into(),
            "Physics".into(),
            None,
            d("1"),
            Some(d("30")), // exam: 30/80
            Some(d("10")), // cumulative: 10/20
            &policy,
        )
        .unwrap();

        assert_eq!(result.term_total, d("40")); // 30 + 10
        assert_eq!(result.percentage, d("40.00"));
        assert_eq!(result.status, AcademicStatus::Failed);
    }

    #[test]
    fn test_certificate_result_incomplete_without_exam() {
        let policy = AcademicPolicy::default();
        let result = AcademicCalculationEngine::calculate_certificate_result(
            Uuid::new_v4(),
            "ARAB".into(),
            "Arabic".into(),
            None,
            d("1"),
            None, // no exam score
            Some(d("15")),
            &policy,
        )
        .unwrap();

        assert_eq!(result.status, AcademicStatus::Incomplete);
    }

    #[test]
    fn term_without_final_exam_has_no_final_letter_grade() {
        let result = AcademicCalculationEngine::calculate_subject_term_result_with_exam_max(
            Uuid::new_v4(),
            "MATH".into(),
            "Mathematics".into(),
            None,
            Decimal::ONE,
            vec![],
            None,
            None,
            &AcademicPolicy::default(),
        )
        .unwrap();

        assert_eq!(result.status, AcademicStatus::Incomplete);
        assert!(result.letter_grade.is_none());
    }

    #[test]
    fn no_premature_intermediate_rounding_preserves_exact_term_and_annual_totals() {
        use orbis_domain::entities::entity_profile::EntityProfile;
        // 3 months: 83, 83, 84 -> exact avg = 250/3 = 83.333333...
        // coursework weight = 20 -> exact contribution = (250/3)/100 * 20 = 50/3 = 16.666666...
        // term exam = 25 -> exact term total = 41.666666...
        // Two identical terms -> exact annual = 83.333333... -> rounded 83.33 (NOT 83.34 from premature 41.67 + 41.67!)
        let mut policy = EntityProfile::school_default().to_academic_policy(Uuid::new_v4());
        policy.round_intermediate_results = false;
        policy.decimal_places = 2;

        let make_month = |code: &str, total: Decimal| PeriodAssessmentResult {
            period_id: Uuid::new_v4(),
            period_code: code.into(),
            period_name: code.into(),
            period_name_ar: None,
            breakdown: PeriodComponentScores {
                components: vec![ComponentScore {
                    code: "total".into(),
                    name: "Total".into(),
                    name_ar: None,
                    score: total,
                    max_score: d("100"),
                }],
                total,
                total_max: d("100"),
            },
        };

        let subj_id = Uuid::new_v4();
        let t1 = AcademicCalculationEngine::calculate_subject_term_result(
            subj_id,
            "MATH".into(),
            "Math".into(),
            Some("الرياضيات".into()),
            d("1"),
            vec![
                make_month("M1", d("83")),
                make_month("M2", d("83")),
                make_month("M3", d("84")),
            ],
            Some(d("25")),
            &policy,
        )
        .unwrap();

        assert_eq!(t1.term_total, d("41.67"));
        assert!(t1.trace.is_some());
        let trace = t1.trace.as_ref().unwrap();
        assert!(!trace.round_intermediate_results);
        assert!(trace.steps.len() >= 5);

        let annual = AcademicCalculationEngine::calculate_subject_annual_result(
            subj_id,
            "MATH".into(),
            "Math".into(),
            Some("الرياضيات".into()),
            d("1"),
            Some(t1.clone()),
            Some(t1),
            &policy,
        )
        .unwrap();

        // Without premature rounding: 41.6666... + 41.6666... = 83.3333... -> 83.33
        assert_eq!(annual.annual_total, d("83.33"));
        assert_eq!(annual.percentage, d("83.33"));
        assert_eq!(annual.term_results.len(), 2);
    }

    #[test]
    fn multi_term_trimester_custom_weights_calculate_accurately() {
        use orbis_domain::entities::entity_profile::{EntityProfile, TermWeightConfig};
        let mut profile = EntityProfile::school_default();
        profile.grading.term_max_score = d("100");
        profile.grading.coursework_max_score = d("40");
        profile.grading.exam_max_score = d("60");
        profile.grading.annual_max_score = d("100");
        let policy = profile.to_academic_policy(Uuid::new_v4());

        let make_term = |score: Decimal| SubjectTermResult {
            subject_id: Uuid::new_v4(),
            subject_code: "SCI".into(),
            subject_name: "Science".into(),
            subject_name_ar: None,
            credit_hours: d("1"),
            monthly_results: vec![],
            monthly_average: d("0"),
            monthly_contribution: d("0"),
            monthly_contribution_max: d("40"),
            term_final_exam: Some(score),
            term_final_exam_max: d("60"),
            term_total: score,
            term_max: d("100"),
            percentage: score,
            letter_grade: None,
            status: AcademicStatus::Passed,
            counts_in_total: true,
            counts_in_gpa: true,
            original_score: None,
            grace_marks_applied: None,
            is_resit: false,
            trace: None,
        };

        let annual = AcademicCalculationEngine::calculate_subject_annual_result_multi_term(
            Uuid::new_v4(),
            "SCI".into(),
            "Science".into(),
            None,
            d("1"),
            vec![
                (
                    None,
                    TermWeightConfig {
                        code: "T1".into(),
                        name: "Trimester 1".into(),
                        name_ar: "الفصل 1".into(),
                        weight: d("30"),
                        is_optional: false,
                    },
                    Some(make_term(d("80"))),
                ),
                (
                    None,
                    TermWeightConfig {
                        code: "T2".into(),
                        name: "Trimester 2".into(),
                        name_ar: "الفصل 2".into(),
                        weight: d("30"),
                        is_optional: false,
                    },
                    Some(make_term(d("90"))),
                ),
                (
                    None,
                    TermWeightConfig {
                        code: "T3".into(),
                        name: "Trimester 3".into(),
                        name_ar: "الفصل 3".into(),
                        weight: d("40"),
                        is_optional: false,
                    },
                    Some(make_term(d("100"))),
                ),
            ],
            &policy,
        )
        .unwrap();

        // 0.3*80 + 0.3*90 + 0.4*100 = 24 + 27 + 40 = 91
        assert_eq!(annual.annual_total, d("91.00"));
        assert_eq!(annual.percentage, d("91.00"));
        assert_eq!(annual.term_results.len(), 3);
        assert_eq!(annual.status, AcademicStatus::PassedWithHonors);
    }

    #[test]
    fn numeric_rank_and_percentile_rank_are_strictly_separate() {
        let policy = AcademicPolicy::default();
        let s1 = Uuid::new_v4();
        let s2 = Uuid::new_v4();
        let s3 = Uuid::new_v4();
        let s4 = Uuid::new_v4();
        let items = vec![(s1, d("95")), (s2, d("85")), (s3, d("85")), (s4, d("70"))];

        let numeric =
            AcademicCalculationEngine::compute_rankings(&items, TiePolicy::StandardCompetition);
        let pcts = AcademicCalculationEngine::compute_percentile_ranks(&items, &policy);

        let num_map: HashMap<Uuid, Decimal> = numeric.into_iter().collect();
        let pct_map: HashMap<Uuid, Decimal> = pcts.into_iter().collect();

        assert_eq!(num_map[&s1], d("1"));
        assert_eq!(num_map[&s2], d("2"));
        assert_eq!(num_map[&s3], d("2"));
        assert_eq!(num_map[&s4], d("4"));

        // Percentiles: s1=(3+0.5)/4*100=87.50, s2=s3=(1+1)/4*100=50.00, s4=(0+0.5)/4*100=12.50
        assert_eq!(pct_map[&s1], d("87.50"));
        assert_eq!(pct_map[&s2], d("50.00"));
        assert_eq!(pct_map[&s3], d("50.00"));
        assert_eq!(pct_map[&s4], d("12.50"));
    }

    #[test]
    fn resit_deprivation_and_non_counted_subject_overrides_work() {
        use orbis_domain::entities::entity_profile::{EntityProfile, SubjectPolicyOverride};
        let pe_id = Uuid::new_v4();
        let math_id = Uuid::new_v4();
        let sci_id = Uuid::new_v4();

        let mut profile = EntityProfile::school_default();
        profile.policy.max_failed_subjects_for_conditional_pass = 1;
        profile.policy.resit_enabled = true;
        profile.policy.max_failed_subjects_for_resit = 2;
        profile
            .policy
            .subject_overrides
            .push(SubjectPolicyOverride {
                subject_id: Some(pe_id),
                subject_code: Some("PE".into()),
                org_unit_id: None,
                passing_threshold_percentage: None,
                minimum_final_exam_percentage: None,
                counts_in_total: false,
                counts_in_gpa: false,
                affects_promotion: false,
            });
        let policy = profile.to_academic_policy(Uuid::new_v4());

        // Failing PE (affects_promotion = false) does not fail the student!
        let (st1, failed1, resit1) = AcademicCalculationEngine::evaluate_overall_student_status(
            &[
                (math_id, "MATH", AcademicStatus::Passed),
                (sci_id, "SCI", AcademicStatus::Passed),
                (pe_id, "PE", AcademicStatus::Failed),
            ],
            d("82"),
            &policy,
        );
        assert_eq!(st1, AcademicStatus::Passed);
        assert_eq!(failed1, 0);
        assert!(!resit1);

        // Failing 2 core subjects (> conditional_pass=1, <= resit=2) -> ResitEligible
        let (st2, failed2, resit2) = AcademicCalculationEngine::evaluate_overall_student_status(
            &[
                (math_id, "MATH", AcademicStatus::Failed),
                (sci_id, "SCI", AcademicStatus::Failed),
            ],
            d("48"),
            &policy,
        );
        assert_eq!(st2, AcademicStatus::ResitEligible);
        assert_eq!(failed2, 2);
        assert!(resit2);

        // Deprived in a core subject -> Deprived (not resit eligible)
        let (st3, _, resit3) = AcademicCalculationEngine::evaluate_overall_student_status(
            &[
                (math_id, "MATH", AcademicStatus::Deprived),
                (sci_id, "SCI", AcademicStatus::Passed),
            ],
            d("60"),
            &policy,
        );
        assert_eq!(st3, AcademicStatus::Deprived);
        assert!(!resit3);
    }

    #[test]
    fn scale_benchmark_and_multi_tenant_isolation_1000_students() {
        use orbis_domain::entities::entity_profile::EntityProfile;
        use std::time::Instant;

        // 1. Multi-tenant isolation across School, University, and Institute Entity Profiles
        let school_org = Uuid::new_v4();
        let uni_org = Uuid::new_v4();
        let inst_org = Uuid::new_v4();
        let school_policy = EntityProfile::school_default().to_academic_policy(school_org);
        let uni_policy = EntityProfile::university_default().to_academic_policy(uni_org);
        let inst_policy = EntityProfile::institute_default().to_academic_policy(inst_org);

        assert_eq!(school_policy.org_id, school_org);
        assert_eq!(uni_policy.org_id, uni_org);
        assert_eq!(inst_policy.org_id, inst_org);
        assert_ne!(school_policy.term_max_score, uni_policy.term_max_score);
        assert_ne!(
            school_policy.passing_threshold_percentage,
            inst_policy.passing_threshold_percentage
        );

        // 2. Scale benchmark: 1,000 students x 8 subjects x 4 months + term + annual + ranking + percentile
        let started = Instant::now();
        let subject_ids: Vec<Uuid> = (0..8).map(|_| Uuid::new_v4()).collect();
        let mut student_scores: Vec<(Uuid, Decimal)> = Vec::with_capacity(1000);

        for student_idx in 0..1000u32 {
            let sid = Uuid::new_v4();
            let base = Decimal::from(55 + (student_idx % 45));
            let mut total_annual = Decimal::ZERO;
            let mut total_max = Decimal::ZERO;

            for (s_idx, subj_id) in subject_ids.iter().enumerate() {
                let month_val = (base + Decimal::from(s_idx as u32 % 5)).min(d("100"));
                let months: Vec<PeriodAssessmentResult> = (1..=4)
                    .map(|m| PeriodAssessmentResult {
                        period_id: Uuid::new_v4(),
                        period_code: format!("M{m}"),
                        period_name: format!("Month {m}"),
                        period_name_ar: None,
                        breakdown: PeriodComponentScores {
                            components: vec![ComponentScore {
                                code: "total".into(),
                                name: "Total".into(),
                                name_ar: None,
                                score: month_val,
                                max_score: d("100"),
                            }],
                            total: month_val,
                            total_max: d("100"),
                        },
                    })
                    .collect();

                let exam = (Decimal::from(15 + (student_idx % 16))).min(d("30"));
                let t1 = AcademicCalculationEngine::calculate_subject_term_result(
                    *subj_id,
                    format!("S{s_idx}"),
                    format!("Subject {s_idx}"),
                    None,
                    d("1"),
                    months,
                    Some(exam),
                    &school_policy,
                )
                .unwrap();

                let annual = AcademicCalculationEngine::calculate_subject_annual_result(
                    *subj_id,
                    format!("S{s_idx}"),
                    format!("Subject {s_idx}"),
                    None,
                    d("1"),
                    Some(t1.clone()),
                    Some(t1),
                    &school_policy,
                )
                .unwrap();

                total_annual += annual.annual_total;
                total_max += annual.annual_max;
            }
            let overall_pct = (total_annual / total_max) * d("100");
            student_scores.push((sid, overall_pct));
        }

        let ranks =
            AcademicCalculationEngine::compute_rankings(&student_scores, school_policy.tie_policy);
        let pcts =
            AcademicCalculationEngine::compute_percentile_ranks(&student_scores, &school_policy);
        let elapsed = started.elapsed();

        assert_eq!(ranks.len(), 1000);
        assert_eq!(pcts.len(), 1000);
        assert!(
            elapsed.as_secs() < 5,
            "1,000-student cohort calculation took too long: {:?}",
            elapsed
        );
    }

    #[test]
    fn grace_marks_and_resit_cap_respect_policy_limits_and_deprivation() {
        let mut policy = AcademicPolicy::default();
        policy.passing_threshold_percentage = d("50");
        policy.grace_marks_policy = orbis_domain::entities::academic_policy::GraceMarksPolicy {
            enabled: true,
            min_eligible_percentage: d("40"),
            max_grace_per_subject: d("10"),
            max_total_grace_per_student: d("10"),
            max_subjects_eligible: 2,
        };
        policy.resit_policy = orbis_domain::entities::academic_policy::ResitPolicy {
            score_cap_percentage: Some(d("50")),
            allow_carryover: true,
            max_carryover_subjects: 2,
        };

        let make_res =
            |code: &str, total: &str, pct: &str, status: AcademicStatus| SubjectTermResult {
                subject_id: Uuid::new_v4(),
                subject_code: code.into(),
                subject_name: code.into(),
                subject_name_ar: None,
                credit_hours: d("1"),
                monthly_results: vec![],
                monthly_average: d("0"),
                monthly_contribution: d("0"),
                monthly_contribution_max: d("40"),
                term_final_exam: Some(d(total)),
                term_final_exam_max: d("60"),
                term_total: d(total),
                term_max: d("100"),
                percentage: d(pct),
                letter_grade: Some("F".into()),
                status,
                counts_in_total: true,
                counts_in_gpa: true,
                original_score: None,
                grace_marks_applied: None,
                is_resit: false,
                trace: None,
            };

        let mut results = vec![
            make_res("SUB1", "44", "44", AcademicStatus::Failed), // needs 6 -> rescued
            make_res("SUB2", "42", "42", AcademicStatus::Failed), // needs 8 -> exceeds remaining budget (4)
            make_res("SUB3", "48", "48", AcademicStatus::Deprived), // deprived -> never rescued
        ];

        AcademicCalculationEngine::apply_grace_marks_to_term_results(&mut results, &policy);

        assert_eq!(results[0].status, AcademicStatus::Passed);
        assert_eq!(results[0].original_score, Some(d("44")));
        assert_eq!(results[0].grace_marks_applied, Some(d("6")));
        assert_eq!(results[0].term_total, d("50"));

        assert_eq!(results[1].status, AcademicStatus::Failed);
        assert_eq!(results[1].grace_marks_applied, None);

        assert_eq!(results[2].status, AcademicStatus::Deprived);
        assert_eq!(results[2].grace_marks_applied, None);

        // Resit score cap: 85/100 capped to 50/100
        assert_eq!(
            AcademicCalculationEngine::apply_resit_cap(d("85"), d("100"), &policy),
            d("50")
        );
    }

    #[test]
    fn grace_marks_respect_mandatory_exam_gate_and_annual_propagates_deprived() {
        let mut policy = AcademicPolicy::default();
        policy.passing_threshold_percentage = d("50");
        policy.minimum_final_exam_score = Some(d("10"));
        policy.coursework_max_score = d("20");
        policy.exam_max_score = d("30");
        policy.term_max_score = d("50");
        policy.annual_max_score = d("100");
        policy.grace_marks_policy = orbis_domain::entities::academic_policy::GraceMarksPolicy {
            enabled: true,
            min_eligible_percentage: d("40"),
            max_grace_per_subject: d("10"),
            max_total_grace_per_student: d("10"),
            max_subjects_eligible: 2,
        };

        // 1. Total is 23/50 (46%), but exam is 8/30 (< 10 mandatory minimum) -> must NOT get grace
        let mut gated = AcademicCalculationEngine::calculate_subject_term_result_with_exam_max(
            Uuid::new_v4(),
            "MATH".into(),
            "Math".into(),
            None,
            d("1"),
            vec![PeriodAssessmentResult {
                period_id: Uuid::new_v4(),
                period_code: "TERM".into(),
                period_name: "Term 1".into(),
                period_name_ar: None,
                breakdown: PeriodComponentScores {
                    components: vec![ComponentScore {
                        code: "coursework".into(),
                        name: "Coursework".into(),
                        name_ar: None,
                        score: d("15"),
                        max_score: d("20"),
                    }],
                    total: d("15"),
                    total_max: d("20"),
                },
            }],
            Some(d("8")),
            Some(d("30")),
            &policy,
        )
        .unwrap();
        assert_eq!(gated.term_total, d("23"));
        assert_eq!(gated.status, AcademicStatus::Failed);

        let mut slice = vec![gated.clone()];
        AcademicCalculationEngine::apply_grace_marks_to_term_results(&mut slice, &policy);
        assert_eq!(slice[0].status, AcademicStatus::Failed);
        assert_eq!(slice[0].grace_marks_applied, None);

        // 2. Direct coursework 18/20 + exam 27/30 = exact 45/50 (90%)
        let direct = AcademicCalculationEngine::calculate_subject_term_result_with_exam_max(
            Uuid::new_v4(),
            "PHYS".into(),
            "Physics".into(),
            None,
            d("1"),
            vec![PeriodAssessmentResult {
                period_id: Uuid::new_v4(),
                period_code: "TERM".into(),
                period_name: "Term 1".into(),
                period_name_ar: None,
                breakdown: PeriodComponentScores {
                    components: vec![ComponentScore {
                        code: "coursework".into(),
                        name: "Coursework".into(),
                        name_ar: None,
                        score: d("18"),
                        max_score: d("20"),
                    }],
                    total: d("18"),
                    total_max: d("20"),
                },
            }],
            Some(d("27")),
            Some(d("30")),
            &policy,
        )
        .unwrap();
        assert_eq!(direct.monthly_contribution, d("18"));
        assert_eq!(direct.term_total, d("45"));
        assert_eq!(direct.percentage, d("90"));
        assert_eq!(direct.status, AcademicStatus::PassedWithHonors);

        // 3. Deprived in Term 1 must propagate to Annual status = Deprived
        gated.status = AcademicStatus::Deprived;
        let annual = AcademicCalculationEngine::calculate_subject_annual_result(
            gated.subject_id,
            "MATH".into(),
            "Math".into(),
            None,
            d("1"),
            Some(gated),
            Some(direct.clone()),
            &policy,
        )
        .unwrap();
        assert_eq!(annual.status, AcademicStatus::Deprived);

        // 4. Resit exam replaces failed term result and caps passing score per ResitPolicy
        policy.resit_policy.score_cap_percentage = Some(d("65"));
        let mut resit_subject = direct.clone();
        resit_subject.term_total = d("20");
        resit_subject.percentage = d("40");
        resit_subject.status = AcademicStatus::Failed;
        AcademicCalculationEngine::apply_resit_result_to_term(
            &mut resit_subject,
            d("90"),
            d("100"),
            false,
            &policy,
        );
        assert!(resit_subject.is_resit);
        assert_eq!(resit_subject.original_score, Some(d("20")));
        assert_eq!(resit_subject.percentage, d("65"));
        assert_eq!(resit_subject.term_total, d("32.5"));
        assert_eq!(resit_subject.status, AcademicStatus::Passed);
    }
}
