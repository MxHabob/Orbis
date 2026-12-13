use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use orbis_domain::entities::solver::{ExamAssignmentDto, ExamProblem, ExamSolution};

use crate::score::{FastRng, HardSoftScore};

#[derive(Debug, Clone)]
struct IndexedExamSlot {
    id: String,
    date: String,
    day_index: i64,
    period_lower: String,
    is_morning: bool,
}

#[derive(Debug, Clone)]
struct IndexedExamAssignment {
    orig_idx: usize,
    section_idx: usize,
    conflict_group_id: Option<i32>,
    unify_group_idx: Option<usize>,
    is_core: bool,
    student_count: i32,
    pinned: bool,
}

#[derive(Debug, Clone)]
struct IndexedUnavailable {
    date: String,
    period_lower: Option<String>,
    section_idx: Option<usize>,
}

struct IndexedExamProblem {
    slots: Vec<IndexedExamSlot>,
    assignments: Vec<IndexedExamAssignment>,
    unify_groups: Vec<Vec<usize>>,
    unavailable: Vec<IndexedUnavailable>,
    num_sections: usize,
    max_exams_per_day: i32,
    min_days_between_exams: Option<i64>,
    prefer_core_in_morning: bool,
    total_exam_capacity: i32,
}

fn parse_day_index(date_str: &str) -> i64 {
    if let Ok(d) = NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d") {
        // Days since Unix epoch
        let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
        (d - epoch).num_days()
    } else {
        0
    }
}

fn build_indexed_exam(problem: &ExamProblem) -> (IndexedExamProblem, Vec<Option<usize>>) {
    let slots: Vec<IndexedExamSlot> = problem
        .slots
        .iter()
        .map(|s| {
            let period_lower = s.period.trim().to_ascii_lowercase();
            let is_morning = period_lower == "morning" || period_lower == "am";
            IndexedExamSlot {
                id: s.id.clone(),
                date: s.date.clone(),
                day_index: parse_day_index(&s.date),
                period_lower,
                is_morning,
            }
        })
        .collect();

    let slot_id_to_idx: HashMap<&str, usize> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();

    let mut section_map: HashMap<String, usize> = HashMap::new();
    let mut intern_section = |id: &str| -> usize {
        if let Some(&idx) = section_map.get(id) {
            idx
        } else {
            let idx = section_map.len();
            section_map.insert(id.to_string(), idx);
            idx
        }
    };

    let mut unify_map: HashMap<String, usize> = HashMap::new();
    let mut unify_groups: Vec<Vec<usize>> = Vec::new();

    let mut assignments = Vec::with_capacity(problem.assignments.len());
    let mut placements = Vec::with_capacity(problem.assignments.len());

    for (orig_idx, a) in problem.assignments.iter().enumerate() {
        let section_idx = intern_section(&a.section_id);
        let unify_group_idx = a
            .unify_group_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|gid| {
                if let Some(&idx) = unify_map.get(gid) {
                    unify_groups[idx].push(orig_idx);
                    idx
                } else {
                    let idx = unify_groups.len();
                    unify_map.insert(gid.to_string(), idx);
                    unify_groups.push(vec![orig_idx]);
                    idx
                }
            });

        let init_slot = a
            .slot_id
            .as_deref()
            .and_then(|id| slot_id_to_idx.get(id).copied());
        let pinned = a.pinned.unwrap_or(false) && init_slot.is_some();

        assignments.push(IndexedExamAssignment {
            orig_idx,
            section_idx,
            conflict_group_id: a.conflict_group_id,
            unify_group_idx,
            is_core: a.is_core.unwrap_or(false),
            student_count: a.student_count.unwrap_or(0),
            pinned,
        });
        placements.push(init_slot);
    }

    let unavailable = problem
        .unavailable_slots
        .iter()
        .map(|u| IndexedUnavailable {
            date: u.date.clone(),
            period_lower: u
                .period
                .as_deref()
                .map(|p| p.trim().to_ascii_lowercase())
                .filter(|p| !p.is_empty()),
            section_idx: u
                .section_id
                .as_deref()
                .and_then(|s| section_map.get(s).copied()),
        })
        .collect();

    let total_exam_capacity: i32 = problem.rooms.iter().filter_map(|r| r.capacity).sum();

    (
        IndexedExamProblem {
            slots,
            assignments,
            unify_groups,
            unavailable,
            num_sections: section_map.len(),
            max_exams_per_day: problem.max_exams_per_day.max(1),
            min_days_between_exams: problem.min_days_between_exams.map(|v| v as i64),
            prefer_core_in_morning: problem.prefer_core_in_morning,
            total_exam_capacity,
        },
        placements,
    )
}

