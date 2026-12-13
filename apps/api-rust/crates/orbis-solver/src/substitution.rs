use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct SubstitutionLessonInput {
    pub lesson_id: String,
    pub time_slot_id: String,
    pub original_teacher_id: String,
    pub designated_substitute_id: Option<String>,
    pub assistant_instructor_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SubstitutionTeacherInput {
    pub teacher_id: String,
    pub weekly_load: i32,
    pub daily_load: i32,
    pub busy_slot_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubstitutionAssignmentOutput {
    pub lesson_id: String,
    pub substitute_teacher_id: String,
}

/// Solves daily substitute teacher assignments using constraint-aware MRV + local search:
/// - Hard: no slot double-booking, never assigns the absent original teacher.
/// - Soft: strongly prefers designated substitute (+10_000) and assistant (+5_000),
///   and balances daily (-20/period) and weekly (-4/period) workload across active teachers.
pub fn solve_substitutions(
    lessons: &[SubstitutionLessonInput],
    teachers: &[SubstitutionTeacherInput],
) -> Vec<SubstitutionAssignmentOutput> {
    if lessons.is_empty() || teachers.is_empty() {
        return Vec::new();
    }

    let teacher_idx_by_id: HashMap<&str, usize> = teachers
        .iter()
        .enumerate()
        .map(|(i, t)| (t.teacher_id.as_str(), i))
        .collect();
    let busy_sets: Vec<HashSet<&str>> = teachers
        .iter()
        .map(|t| t.busy_slot_ids.iter().map(String::as_str).collect())
        .collect();

    // Precompute eligible teachers and base utility per (lesson_idx, teacher_idx)
    let mut eligible: Vec<Vec<(usize, i64)>> = Vec::with_capacity(lessons.len());
    for l in lessons {
        let mut cands = Vec::new();
        for (t_idx, t) in teachers.iter().enumerate() {
            if t.teacher_id == l.original_teacher_id {
                continue;
            }
            if busy_sets[t_idx].contains(l.time_slot_id.as_str()) {
                continue;
            }
            let mut bonus = 0i64;
            if l.designated_substitute_id.as_deref() == Some(t.teacher_id.as_str()) {
                bonus += 10_000;
            } else if l.assistant_instructor_id.as_deref() == Some(t.teacher_id.as_str()) {
                bonus += 5_000;
            }
            let _ = teacher_idx_by_id;
            cands.push((t_idx, bonus));
        }
        eligible.push(cands);
    }

    // MRV order: lessons with fewest eligible candidates first (and at least 1 candidate)
    let mut order: Vec<usize> = (0..lessons.len())
        .filter(|&i| !eligible[i].is_empty())
        .collect();
    order.sort_by_key(|&i| eligible[i].len());

    let mut chosen: Vec<Option<usize>> = vec![None; lessons.len()];
    let mut extra_load = vec![0i32; teachers.len()];
    let mut assigned_slots: Vec<HashSet<&str>> = vec![HashSet::new(); teachers.len()];

    // Phase 1: Greedy MRV construction
    for &l_idx in &order {
        let slot_id = lessons[l_idx].time_slot_id.as_str();
        let mut best: Option<(usize, i64)> = None;
        for &(t_idx, bonus) in &eligible[l_idx] {
            if assigned_slots[t_idx].contains(slot_id) {
                continue;
            }
            let t = &teachers[t_idx];
            let load_penalty = 20 * ((t.daily_load + extra_load[t_idx]) as i64)
                + 4 * ((t.weekly_load + extra_load[t_idx]) as i64);
            let score = bonus - load_penalty;
            if best.is_none_or(|(_, bs)| score > bs) {
                best = Some((t_idx, score));
            }
        }
        if let Some((t_idx, _)) = best {
            chosen[l_idx] = Some(t_idx);
            extra_load[t_idx] += 1;
            assigned_slots[t_idx].insert(slot_id);
        }
    }

    // Phase 2: Iterative improvement (reassign or swap to resolve slot contention / improve total utility)
    let eval_total = |chosen: &[Option<usize>]| -> i64 {
        let mut counts = vec![0i32; teachers.len()];
        let mut total = 0i64;
        for (l_idx, opt_t) in chosen.iter().enumerate() {
            if let Some(t_idx) = *opt_t {
                total += 100_000; // reward covering a lesson
                let bonus = eligible[l_idx]
                    .iter()
                    .find(|&&(ti, _)| ti == t_idx)
                    .map(|&(_, b)| b)
                    .unwrap_or(0);
                let t = &teachers[t_idx];
                let d = (t.daily_load + counts[t_idx]) as i64;
                let w = (t.weekly_load + counts[t_idx]) as i64;
                total += bonus - 20 * d - 4 * w;
                counts[t_idx] += 1;
            }
        }
        total
    };

    let mut current_score = eval_total(&chosen);
    let mut improved = true;
    let mut passes = 0;
    while improved && passes < 8 {
        improved = false;
        passes += 1;
        for &l1 in &order {
            let slot1 = lessons[l1].time_slot_id.as_str();
            let prev1 = chosen[l1];
            // Try reassigning l1 to any other eligible teacher not busy in slot1
            let candidates1 = eligible[l1].clone();
            for &(t_new, _) in &candidates1 {
                if Some(t_new) == prev1 {
                    continue;
                }
                if assigned_slots[t_new].contains(slot1) {
                    continue;
                }
                if let Some(t_old) = prev1 {
                    assigned_slots[t_old].remove(slot1);
                }
                assigned_slots[t_new].insert(slot1);
                chosen[l1] = Some(t_new);

                let new_score = eval_total(&chosen);
                if new_score > current_score {
                    current_score = new_score;
                    improved = true;
                    break;
                } else {
                    assigned_slots[t_new].remove(slot1);
                    if let Some(t_old) = prev1 {
                        assigned_slots[t_old].insert(slot1);
                    }
                    chosen[l1] = prev1;
                }
            }
        }
    }

    lessons
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            chosen[i].map(|t_idx| SubstitutionAssignmentOutput {
                lesson_id: l.lesson_id.clone(),
                substitute_teacher_id: teachers[t_idx].teacher_id.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assigns_designated_substitute_and_balances_load() {
        let lessons = vec![
            SubstitutionLessonInput {
                lesson_id: "l1".into(),
                time_slot_id: "s1".into(),
                original_teacher_id: "t-absent".into(),
                designated_substitute_id: None,
                assistant_instructor_id: None,
            },
            SubstitutionLessonInput {
                lesson_id: "l2".into(),
                time_slot_id: "s1".into(),
                original_teacher_id: "t-absent".into(),
                designated_substitute_id: Some("t1".into()),
                assistant_instructor_id: None,
            },
        ];

        let teachers = vec![
            SubstitutionTeacherInput {
                teacher_id: "t1".into(),
                weekly_load: 10,
                daily_load: 2,
                busy_slot_ids: vec![],
            },
            SubstitutionTeacherInput {
                teacher_id: "t2".into(),
                weekly_load: 8,
                daily_load: 1,
                busy_slot_ids: vec![],
            },
        ];

        let out = solve_substitutions(&lessons, &teachers);
        assert_eq!(out.len(), 2);
        let map: HashMap<_, _> = out
            .into_iter()
            .map(|o| (o.lesson_id, o.substitute_teacher_id))
            .collect();
        // t1 must get l2 (designated substitute), and t2 must get l1 (same slot s1!)
        assert_eq!(map.get("l2").map(String::as_str), Some("t1"));
        assert_eq!(map.get("l1").map(String::as_str), Some("t2"));
    }
}