fn evaluate_exam(prob: &IndexedExamProblem, placements: &[Option<usize>]) -> HardSoftScore {
    let mut hard: i64 = 0;
    let mut soft: i64 = 0;

    let num_slots = prob.slots.len();
    let mut slot_student_totals = vec![0i32; num_slots];
    let mut section_entries: Vec<Vec<(usize, &IndexedExamSlot)>> =
        vec![Vec::new(); prob.num_sections];
    let mut unify_slots: Vec<Vec<usize>> = vec![Vec::new(); prob.unify_groups.len()];
    let mut conflict_group_dates: HashMap<(i32, &str), i32> = HashMap::new();

    for (i, a) in prob.assignments.iter().enumerate() {
        let Some(slot_idx) = placements[i] else {
            continue;
        };
        let slot = &prob.slots[slot_idx];

        slot_student_totals[slot_idx] += a.student_count.max(0);
        section_entries[a.section_idx].push((slot_idx, slot));

        if let Some(ug_idx) = a.unify_group_idx {
            unify_slots[ug_idx].push(slot_idx);
        }

        if let Some(cg) = a.conflict_group_id {
            let entry = conflict_group_dates
                .entry((cg, slot.date.as_str()))
                .or_insert(0);
            *entry += 1;
        }

        // Hard 5: unavailableExamSlot
        for u in &prob.unavailable {
            if u.date == slot.date
                && u.period_lower
                    .as_deref()
                    .map_or(true, |p| p == slot.period_lower)
                && u.section_idx.map_or(true, |s| s == a.section_idx)
            {
                hard -= 1;
                break;
            }
        }

        // Soft 2: preferCoreInMorning
        if prob.prefer_core_in_morning && a.is_core && !slot.is_morning {
            soft -= 4;
        }
    }

    // Hard 2: conflictGroupConflict (pairs in same conflict group on same date)
    for &count in conflict_group_dates.values() {
        if count > 1 {
            let pairs = (count * (count - 1)) / 2;
            hard -= pairs as i64;
        }
    }

    // Hard 3: unifiedGroupSameSlot (pairs in same unify group with different slots)
    for group_slots in &unify_slots {
        for i in 0..group_slots.len() {
            for j in (i + 1)..group_slots.len() {
                if group_slots[i] != group_slots[j] {
                    hard -= 1;
                }
            }
        }
    }

    // Hard 6: parallelExamCapacity
    if prob.total_exam_capacity > 0 {
        for &total in &slot_student_totals {
            if total > prob.total_exam_capacity {
                hard -= (total - prob.total_exam_capacity) as i64;
            }
        }
    }

    // Per-section checks: Hard 1 (classConflict), Hard 4 (maxExamsPerDayPerClass), Soft 1 (examSpacingPerClass)
    for entries in &section_entries {
        if entries.len() < 2 && prob.max_exams_per_day >= 1 {
            continue;
        }
        let mut date_counts: HashMap<&str, i32> = HashMap::new();
        for i in 0..entries.len() {
            let (s_idx1, slot1) = entries[i];
            *date_counts.entry(slot1.date.as_str()).or_insert(0) += 1;

            for &(s_idx2, slot2) in &entries[i + 1..] {
                // Hard 1: classConflict
                if s_idx1 == s_idx2 {
                    hard -= 1;
                }
                // Soft 1: examSpacingPerClass
                if let Some(min_days) = prob.min_days_between_exams {
                    let diff = (slot1.day_index - slot2.day_index).abs();
                    if diff < min_days {
                        soft -= 8 * (min_days - diff);
                    }
                }
            }
        }

        // Hard 4: maxExamsPerDayPerClass
        for &count in date_counts.values() {
            if count > prob.max_exams_per_day {
                hard -= (count - prob.max_exams_per_day) as i64;
            }
        }
    }

    HardSoftScore::new(hard, soft)
}

pub fn solve_exam(
    problem: &ExamProblem,
    cancelled: &Arc<AtomicBool>,
    time_limit: Duration,
) -> ExamSolution {
    let (prob, mut placements) = build_indexed_exam(problem);

    if prob.assignments.is_empty() || prob.slots.is_empty() {
        return ExamSolution {
            job_id: problem.job_id.clone(),
            assignments: problem.assignments.clone(),
            score: Some(HardSoftScore::ZERO.to_string()),
        };
    }

    let start = Instant::now();
    let mut rng = FastRng::new(prob.assignments.len() as u64 ^ 0xA076_1D64_78BD_642F);

    // Phase 1: Greedy Construction Heuristic (unified & constrained assignments first)
    let mut order: Vec<usize> = (0..prob.assignments.len())
        .filter(|&i| !prob.assignments[i].pinned)
        .collect();
    order.sort_by(|&i, &j| {
        let ai = &prob.assignments[i];
        let aj = &prob.assignments[j];
        let wi = (ai.unify_group_idx.is_some() as i32) * 10
            + (ai.conflict_group_id.is_some() as i32) * 5;
        let wj = (aj.unify_group_idx.is_some() as i32) * 10
            + (aj.conflict_group_id.is_some() as i32) * 5;
        wj.cmp(&wi)
    });

    for &idx in &order {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        if placements[idx].is_some() {
            continue;
        }
        let mut best_slot = 0usize;
        let mut best_score = HardSoftScore::new(i64::MIN, i64::MIN);
        for s_idx in 0..prob.slots.len() {
            placements[idx] = Some(s_idx);
            let sc = evaluate_exam(&prob, &placements);
            if sc > best_score {
                best_score = sc;
                best_slot = s_idx;
            }
        }
        placements[idx] = Some(best_slot);
    }

    // Phase 2: LAHC Local Search
    let movable: Vec<usize> = (0..prob.assignments.len())
        .filter(|&i| !prob.assignments[i].pinned)
        .collect();

    let mut current_score = evaluate_exam(&prob, &placements);
    let mut best_placements = placements.clone();
    let mut best_score = current_score;

    if !movable.is_empty() && prob.slots.len() >= 2 {
        const HISTORY_LEN: usize = 64;
        let mut history = [current_score; HISTORY_LEN];
        let max_iters = (movable.len() * 1500).clamp(3_000, 80_000);
        let mut stagnant = 0usize;
        let max_stagnant = (max_iters / 3).max(1_500);

        for iter in 0..max_iters {
            if best_score == HardSoftScore::ZERO || stagnant >= max_stagnant {
                break;
            }
            if iter & 255 == 0
                && (cancelled.load(Ordering::Relaxed) || start.elapsed() >= time_limit)
            {
                break;
            }

            let mut saved: Vec<(usize, Option<usize>)> = Vec::new();

            if !prob.unify_groups.is_empty() && rng.gen_bool(20, 100) {
                // Move an entire unify group together
                let g_idx = rng.gen_range(prob.unify_groups.len());
                let target_slot = rng.gen_range(prob.slots.len());
                for &m_idx in &prob.unify_groups[g_idx] {
                    if !prob.assignments[m_idx].pinned {
                        saved.push((m_idx, placements[m_idx]));
                        placements[m_idx] = Some(target_slot);
                    }
                }
            } else if movable.len() >= 2 && rng.gen_bool(30, 100) {
                // Swap two movable assignments
                let i = movable[rng.gen_range(movable.len())];
                let mut j = movable[rng.gen_range(movable.len())];
                if j == i {
                    j = movable[(rng.gen_range(movable.len() - 1) + 1) % movable.len()];
                }
                saved.push((i, placements[i]));
                saved.push((j, placements[j]));
                let si = placements[i];
                let sj = placements[j];
                placements[i] = sj;
                placements[j] = si;
            } else {
                // Reassign single movable assignment
                let i = movable[rng.gen_range(movable.len())];
                saved.push((i, placements[i]));
                placements[i] = Some(rng.gen_range(prob.slots.len()));
            }

            let new_score = evaluate_exam(&prob, &placements);
            let h_idx = iter % HISTORY_LEN;

            if new_score >= current_score || new_score >= history[h_idx] {
                if new_score > current_score {
                    stagnant = 0;
                } else {
                    stagnant += 1;
                }
                current_score = new_score;
                if new_score > best_score {
                    best_score = new_score;
                    best_placements = placements.clone();
                    stagnant = 0;
                }
            } else {
                for (idx, old_slot) in saved {
                    placements[idx] = old_slot;
                }
                stagnant += 1;
            }

            history[h_idx] = current_score;
        }
    }

    let mut out_assignments: Vec<ExamAssignmentDto> = problem.assignments.clone();
    for (idx, a) in prob.assignments.iter().enumerate() {
        if let Some(s_idx) = best_placements[idx] {
            out_assignments[a.orig_idx].slot_id = Some(prob.slots[s_idx].id.clone());
        }
    }

    ExamSolution {
        job_id: problem.job_id.clone(),
        assignments: out_assignments,
        score: Some(best_score.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_domain::entities::solver::{ExamRoomDto, ExamTimeSlotDto, ExamUnavailableSlotDto};

    fn make_exam_slot(id: &str, date: &str, period: &str) -> ExamTimeSlotDto {
        ExamTimeSlotDto {
            id: id.into(),
            date: date.into(),
            period: period.into(),
            start_time: None,
            end_time: None,
        }
    }

    fn make_exam(id: &str, section: &str, subject: &str, is_core: bool) -> ExamAssignmentDto {
        ExamAssignmentDto {
            id: id.into(),
            exam_subject_id: format!("es-{id}"),
            subject_id: subject.into(),
            section_id: section.into(),
            conflict_group_id: None,
            unify_group_id: None,
            is_core: Some(is_core),
            student_count: Some(25),
            pinned: None,
            slot_id: None,
        }
    }

    #[test]
    fn solves_exam_schedule_with_spacing_and_unify_group() {
        let mut e1 = make_exam("e1", "sec-1", "math", true);
        e1.unify_group_id = Some("grp-math".into());
        let mut e2 = make_exam("e2", "sec-2", "math", true);
        e2.unify_group_id = Some("grp-math".into());
        let e3 = make_exam("e3", "sec-1", "eng", false);

        let problem = ExamProblem {
            job_id: "exam-1".into(),
            org_id: "org-1".into(),
            exam_session_id: "sess-1".into(),
            slots: vec![
                make_exam_slot("es-1", "2026-05-01", "morning"),
                make_exam_slot("es-2", "2026-05-01", "afternoon"),
                make_exam_slot("es-3", "2026-05-03", "morning"),
            ],
            rooms: vec![ExamRoomDto {
                id: "r1".into(),
                name: "Hall".into(),
                capacity: Some(100),
            }],
            assignments: vec![e1, e2, e3],
            max_exams_per_day: 1,
            unavailable_slots: vec![ExamUnavailableSlotDto {
                date: "2026-05-01".into(),
                period: Some("afternoon".into()),
                section_id: None,
            }],
            min_days_between_exams: Some(2),
            prefer_core_in_morning: true,
        };

        let cancelled = Arc::new(AtomicBool::new(false));
        let sol = solve_exam(&problem, &cancelled, Duration::from_secs(2));
        assert_eq!(sol.score.as_deref(), Some("0hard/0soft"));
        assert_eq!(sol.assignments[0].slot_id, sol.assignments[1].slot_id);
        assert_ne!(sol.assignments[0].slot_id, sol.assignments[2].slot_id);
    }
}
