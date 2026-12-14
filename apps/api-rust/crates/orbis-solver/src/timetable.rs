use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use orbis_domain::entities::solver::{
    EmploymentTypeRuleDto, LessonAssignmentDto, QuotaUnit, SolveMode, SolverPreferencesDto,
    TeacherConstraintDto, TimetableDiagnosticItem, TimetableDiagnostics, TimetableProblem,
    TimetableSolution,
};

use crate::score::{FastRng, HardSoftScore};

#[derive(Debug, Clone)]
struct IndexedSlot {
    id: String,
    slot_number: i32,
    start_min: i32,
    end_min: i32,
    is_break: bool,
    applicable_days: Option<Vec<i32>>,
    teaching_order: usize,
}

#[derive(Debug, Clone)]
struct IndexedRoom {
    id: String,
    capacity: Option<i32>,
    is_lab: bool,
}

#[derive(Debug, Clone, Default)]
struct ResolvedTeacherRule {
    allowed_days: Option<Vec<i32>>,
    min_slot_number: Option<i32>,
    max_slot_number: Option<i32>,
    max_weekly_hours: Option<i32>,
    min_weekly_hours: Option<i32>,
    max_daily_hours: Option<i32>,
    max_consecutive_hours: Option<i32>,
    prefer_last_slots: bool,
    preferred_period: Option<String>,
}

#[derive(Debug, Clone)]
struct IndexedAssignment {
    orig_idx: usize,
    section_subject_idx: usize,
    section_idx: usize,
    teacher_idx: Option<usize>,
    requires_lab: bool,
    is_core: bool,
    student_count: i32,
    home_room_idx: Option<usize>,
    lecture_group_idx: Option<usize>,
    allowed_days: Option<Vec<i32>>,
    valid_day_slots: Vec<(usize, usize)>,
    has_empty_domain: bool,
    candidate_rooms: Vec<usize>,
}

#[derive(Debug, Clone)]
struct IndexedPinned {
    section_idx: usize,
    teacher_idx: Option<usize>,
    slot_idx: usize,
    day: i32,
    room_idx: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placement {
    day_idx: usize,
    slot_idx: usize,
    room_idx: Option<usize>,
}

struct IndexedProblem {
    slots: Vec<IndexedSlot>,
    teaching_slot_indices: Vec<usize>,
    min_teaching_slot_number: i32,
    max_teaching_slot_number: i32,
    days: Vec<i32>,
    day_to_idx: HashMap<i32, usize>,
    rooms: Vec<IndexedRoom>,
    has_lab_room: bool,
    assignments: Vec<IndexedAssignment>,
    pinned: Vec<IndexedPinned>,
    num_teachers: usize,
    num_sections: usize,
    num_section_subjects: usize,
    teacher_ids: Vec<String>,
    section_ids: Vec<String>,
    lecture_groups: Vec<Vec<usize>>,
    consecutive_groups: Vec<Vec<usize>>,
    teacher_rules: Vec<ResolvedTeacherRule>,
    teacher_unavailability: Vec<Vec<(i32, i32, i32)>>,
    prefs: SolverPreferencesDto,
}

/// Reusable scratch buffers for zero-allocation score evaluation in tight local-search loops.
struct EvalScratch {
    teacher_entries: Vec<Vec<(i32, usize, Option<usize>)>>,
    section_day_slots: Vec<Vec<usize>>,
    room_day_slots: Vec<Vec<(usize, Option<usize>)>>,
    ss_day_counts: Vec<i32>,
    orders: Vec<usize>,
}

impl EvalScratch {
    fn new(prob: &IndexedProblem) -> Self {
        let num_days = prob.days.len();
        Self {
            teacher_entries: vec![Vec::with_capacity(16); prob.num_teachers],
            section_day_slots: vec![Vec::with_capacity(12); prob.num_sections * num_days],
            room_day_slots: vec![Vec::with_capacity(12); prob.rooms.len() * num_days],
            ss_day_counts: vec![0; prob.num_section_subjects * num_days],
            orders: Vec::with_capacity(16),
        }
    }

    #[inline]
    fn reset(&mut self) {
        for v in &mut self.teacher_entries {
            v.clear();
        }
        for v in &mut self.section_day_slots {
            v.clear();
        }
        for v in &mut self.room_day_slots {
            v.clear();
        }
        self.ss_day_counts.fill(0);
    }
}

fn parse_hhmm(s: &str) -> Option<i32> {
    let mut parts = s.trim().split(':');
    let h: i32 = parts.next()?.parse().ok()?;
    let m: i32 = parts.next()?.parse().ok()?;
    Some(h * 60 + m)
}

#[inline]
fn slots_overlap(a: &IndexedSlot, b: &IndexedSlot) -> bool {
    if a.id == b.id {
        return true;
    }
    a.start_min < b.end_min && b.start_min < a.end_min
}

#[inline]
fn day_allowed_in_slot(slot: &IndexedSlot, day: i32) -> bool {
    match &slot.applicable_days {
        Some(days) if !days.is_empty() => days.contains(&day),
        _ => true,
    }
}

fn build_indexed_problem(problem: &TimetableProblem) -> (IndexedProblem, Vec<Option<Placement>>) {
    let mut slots: Vec<IndexedSlot> = problem
        .time_slots
        .iter()
        .map(|ts| {
            let start_min = parse_hhmm(&ts.start_time).unwrap_or(ts.slot_number * 60);
            let end_min = parse_hhmm(&ts.end_time).unwrap_or(start_min + 45);
            IndexedSlot {
                id: ts.id.clone(),
                slot_number: ts.slot_number,
                start_min,
                end_min,
                is_break: ts.is_break,
                applicable_days: ts.applicable_days.clone(),
                teaching_order: 0,
            }
        })
        .collect();

    slots.sort_by_key(|s| s.slot_number);
    let mut teaching_slot_indices = Vec::new();
    let mut min_teaching_slot_number = i32::MAX;
    let mut max_teaching_slot_number = i32::MIN;
    let mut unique_slot_numbers = BTreeSet::new();
    for (idx, slot) in slots.iter().enumerate() {
        if !slot.is_break {
            unique_slot_numbers.insert(slot.slot_number);
            teaching_slot_indices.push(idx);
            min_teaching_slot_number = min_teaching_slot_number.min(slot.slot_number);
            max_teaching_slot_number = max_teaching_slot_number.max(slot.slot_number);
        }
    }
    let slot_number_to_order: HashMap<i32, usize> = unique_slot_numbers
        .into_iter()
        .enumerate()
        .map(|(order, sn)| (sn, order))
        .collect();
    for &idx in &teaching_slot_indices {
        slots[idx].teaching_order = slot_number_to_order[&slots[idx].slot_number];
    }
    if teaching_slot_indices.is_empty() {
        min_teaching_slot_number = 0;
        max_teaching_slot_number = 0;
    }

    let slot_id_to_idx: HashMap<&str, usize> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.as_str(), i))
        .collect();

    let mut day_set = BTreeSet::new();
    for s in &slots {
        if let Some(days) = &s.applicable_days {
            for &d in days {
                day_set.insert(d);
            }
        }
    }
    for p in &problem.pinned_lessons {
        day_set.insert(p.day_of_week);
    }
    for a in &problem.assignments {
        if let Some(d) = a.day_of_week {
            day_set.insert(d);
        }
    }
    for tc in &problem.teacher_constraints {
        if let Some(days) = &tc.allowed_days {
            for &d in days {
                day_set.insert(d);
            }
        }
    }
    let days: Vec<i32> = if day_set.is_empty() {
        vec![0, 1, 2, 3, 4]
    } else {
        day_set.into_iter().collect()
    };
    let day_to_idx: HashMap<i32, usize> = days.iter().enumerate().map(|(i, &d)| (d, i)).collect();

    let rooms: Vec<IndexedRoom> = problem
        .rooms
        .iter()
        .map(|r| IndexedRoom {
            id: r.id.clone(),
            capacity: r.capacity,
            is_lab: r.room_type == "laboratory",
        })
        .collect();
    let room_id_to_idx: HashMap<&str, usize> = rooms
        .iter()
        .enumerate()
        .map(|(i, r)| (r.id.as_str(), i))
        .collect();
    let lab_room_indices: Vec<usize> = rooms
        .iter()
        .enumerate()
        .filter_map(|(i, r)| if r.is_lab { Some(i) } else { None })
        .collect();
    let all_room_indices: Vec<usize> = (0..rooms.len()).collect();
    let has_lab_room = !lab_room_indices.is_empty();

    let mut teacher_map: HashMap<String, usize> = HashMap::new();
    let mut intern_teacher = |id: &str| -> Option<usize> {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(&idx) = teacher_map.get(trimmed) {
            Some(idx)
        } else {
            let idx = teacher_map.len();
            teacher_map.insert(trimmed.to_string(), idx);
            Some(idx)
        }
    };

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

    let mut ss_map: HashMap<String, usize> = HashMap::new();
    let mut intern_ss = |id: &str| -> usize {
        if let Some(&idx) = ss_map.get(id) {
            idx
        } else {
            let idx = ss_map.len();
            ss_map.insert(id.to_string(), idx);
            idx
        }
    };

    let mut lecture_group_map: HashMap<String, usize> = HashMap::new();
    let mut lecture_groups: Vec<Vec<usize>> = Vec::new();
    let mut consec_group_map: HashMap<String, usize> = HashMap::new();
    let mut consecutive_groups: Vec<Vec<usize>> = Vec::new();

    let mut assignments = Vec::with_capacity(problem.assignments.len());
    let mut initial_placements = Vec::with_capacity(problem.assignments.len());

    for (orig_idx, a) in problem.assignments.iter().enumerate() {
        let teacher_idx = intern_teacher(&a.teacher_id);
        let section_idx = intern_section(&a.section_id);
        let section_subject_idx = intern_ss(&a.section_subject_id);
        let requires_lab = a.requires_lab.unwrap_or(false);
        let home_room_idx = a
            .home_room_id
            .as_deref()
            .and_then(|id| room_id_to_idx.get(id).copied());

        let lecture_group_idx = a
            .lecture_group_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|gid| {
                if let Some(&idx) = lecture_group_map.get(gid) {
                    lecture_groups[idx].push(orig_idx);
                    idx
                } else {
                    let idx = lecture_groups.len();
                    lecture_group_map.insert(gid.to_string(), idx);
                    lecture_groups.push(vec![orig_idx]);
                    idx
                }
            });

        if let Some(gid) = a
            .consecutive_group_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            if let Some(&idx) = consec_group_map.get(gid) {
                consecutive_groups[idx].push(orig_idx);
            } else {
                let idx = consecutive_groups.len();
                consec_group_map.insert(gid.to_string(), idx);
                consecutive_groups.push(vec![orig_idx]);
            }
        }

        let candidate_rooms =
            if requires_lab && problem.solver_preferences.enforce_room_type_match && has_lab_room {
                lab_room_indices.clone()
            } else if let Some(hr) = home_room_idx {
                let mut v = vec![hr];
                for &r in &all_room_indices {
                    if r != hr {
                        v.push(r);
                    }
                }
                v
            } else {
                all_room_indices.clone()
            };

        assignments.push(IndexedAssignment {
            orig_idx,
            section_subject_idx,
            section_idx,
            teacher_idx,
            requires_lab,
            is_core: a.is_core.unwrap_or(false),
            student_count: a.student_count.unwrap_or(0),
            home_room_idx,
            lecture_group_idx,
            allowed_days: a.allowed_days.clone().filter(|d| !d.is_empty()),
            valid_day_slots: Vec::new(),
            has_empty_domain: false,
            candidate_rooms,
        });

        let init = if problem.mode == SolveMode::Incremental {
            match (
                a.day_of_week.and_then(|d| day_to_idx.get(&d).copied()),
                a.time_slot_id
                    .as_deref()
                    .and_then(|id| slot_id_to_idx.get(id).copied()),
            ) {
                (Some(day_idx), Some(slot_idx)) if !slots[slot_idx].is_break => Some(Placement {
                    day_idx,
                    slot_idx,
                    room_idx: a
                        .room_id
                        .as_deref()
                        .and_then(|id| room_id_to_idx.get(id).copied()),
                }),
                _ => None,
            }
        } else {
            None
        };
        initial_placements.push(init);
    }

    let mut pinned = Vec::new();
    for p in &problem.pinned_lessons {
        if let Some(&slot_idx) = slot_id_to_idx.get(p.time_slot_id.as_str()) {
            let teacher_idx = intern_teacher(&p.teacher_id);
            let section_idx = intern_section(&p.section_id);
            let room_idx = p
                .room_id
                .as_deref()
                .and_then(|id| room_id_to_idx.get(id).copied());
            pinned.push(IndexedPinned {
                section_idx,
                teacher_idx,
                slot_idx,
                day: p.day_of_week,
                room_idx,
            });
        }
    }

    for tc in &problem.teacher_constraints {
        intern_teacher(&tc.teacher_id);
    }
    for u in &problem.unavailable_slots {
        intern_teacher(&u.teacher_id);
    }

    let num_teachers = teacher_map.len();
    let num_sections = section_map.len();
    let num_section_subjects = ss_map.len();
    let mut teacher_ids = vec![String::new(); num_teachers];
    for (id, &idx) in &teacher_map {
        teacher_ids[idx] = id.clone();
    }
    let mut section_ids = vec![String::new(); num_sections];
    for (id, &idx) in &section_map {
        section_ids[idx] = id.clone();
    }

    let emp_rules: HashMap<&str, &EmploymentTypeRuleDto> = problem
        .employment_type_rules
        .iter()
        .map(|r| (r.employment_type.as_str(), r))
        .collect();
    let tc_map: HashMap<&str, &TeacherConstraintDto> = problem
        .teacher_constraints
        .iter()
        .map(|tc| (tc.teacher_id.as_str(), tc))
        .collect();

    let mut teacher_rules = vec![ResolvedTeacherRule::default(); num_teachers];
    for (tid, &t_idx) in &teacher_map {
        let tc = tc_map.get(tid.as_str()).copied();
        let er = tc
            .and_then(|c| c.employment_type.as_deref())
            .and_then(|et| emp_rules.get(et).copied());

        let allowed_days = tc
            .and_then(|c| c.allowed_days.clone())
            .or_else(|| er.and_then(|r| r.allowed_days.clone()))
            .filter(|d| !d.is_empty());

        let min_slot_number = tc
            .and_then(|c| c.min_slot_number)
            .or_else(|| er.and_then(|r| r.min_slot_number));
        let max_slot_number = tc
            .and_then(|c| c.max_slot_number)
            .or_else(|| er.and_then(|r| r.max_slot_number));
        let max_weekly_hours = tc
            .and_then(|c| c.max_weekly_hours)
            .or_else(|| er.and_then(|r| r.max_weekly_hours));
        let min_weekly_hours = tc.and_then(|c| c.min_weekly_hours);
        let max_daily_hours = tc
            .and_then(|c| c.max_daily_hours)
            .or_else(|| er.and_then(|r| r.max_daily_hours))
            .or(problem.solver_preferences.default_max_daily_hours);
        let max_consecutive_hours = tc
            .and_then(|c| c.max_consecutive_hours)
            .or_else(|| er.and_then(|r| r.max_consecutive_hours))
            .or(problem.solver_preferences.default_max_consecutive_hours);
        let prefer_last_slots = er.map(|r| r.prefer_last_slots).unwrap_or(false);
        let preferred_period = tc
            .and_then(|c| c.preferred_period.clone())
            .or_else(|| er.and_then(|r| r.preferred_period.clone()));

        teacher_rules[t_idx] = ResolvedTeacherRule {
            allowed_days,
            min_slot_number,
            max_slot_number,
            max_weekly_hours,
            min_weekly_hours,
            max_daily_hours,
            max_consecutive_hours,
            prefer_last_slots,
            preferred_period,
        };
    }

    let mut teacher_unavailability = vec![Vec::new(); num_teachers];
    for u in &problem.unavailable_slots {
        if let (Some(&t_idx), Some(&s_idx)) = (
            teacher_map.get(u.teacher_id.trim()),
            slot_id_to_idx.get(u.time_slot_id.as_str()),
        ) {
            let s = &slots[s_idx];
            teacher_unavailability[t_idx].push((u.day_of_week, s.start_min, s.end_min));
        }
    }

    // Precompute valid (day_idx, slot_idx) domain per assignment
    let all_valid_slot_days: Vec<(usize, usize)> = {
        let mut v = Vec::new();
        for (d_idx, &day) in days.iter().enumerate() {
            for &s_idx in &teaching_slot_indices {
                if day_allowed_in_slot(&slots[s_idx], day) {
                    v.push((d_idx, s_idx));
                }
            }
        }
        v
    };

    for a in &mut assignments {
        let mut domain = Vec::new();
        for &(d_idx, s_idx) in &all_valid_slot_days {
            let day = days[d_idx];
            let slot = &slots[s_idx];
            if let Some(allowed) = &a.allowed_days
                && !allowed.contains(&day)
            {
                continue;
            }
            if let Some(t_idx) = a.teacher_idx {
                let rule = &teacher_rules[t_idx];
                if let Some(allowed) = &rule.allowed_days
                    && !allowed.contains(&day)
                {
                    continue;
                }
                if let Some(min_s) = rule.min_slot_number
                    && slot.slot_number < min_s
                {
                    continue;
                }
                if let Some(max_s) = rule.max_slot_number
                    && slot.slot_number > max_s
                {
                    continue;
                }
                let unavail = teacher_unavailability[t_idx]
                    .iter()
                    .any(|&(ud, us, ue)| ud == day && slot.start_min < ue && us < slot.end_min);
                if unavail {
                    continue;
                }
            }
            domain.push((d_idx, s_idx));
        }
        if domain.is_empty() {
            a.has_empty_domain = true;
            domain = all_valid_slot_days.clone();
        }
        a.valid_day_slots = domain;
    }

    (
        IndexedProblem {
            slots,
            teaching_slot_indices,
            min_teaching_slot_number,
            max_teaching_slot_number,
            days,
            day_to_idx,
            rooms,
            has_lab_room,
            assignments,
            pinned,
            num_teachers,
            num_sections,
            num_section_subjects,
            teacher_ids,
            section_ids,
            lecture_groups,
            consecutive_groups,
            teacher_rules,
            teacher_unavailability,
            prefs: problem.solver_preferences.clone(),
        },
        initial_placements,
    )
}

#[inline]
fn longest_consecutive_run(sorted_unique_orders: &[usize]) -> usize {
    if sorted_unique_orders.is_empty() {
        return 0;
    }
    let mut best = 1usize;
    let mut cur = 1usize;
    for w in sorted_unique_orders.windows(2) {
        if w[1] == w[0] + 1 {
            cur += 1;
            if cur > best {
                best = cur;
            }
        } else if w[1] > w[0] {
            cur = 1;
        }
    }
    best
}

fn evaluate(
    prob: &IndexedProblem,
    placements: &[Option<Placement>],
    scratch: &mut EvalScratch,
) -> HardSoftScore {
    scratch.reset();
    let mut hard: i64 = 0;
    let mut soft: i64 = 0;
    let num_days = prob.days.len();

    for (i, a) in prob.assignments.iter().enumerate() {
        let Some(p) = placements[i] else {
            continue;
        };
        let day = prob.days[p.day_idx];
        let slot = &prob.slots[p.slot_idx];

        if slot.is_break {
            hard -= 1;
        }
        if !day_allowed_in_slot(slot, day) {
            hard -= 1;
        }
        if let Some(allowed) = &a.allowed_days
            && !allowed.contains(&day)
        {
            hard -= 1;
        }

        if let Some(t_idx) = a.teacher_idx {
            scratch.teacher_entries[t_idx].push((day, p.slot_idx, a.lecture_group_idx));

            for &(u_day, u_start, u_end) in &prob.teacher_unavailability[t_idx] {
                if u_day == day && slot.start_min < u_end && u_start < slot.end_min {
                    hard -= 1;
                    break;
                }
            }

            let rule = &prob.teacher_rules[t_idx];
            if let Some(allowed) = &rule.allowed_days
                && !allowed.contains(&day)
            {
                hard -= 1;
            }
            if let Some(min_s) = rule.min_slot_number
                && slot.slot_number < min_s
            {
                hard -= 1;
            }
            if let Some(max_s) = rule.max_slot_number
                && slot.slot_number > max_s
            {
                hard -= 1;
            }

            if !slot.is_break {
                let prefer_late =
                    rule.prefer_last_slots || rule.preferred_period.as_deref() == Some("late");
                if prefer_late {
                    let dist = (prob.max_teaching_slot_number - slot.slot_number).max(0) as i64;
                    soft -= 4 * dist;
                } else if rule.preferred_period.as_deref() == Some("early") {
                    let dist = (slot.slot_number - prob.min_teaching_slot_number).max(0) as i64;
                    soft -= 4 * dist;
                }
            }
        }

        scratch.section_day_slots[a.section_idx * num_days + p.day_idx].push(p.slot_idx);
        scratch.ss_day_counts[a.section_subject_idx * num_days + p.day_idx] += 1;

        if let Some(r_idx) = p.room_idx {
            scratch.room_day_slots[r_idx * num_days + p.day_idx]
                .push((p.slot_idx, a.lecture_group_idx));
            let room = &prob.rooms[r_idx];
            if a.requires_lab
                && prob.prefs.enforce_room_type_match
                && prob.has_lab_room
                && !room.is_lab
            {
                hard -= 1;
            }
            if !a.requires_lab
                && let Some(hr) = a.home_room_idx
                && r_idx != hr
            {
                soft -= 6;
            }
            if prob.prefs.enforce_room_capacity
                && a.student_count > 0
                && let Some(cap) = room.capacity
                && a.student_count > cap
            {
                soft -= 15;
            }
        }

        if prob.prefs.prefer_core_in_morning && a.is_core && !slot.is_break {
            soft -= 2 * (slot.teaching_order as i64);
        }
    }

    for pin in &prob.pinned {
        if let Some(t_idx) = pin.teacher_idx {
            scratch.teacher_entries[t_idx].push((pin.day, pin.slot_idx, None));
        }
        if let Some(&d_idx) = prob.day_to_idx.get(&pin.day) {
            scratch.section_day_slots[pin.section_idx * num_days + d_idx].push(pin.slot_idx);
            if let Some(r_idx) = pin.room_idx {
                scratch.room_day_slots[r_idx * num_days + d_idx].push((pin.slot_idx, None));
            }
        }
    }

    // Combined / shared lectures must be placed in the same (day, slot)
    for group in &prob.lecture_groups {
        if group.len() < 2 {
            continue;
        }
        if let Some(first_p) = placements[group[0]] {
            for &idx in &group[1..] {
                if let Some(p) = placements[idx]
                    && (p.day_idx != first_p.day_idx || p.slot_idx != first_p.slot_idx)
                {
                    hard -= 1;
                }
            }
        }
    }

    // Consecutive / double-block lessons prefer adjacent slots on the same day
    for group in &prob.consecutive_groups {
        if group.len() < 2 {
            continue;
        }
        if let (Some(p0), Some(p1)) = (placements[group[0]], placements[group[1]]) {
            if p0.day_idx != p1.day_idx {
                soft -= 20;
            } else {
                let o0 = prob.slots[p0.slot_idx].teaching_order as isize;
                let o1 = prob.slots[p1.slot_idx].teaching_order as isize;
                if (o0 - o1).abs() != 1 {
                    soft -= 20;
                }
            }
        }
    }

    for (t_idx, entries) in scratch.teacher_entries.iter().enumerate() {
        if entries.is_empty() && prob.teacher_rules[t_idx].min_weekly_hours.is_none() {
            continue;
        }
        let rule = &prob.teacher_rules[t_idx];

        for i in 0..entries.len() {
            let (d1, s1, lg1) = entries[i];
            for &(d2, s2, lg2) in &entries[i + 1..] {
                if let (Some(g1), Some(g2)) = (lg1, lg2)
                    && g1 == g2
                {
                    continue;
                }
                if d1 == d2 && slots_overlap(&prob.slots[s1], &prob.slots[s2]) {
                    hard -= 1;
                }
            }
        }

        let total_count = entries.len() as i32;
        let total_minutes: i32 = entries
            .iter()
            .map(|&(_, s, _)| (prob.slots[s].end_min - prob.slots[s].start_min).max(0))
            .sum();

        if let Some(max_w) = rule.max_weekly_hours {
            match prob.prefs.quota_unit {
                QuotaUnit::ClockHours => {
                    let excess_min = total_minutes - max_w * 60;
                    if excess_min > 0 {
                        hard -= ((excess_min + 59) / 60) as i64;
                    }
                }
                QuotaUnit::Periods => {
                    if total_count > max_w {
                        hard -= (total_count - max_w) as i64;
                    }
                }
            }
        }

        if let Some(min_w) = rule.min_weekly_hours {
            match prob.prefs.quota_unit {
                QuotaUnit::ClockHours => {
                    let deficit_min = min_w * 60 - total_minutes;
                    if deficit_min > 0 {
                        soft -= 5 * (((deficit_min + 59) / 60) as i64);
                    }
                }
                QuotaUnit::Periods => {
                    if total_count < min_w {
                        soft -= 5 * ((min_w - total_count) as i64);
                    }
                }
            }
        }

        let mut active_teacher_days = 0i32;
        let mut min_teacher_day_load = i32::MAX;
        let mut max_teacher_day_load = 0i32;
        for &day in &prob.days {
            let mut day_count = 0i32;
            let mut day_minutes = 0i32;
            scratch.orders.clear();
            for &(d, s_idx, _) in entries {
                if d == day {
                    day_count += 1;
                    let slot = &prob.slots[s_idx];
                    day_minutes += (slot.end_min - slot.start_min).max(0);
                    if !slot.is_break {
                        scratch.orders.push(slot.teaching_order);
                    }
                }
            }
            if day_count == 0 {
                continue;
            }
            active_teacher_days += 1;
            min_teacher_day_load = min_teacher_day_load.min(day_count);
            max_teacher_day_load = max_teacher_day_load.max(day_count);

            if let Some(max_d) = rule.max_daily_hours {
                match prob.prefs.quota_unit {
                    QuotaUnit::ClockHours => {
                        let excess_min = day_minutes - max_d * 60;
                        if excess_min > 0 {
                            hard -= ((excess_min + 59) / 60) as i64;
                        }
                    }
                    QuotaUnit::Periods => {
                        if day_count > max_d {
                            hard -= (day_count - max_d) as i64;
                        }
                    }
                }
            }

            if scratch.orders.len() >= 2 {
                scratch.orders.sort_unstable();
                scratch.orders.dedup();

                if let Some(max_c) = rule.max_consecutive_hours {
                    let run = longest_consecutive_run(&scratch.orders) as i32;
                    if run > max_c {
                        soft -= 8 * ((run - max_c) as i64);
                    }
                }

                if prob.prefs.minimize_teacher_gaps {
                    let span = scratch.orders.last().unwrap() - scratch.orders.first().unwrap() + 1;
                    let gaps = span - scratch.orders.len();
                    if gaps > 0 {
                        soft -= 6 * (gaps as i64);
                    }
                }
            }
        }
        if active_teacher_days >= 2 && entries.len() >= 4 {
            let spread = (max_teacher_day_load - min_teacher_day_load).saturating_sub(2);
            if spread > 0 {
                soft -= 2 * (spread as i64);
            }
        }
    }

    for sec_idx in 0..prob.num_sections {
        let mut min_sec_day_load = usize::MAX;
        let mut max_sec_day_load = 0usize;
        let mut total_sec_lessons = 0usize;
        for day_idx in 0..num_days {
            let slots_in_day = &scratch.section_day_slots[sec_idx * num_days + day_idx];
            total_sec_lessons += slots_in_day.len();
            min_sec_day_load = min_sec_day_load.min(slots_in_day.len());
            max_sec_day_load = max_sec_day_load.max(slots_in_day.len());
            if slots_in_day.len() >= 2 {
                for i in 0..slots_in_day.len() {
                    let s1 = slots_in_day[i];
                    for &s2 in &slots_in_day[i + 1..] {
                        if slots_overlap(&prob.slots[s1], &prob.slots[s2]) {
                            hard -= 1;
                        }
                    }
                }
            }
            if prob.prefs.minimize_section_gaps && !slots_in_day.is_empty() {
                scratch.orders.clear();
                for &s_idx in slots_in_day {
                    let s = &prob.slots[s_idx];
                    if !s.is_break {
                        scratch.orders.push(s.teaching_order);
                    }
                }
                if !scratch.orders.is_empty() {
                    scratch.orders.sort_unstable();
                    scratch.orders.dedup();
                    let first_order = *scratch.orders.first().unwrap();
                    if first_order > 0 {
                        // Prefer packing sections from the first period of the day
                        soft -= 4 * (first_order as i64);
                    }
                    if scratch.orders.len() >= 2 {
                        let span = scratch.orders.last().unwrap() - first_order + 1;
                        let gaps = span - scratch.orders.len();
                        if gaps > 0 {
                            soft -= 10 * (gaps as i64);
                        }
                    }
                }
            }
        }
        if num_days >= 2 && total_sec_lessons >= num_days {
            let imbalance = (max_sec_day_load - min_sec_day_load).saturating_sub(1);
            if imbalance > 0 {
                soft -= 3 * (imbalance as i64);
            }
        }
    }

    for slots_in_day in &scratch.room_day_slots {
        if slots_in_day.len() < 2 {
            continue;
        }
        for i in 0..slots_in_day.len() {
            let (s1, lg1) = slots_in_day[i];
            for &(s2, lg2) in &slots_in_day[i + 1..] {
                if let (Some(g1), Some(g2)) = (lg1, lg2)
                    && g1 == g2
                {
                    continue;
                }
                if slots_overlap(&prob.slots[s1], &prob.slots[s2]) {
                    hard -= 1;
                }
            }
        }
    }

    if prob.prefs.spread_subject_across_days {
        let max_same = prob.prefs.max_same_subject_per_day.max(1);
        for &count in &scratch.ss_day_counts {
            if count > max_same {
                soft -= 12 * ((count - max_same) as i64);
            }
        }
    }

    HardSoftScore::new(hard, soft)
}

fn greedy_place_unassigned(
    prob: &IndexedProblem,
    order: &[usize],
    placements: &mut [Option<Placement>],
    scratch: &mut EvalScratch,
    cancelled: &Arc<AtomicBool>,
) {
    for &idx in order {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        if placements[idx].is_some() {
            continue;
        }

        let a = &prob.assignments[idx];
        let mut best_p: Option<Placement> = None;
        let mut best_score = HardSoftScore::new(i64::MIN, i64::MIN);

        if a.candidate_rooms.is_empty() {
            for &(day_idx, slot_idx) in &a.valid_day_slots {
                let p = Placement {
                    day_idx,
                    slot_idx,
                    room_idx: None,
                };
                placements[idx] = Some(p);
                let sc = evaluate(prob, placements, scratch);
                if sc > best_score {
                    best_score = sc;
                    best_p = Some(p);
                }
            }
        } else {
            // Try up to 6 rooms (shifted by idx to diversify) for speed
            let room_cap = a.candidate_rooms.len().min(6);
            let room_offset = idx % a.candidate_rooms.len();
            for &(day_idx, slot_idx) in &a.valid_day_slots {
                for r_step in 0..room_cap {
                    let r_idx = a.candidate_rooms[(room_offset + r_step) % a.candidate_rooms.len()];
                    let p = Placement {
                        day_idx,
                        slot_idx,
                        room_idx: Some(r_idx),
                    };
                    placements[idx] = Some(p);
                    let sc = evaluate(prob, placements, scratch);
                    if sc > best_score {
                        best_score = sc;
                        best_p = Some(p);
                        if sc.is_feasible() {
                            break;
                        }
                    }
                }
            }
        }

        placements[idx] = best_p.or_else(|| {
            a.valid_day_slots
                .first()
                .copied()
                .map(|(day_idx, slot_idx)| Placement {
                    day_idx,
                    slot_idx,
                    room_idx: a.candidate_rooms.first().copied(),
                })
        });
    }
}

fn run_lahc_pass(
    prob: &IndexedProblem,
    placements: &mut Vec<Option<Placement>>,
    best_placements: &mut Vec<Option<Placement>>,
    best_score: &mut HardSoftScore,
    scratch: &mut EvalScratch,
    rng: &mut FastRng,
    cancelled: &Arc<AtomicBool>,
    start: Instant,
    time_limit: Duration,
    max_iters: usize,
) {
    let n = prob.assignments.len();
    if n == 0 {
        return;
    }

    let mut current_score = evaluate(prob, placements, scratch);
    if current_score > *best_score {
        *best_score = current_score;
        *best_placements = placements.clone();
    }

    const HISTORY_LEN: usize = 64;
    let mut history = [current_score; HISTORY_LEN];
    let mut stagnant_iters = 0usize;
    let max_stagnant = (max_iters / 3).max(2_500);

    for iter in 0..max_iters {
        if *best_score == HardSoftScore::ZERO || stagnant_iters >= max_stagnant {
            break;
        }
        if iter & 255 == 0 && (cancelled.load(Ordering::Relaxed) || start.elapsed() >= time_limit) {
            break;
        }

        let move_type = if n >= 2 && rng.gen_bool(35, 100) {
            1 // swap two assignments' (day, slot)
        } else if !prob.rooms.is_empty() && rng.gen_bool(20, 100) {
            2 // change room
        } else {
            0 // change (day, slot) within valid domain
        };

        let undo_i: usize;
        let mut undo_j = None;
        let old_pi: Option<Placement>;
        let mut old_pj = None;

        match move_type {
            0 => {
                undo_i = rng.gen_range(n);
                old_pi = placements[undo_i];
                let a = &prob.assignments[undo_i];
                let (day_idx, slot_idx) = a.valid_day_slots[rng.gen_range(a.valid_day_slots.len())];
                let room_idx = if !a.candidate_rooms.is_empty() && rng.gen_bool(25, 100) {
                    Some(a.candidate_rooms[rng.gen_range(a.candidate_rooms.len())])
                } else {
                    old_pi.and_then(|p| p.room_idx)
                };
                placements[undo_i] = Some(Placement {
                    day_idx,
                    slot_idx,
                    room_idx,
                });
            }
            1 => {
                let i = rng.gen_range(n);
                let mut j = rng.gen_range(n);
                if j == i {
                    j = (i + 1) % n;
                }
                undo_i = i;
                undo_j = Some(j);
                old_pi = placements[i];
                old_pj = placements[j];
                if let (Some(pi), Some(pj)) = (old_pi, old_pj)
                    && prob.assignments[i]
                        .valid_day_slots
                        .contains(&(pj.day_idx, pj.slot_idx))
                    && prob.assignments[j]
                        .valid_day_slots
                        .contains(&(pi.day_idx, pi.slot_idx))
                {
                    placements[i] = Some(Placement {
                        day_idx: pj.day_idx,
                        slot_idx: pj.slot_idx,
                        room_idx: pi.room_idx,
                    });
                    placements[j] = Some(Placement {
                        day_idx: pi.day_idx,
                        slot_idx: pi.slot_idx,
                        room_idx: pj.room_idx,
                    });
                } else {
                    let a = &prob.assignments[i];
                    let (day_idx, slot_idx) =
                        a.valid_day_slots[rng.gen_range(a.valid_day_slots.len())];
                    placements[i] = Some(Placement {
                        day_idx,
                        slot_idx,
                        room_idx: old_pi.and_then(|p| p.room_idx),
                    });
                }
            }
            _ => {
                undo_i = rng.gen_range(n);
                old_pi = placements[undo_i];
                let cands = &prob.assignments[undo_i].candidate_rooms;
                if let Some(mut pi) = old_pi
                    && !cands.is_empty()
                {
                    pi.room_idx = Some(cands[rng.gen_range(cands.len())]);
                    placements[undo_i] = Some(pi);
                }
            }
        }

        let new_score = evaluate(prob, placements, scratch);
        let h_idx = iter % HISTORY_LEN;

        if new_score >= current_score || new_score >= history[h_idx] {
            if new_score > current_score {
                stagnant_iters = 0;
            } else {
                stagnant_iters += 1;
            }
            current_score = new_score;
            if new_score > *best_score {
                *best_score = new_score;
                *best_placements = placements.clone();
                stagnant_iters = 0;
            }
        } else {
            placements[undo_i] = old_pi;
            if let Some(j) = undo_j {
                placements[j] = old_pj;
            }
            stagnant_iters += 1;
        }

        history[h_idx] = current_score;
    }
}

fn build_diagnostics(
    prob: &IndexedProblem,
    placements: &[Option<Placement>],
    score: HardSoftScore,
) -> TimetableDiagnostics {
    let mut items = Vec::new();
    let num_days = prob.days.len();
    let mut section_gaps = 0i64;
    let mut teacher_gaps = 0i64;

    // 1. Empty domains (conflicting teacher/subject constraints)
    let mut empty_domain_teachers = BTreeSet::new();
    for a in &prob.assignments {
        if a.has_empty_domain {
            if let Some(t_idx) = a.teacher_idx {
                empty_domain_teachers.insert(t_idx);
            }
        }
    }
    for t_idx in empty_domain_teachers {
        let tid = &prob.teacher_ids[t_idx];
        items.push(TimetableDiagnosticItem {
            code: "teacher_no_valid_slots".into(),
            severity: "error".into(),
            entity_id: Some(tid.clone()),
            message: format!(
                "Teacher {tid} has no valid time slots after applying allowed days, slot range, and unavailability."
            ),
            message_ar: format!(
                "المعلم ({tid}) لا يملك أي حصص متاحة بعد تطبيق قيود الأيام والفترات وعدم التوفر."
            ),
        });
    }

    // 2. Section capacity & double-booking & gaps
    let mut section_total_needed = vec![0usize; prob.num_sections];
    let mut section_day_slots = vec![Vec::<usize>::new(); prob.num_sections * num_days];
    let mut teacher_entries = vec![Vec::<(i32, usize, Option<usize>)>::new(); prob.num_teachers];
    let mut room_day_slots =
        vec![Vec::<(usize, Option<usize>)>::new(); prob.rooms.len() * num_days];

    for (i, a) in prob.assignments.iter().enumerate() {
        section_total_needed[a.section_idx] += 1;
        let Some(p) = placements[i] else { continue };
        let day = prob.days[p.day_idx];
        section_day_slots[a.section_idx * num_days + p.day_idx].push(p.slot_idx);
        if let Some(t_idx) = a.teacher_idx {
            teacher_entries[t_idx].push((day, p.slot_idx, a.lecture_group_idx));
        }
        if let Some(r_idx) = p.room_idx {
            room_day_slots[r_idx * num_days + p.day_idx].push((p.slot_idx, a.lecture_group_idx));
        }
    }
    for pin in &prob.pinned {
        section_total_needed[pin.section_idx] += 1;
        if let Some(&d_idx) = prob.day_to_idx.get(&pin.day) {
            section_day_slots[pin.section_idx * num_days + d_idx].push(pin.slot_idx);
            if let Some(r_idx) = pin.room_idx {
                room_day_slots[r_idx * num_days + d_idx].push((pin.slot_idx, None));
            }
        }
        if let Some(t_idx) = pin.teacher_idx {
            teacher_entries[t_idx].push((pin.day, pin.slot_idx, None));
        }
    }

    let total_teaching_slots = prob.teaching_slot_indices.len();
    for (sec_idx, &needed) in section_total_needed.iter().enumerate() {
        if needed > total_teaching_slots {
            let sid = &prob.section_ids[sec_idx];
            items.push(TimetableDiagnosticItem {
                code: "section_capacity_exceeded".into(),
                severity: "error".into(),
                entity_id: Some(sid.clone()),
                message: format!(
                    "Section {sid} requires {needed} periods but only {total_teaching_slots} teaching slots exist."
                ),
                message_ar: format!(
                    "الشعبة ({sid}) تتطلب {needed} حصة بينما المتاح {total_teaching_slots} حصة فقط."
                ),
            });
        }
        let mut sec_conflicts = 0i64;
        for d_idx in 0..num_days {
            let slots_in_day = &section_day_slots[sec_idx * num_days + d_idx];
            if slots_in_day.len() >= 2 {
                for i in 0..slots_in_day.len() {
                    for &s2 in &slots_in_day[i + 1..] {
                        if slots_overlap(&prob.slots[slots_in_day[i]], &prob.slots[s2]) {
                            sec_conflicts += 1;
                        }
                    }
                }
                let mut orders: Vec<usize> = slots_in_day
                    .iter()
                    .filter(|&&s| !prob.slots[s].is_break)
                    .map(|&s| prob.slots[s].teaching_order)
                    .collect();
                if orders.len() >= 2 {
                    orders.sort_unstable();
                    orders.dedup();
                    let span = orders.last().unwrap() - orders.first().unwrap() + 1;
                    section_gaps += (span - orders.len()) as i64;
                }
            }
        }
        if sec_conflicts > 0 {
            let sid = &prob.section_ids[sec_idx];
            items.push(TimetableDiagnosticItem {
                code: "section_double_booked".into(),
                severity: "error".into(),
                entity_id: Some(sid.clone()),
                message: format!("Section {sid} has {sec_conflicts} overlapping lesson(s)."),
                message_ar: format!("يوجد تعارض ({sec_conflicts}) في حصص الشعبة ({sid})."),
            });
        }
    }

    // 3. Teacher conflicts, quotas, and gaps
    for (t_idx, entries) in teacher_entries.iter().enumerate() {
        let tid = &prob.teacher_ids[t_idx];
        let rule = &prob.teacher_rules[t_idx];
        let mut t_conflicts = 0i64;
        for i in 0..entries.len() {
            let (d1, s1, lg1) = entries[i];
            for &(d2, s2, lg2) in &entries[i + 1..] {
                if lg1.is_some() && lg1 == lg2 {
                    continue;
                }
                if d1 == d2 && slots_overlap(&prob.slots[s1], &prob.slots[s2]) {
                    t_conflicts += 1;
                }
            }
        }
        if t_conflicts > 0 {
            items.push(TimetableDiagnosticItem {
                code: "teacher_double_booked".into(),
                severity: "error".into(),
                entity_id: Some(tid.clone()),
                message: format!("Teacher {tid} has {t_conflicts} overlapping lesson(s)."),
                message_ar: format!("يوجد تعارض ({t_conflicts}) في جدول المعلم ({tid})."),
            });
        }
        if let Some(max_w) = rule.max_weekly_hours {
            let total_count = entries.len() as i32;
            if prob.prefs.quota_unit == QuotaUnit::Periods && total_count > max_w {
                items.push(TimetableDiagnosticItem {
                    code: "teacher_weekly_quota_exceeded".into(),
                    severity: "error".into(),
                    entity_id: Some(tid.clone()),
                    message: format!(
                        "Teacher {tid} is assigned {total_count} periods, exceeding max_weekly_hours ({max_w})."
                    ),
                    message_ar: format!(
                        "نصاب المعلم ({tid}) هو {total_count} حصة، ويتجاوز الحد الأسبوعي ({max_w})."
                    ),
                });
            }
        }
        for &day in &prob.days {
            let mut orders: Vec<usize> = entries
                .iter()
                .filter(|&&(d, s, _)| d == day && !prob.slots[s].is_break)
                .map(|&(_, s, _)| prob.slots[s].teaching_order)
                .collect();
            if orders.len() >= 2 {
                orders.sort_unstable();
                orders.dedup();
                let span = orders.last().unwrap() - orders.first().unwrap() + 1;
                teacher_gaps += (span - orders.len()) as i64;
            }
        }
    }

    TimetableDiagnostics {
        is_feasible: score.is_feasible(),
        hard_conflicts: (-score.hard).max(0),
        soft_penalty: (-score.soft).max(0),
        section_gaps,
        teacher_gaps,
        items,
    }
}

pub fn solve_timetable(
    problem: &TimetableProblem,
    cancelled: &Arc<AtomicBool>,
    time_limit: Duration,
) -> TimetableSolution {
    let (prob, mut placements) = build_indexed_problem(problem);

    if prob.assignments.is_empty() || prob.teaching_slot_indices.is_empty() || prob.days.is_empty()
    {
        return TimetableSolution {
            job_id: problem.job_id.clone(),
            assignments: problem.assignments.clone(),
            score: Some(HardSoftScore::ZERO.to_string()),
            diagnostics: Some(TimetableDiagnostics {
                is_feasible: true,
                ..Default::default()
            }),
        };
    }

    let start = Instant::now();
    let mut rng = FastRng::new(prob.assignments.len() as u64 ^ 0x517C_C1B7_2722_0A95);
    let mut scratch = EvalScratch::new(&prob);

    // Order by MRV difficulty (smallest valid domain + lab + teacher load)
    let mut teacher_load = vec![0usize; prob.num_teachers];
    for a in &prob.assignments {
        if let Some(t) = a.teacher_idx {
            teacher_load[t] += 1;
        }
    }

    let mut order: Vec<usize> = (0..prob.assignments.len()).collect();
    order.sort_by(|&i, &j| {
        let ai = &prob.assignments[i];
        let aj = &prob.assignments[j];
        let score_difficulty = |a: &IndexedAssignment| -> i32 {
            let mut d = 200 - (a.valid_day_slots.len() as i32).min(200);
            if a.requires_lab {
                d += 50;
            }
            if let Some(t) = a.teacher_idx {
                d += teacher_load[t] as i32;
            }
            d
        };
        score_difficulty(aj).cmp(&score_difficulty(ai))
    });

    // Phase 1: MRV Greedy Construction
    greedy_place_unassigned(&prob, &order, &mut placements, &mut scratch, cancelled);

    let mut best_score = evaluate(&prob, &placements, &mut scratch);
    let mut best_placements = placements.clone();

    // Phase 2: Primary LAHC pass
    let n = prob.assignments.len();
    let primary_iters = (n * 1800).clamp(6_000, 140_000);
    run_lahc_pass(
        &prob,
        &mut placements,
        &mut best_placements,
        &mut best_score,
        &mut scratch,
        &mut rng,
        cancelled,
        start,
        time_limit,
        primary_iters,
    );

    // Phase 3: Ruin-and-Recreate restarts if any hard constraint remains violated
    let mut restart = 0usize;
    while best_score.hard < 0
        && restart < 4
        && !cancelled.load(Ordering::Relaxed)
        && start.elapsed() < time_limit
    {
        restart += 1;
        placements = best_placements.clone();
        let ruin_count = (n / 5).max(2).min(n);
        for _ in 0..ruin_count {
            let idx = rng.gen_range(n);
            placements[idx] = None;
        }
        greedy_place_unassigned(&prob, &order, &mut placements, &mut scratch, cancelled);
        run_lahc_pass(
            &prob,
            &mut placements,
            &mut best_placements,
            &mut best_score,
            &mut scratch,
            &mut rng,
            cancelled,
            start,
            time_limit,
            (n * 800).clamp(3_000, 50_000),
        );
    }

    let mut out_assignments: Vec<LessonAssignmentDto> = problem.assignments.clone();
    for (idx, a) in prob.assignments.iter().enumerate() {
        if let Some(p) = best_placements[idx] {
            let out = &mut out_assignments[a.orig_idx];
            out.day_of_week = Some(prob.days[p.day_idx]);
            out.time_slot_id = Some(prob.slots[p.slot_idx].id.clone());
            if let Some(r_idx) = p.room_idx {
                out.room_id = Some(prob.rooms[r_idx].id.clone());
            }
        }
    }

    let diagnostics = build_diagnostics(&prob, &best_placements, best_score);

    TimetableSolution {
        job_id: problem.job_id.clone(),
        assignments: out_assignments,
        score: Some(best_score.to_string()),
        diagnostics: Some(diagnostics),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_domain::entities::solver::{RoomDto, SolveMode, TimeSlotDto};

    fn make_slot(id: &str, num: i32, start: &str, end: &str, is_break: bool) -> TimeSlotDto {
        TimeSlotDto {
            id: id.into(),
            slot_number: num,
            start_time: start.into(),
            end_time: end.into(),
            is_break,
            applicable_days: None,
        }
    }

    fn make_assignment(
        id: &str,
        section: &str,
        subject: &str,
        teacher: &str,
        hour_index: i32,
    ) -> LessonAssignmentDto {
        LessonAssignmentDto {
            id: id.into(),
            section_subject_id: format!("{section}-{subject}"),
            section_id: section.into(),
            subject_id: subject.into(),
            teacher_id: teacher.into(),
            hour_index,
            requires_lab: None,
            is_core: Some(true),
            student_count: Some(25),
            home_room_id: None,
            lecture_group_id: None,
            allowed_days: None,
            consecutive_group_id: None,
            time_slot_id: None,
            day_of_week: None,
            room_id: None,
        }
    }

    #[test]
    fn solves_basic_timetable_without_conflicts() {
        let problem = TimetableProblem {
            job_id: "job-1".into(),
            org_id: "org-1".into(),
            period_id: "period-1".into(),
            mode: SolveMode::Full,
            time_slots: vec![
                make_slot("s1", 1, "08:00", "08:45", false),
                make_slot("s2", 2, "08:45", "09:30", false),
                make_slot("brk", 3, "09:30", "09:45", true),
                make_slot("s3", 4, "09:45", "10:30", false),
            ],
            rooms: vec![RoomDto {
                id: "r1".into(),
                name: "Room 1".into(),
                capacity: Some(30),
                room_type: "classroom".into(),
            }],
            assignments: vec![
                make_assignment("a1", "sec-1", "math", "t-1", 1),
                make_assignment("a2", "sec-1", "arab", "t-2", 1),
                make_assignment("a3", "sec-1", "sci", "t-1", 1),
            ],
            pinned_lessons: vec![],
            unavailable_slots: vec![],
            teacher_constraints: vec![],
            employment_type_rules: vec![],
            solver_preferences: SolverPreferencesDto::default(),
        };

        let cancelled = Arc::new(AtomicBool::new(false));
        let sol = solve_timetable(&problem, &cancelled, Duration::from_secs(2));
        let score = sol.score.as_deref().unwrap();
        assert!(score.starts_with("0hard/"), "expected 0hard, got {score}");
        assert!(sol.assignments.iter().all(|a| {
            a.time_slot_id.is_some()
                && a.time_slot_id.as_deref() != Some("brk")
                && a.day_of_week.is_some()
        }));
    }

    #[test]
    fn respects_teacher_allowed_days_and_lab_room() {
        let mut lab_lesson = make_assignment("a1", "sec-1", "chem", "t-1", 1);
        lab_lesson.requires_lab = Some(true);

        let problem = TimetableProblem {
            job_id: "job-2".into(),
            org_id: "org-1".into(),
            period_id: "period-1".into(),
            mode: SolveMode::Full,
            time_slots: vec![make_slot("s1", 1, "08:00", "08:45", false)],
            rooms: vec![
                RoomDto {
                    id: "r-class".into(),
                    name: "Class".into(),
                    capacity: Some(30),
                    room_type: "classroom".into(),
                },
                RoomDto {
                    id: "r-lab".into(),
                    name: "Lab".into(),
                    capacity: Some(30),
                    room_type: "laboratory".into(),
                },
            ],
            assignments: vec![lab_lesson],
            pinned_lessons: vec![],
            unavailable_slots: vec![],
            teacher_constraints: vec![TeacherConstraintDto {
                teacher_id: "t-1".into(),
                allowed_days: Some(vec![3]),
                ..Default::default()
            }],
            employment_type_rules: vec![],
            solver_preferences: SolverPreferencesDto::default(),
        };

        let cancelled = Arc::new(AtomicBool::new(false));
        let sol = solve_timetable(&problem, &cancelled, Duration::from_secs(2));
        assert_eq!(sol.score.as_deref(), Some("0hard/0soft"));
        assert_eq!(sol.assignments[0].day_of_week, Some(3));
        assert_eq!(sol.assignments[0].room_id.as_deref(), Some("r-lab"));
    }

    #[test]
    fn solves_dense_school_timetable_120_lessons_zero_hard_fast() {
        let time_slots = vec![
            make_slot("s1", 1, "08:00", "08:45", false),
            make_slot("s2", 2, "08:45", "09:30", false),
            make_slot("brk", 3, "09:30", "09:45", true),
            make_slot("s3", 4, "09:45", "10:30", false),
            make_slot("s4", 5, "10:30", "11:15", false),
            make_slot("s5", 6, "11:15", "12:00", false),
            make_slot("s6", 7, "12:00", "12:45", false),
        ];
        let rooms: Vec<RoomDto> = (1..=4)
            .map(|r| RoomDto {
                id: format!("r-{r}"),
                name: format!("Room {r}"),
                capacity: Some(35),
                room_type: "classroom".into(),
            })
            .collect();

        // 4 sections * 30 lessons/week = 120 lessons, 6 teachers (20 lessons each)
        let mut assignments = Vec::new();
        for sec in 1..=4 {
            for sub in 0..6 {
                let teacher = format!("t-{}", (sec + sub) % 6 + 1);
                for h in 0..5 {
                    assignments.push(make_assignment(
                        &format!("a-{sec}-{sub}-{h}"),
                        &format!("sec-{sec}"),
                        &format!("sub-{sub}"),
                        &teacher,
                        h,
                    ));
                }
            }
        }

        let problem = TimetableProblem {
            job_id: "stress-120".into(),
            org_id: "org-1".into(),
            period_id: "period-1".into(),
            mode: SolveMode::Full,
            time_slots,
            rooms,
            assignments,
            pinned_lessons: vec![],
            unavailable_slots: vec![],
            teacher_constraints: vec![],
            employment_type_rules: vec![],
            solver_preferences: SolverPreferencesDto::default(),
        };

        let t0 = Instant::now();
        let cancelled = Arc::new(AtomicBool::new(false));
        let sol = solve_timetable(&problem, &cancelled, Duration::from_secs(5));
        let elapsed = t0.elapsed();
        let score = sol.score.as_deref().unwrap();
        assert!(
            score.starts_with("0hard/"),
            "expected 0hard on 120-lesson timetable, got {score} in {elapsed:?}"
        );
        assert!(
            elapsed < Duration::from_secs(3),
            "expected fast solve (<3s), took {elapsed:?}"
        );
    }

    #[test]
    fn solves_home_room_combined_lecture_and_section_allowed_days() {
        let mut a1 = make_assignment("a1", "sec-1", "cs", "t-1", 1);
        a1.lecture_group_id = Some("lec-101".into());
        a1.allowed_days = Some(vec![2, 4]);
        a1.home_room_id = Some("r-main".into());

        let mut a2 = make_assignment("a2", "sec-2", "cs", "t-1", 1);
        a2.lecture_group_id = Some("lec-101".into());
        a2.allowed_days = Some(vec![2, 4]);
        a2.home_room_id = Some("r-main".into());

        let problem = TimetableProblem {
            job_id: "erp-1".into(),
            org_id: "org-1".into(),
            period_id: "period-1".into(),
            mode: SolveMode::Full,
            time_slots: vec![
                make_slot("s1", 1, "08:00", "08:45", false),
                make_slot("s2", 2, "08:45", "09:30", false),
            ],
            rooms: vec![
                RoomDto {
                    id: "r-other".into(),
                    name: "Other".into(),
                    capacity: Some(60),
                    room_type: "classroom".into(),
                },
                RoomDto {
                    id: "r-main".into(),
                    name: "Main Hall".into(),
                    capacity: Some(60),
                    room_type: "classroom".into(),
                },
            ],
            assignments: vec![a1, a2],
            pinned_lessons: vec![],
            unavailable_slots: vec![],
            teacher_constraints: vec![],
            employment_type_rules: vec![],
            solver_preferences: SolverPreferencesDto::default(),
        };

        let cancelled = Arc::new(AtomicBool::new(false));
        let sol = solve_timetable(&problem, &cancelled, Duration::from_secs(2));
        assert_eq!(sol.score.as_deref(), Some("0hard/0soft"));
        assert_eq!(
            sol.assignments[0].day_of_week,
            sol.assignments[1].day_of_week
        );
        assert_eq!(
            sol.assignments[0].time_slot_id,
            sol.assignments[1].time_slot_id
        );
        let day = sol.assignments[0].day_of_week.unwrap();
        assert!(day == 2 || day == 4, "expected day 2 or 4, got {day}");
        assert_eq!(sol.assignments[0].room_id.as_deref(), Some("r-main"));
        assert_eq!(sol.assignments[1].room_id.as_deref(), Some("r-main"));
    }

    #[test]
    fn day_specific_slots_have_zero_section_gaps_and_compact_schedule() {
        // Simulate real DB/frontend structure: 5 days x 6 periods = 30 distinct TimeSlot rows
        let mut time_slots = Vec::new();
        for day in [7, 1, 2, 3, 4] {
            for p in 1..=6 {
                time_slots.push(TimeSlotDto {
                    id: format!("d{day}-p{p}"),
                    slot_number: p,
                    start_time: format!("{:02}:00", 7 + p),
                    end_time: format!("{:02}:45", 7 + p),
                    is_break: false,
                    applicable_days: Some(vec![day]),
                });
            }
        }

        // 25 periods for sec-1 across 5 subjects (5 periods each) with 5 different teachers
        let mut assignments = Vec::new();
        for s_idx in 0..5 {
            for h in 0..5 {
                assignments.push(make_assignment(
                    &format!("a-{s_idx}-{h}"),
                    "sec-1",
                    &format!("subj-{s_idx}"),
                    &format!("t-{s_idx}"),
                    h,
                ));
            }
        }

        let problem = TimetableProblem {
            job_id: "day-specific-test".into(),
            org_id: "org-1".into(),
            period_id: "period-1".into(),
            mode: SolveMode::Full,
            time_slots,
            rooms: vec![RoomDto {
                id: "r-1".into(),
                name: "Room 1".into(),
                capacity: Some(35),
                room_type: "classroom".into(),
            }],
            assignments,
            pinned_lessons: vec![],
            unavailable_slots: vec![],
            teacher_constraints: vec![],
            employment_type_rules: vec![],
            solver_preferences: SolverPreferencesDto::default(),
        };

        let cancelled = Arc::new(AtomicBool::new(false));
        let sol = solve_timetable(&problem, &cancelled, Duration::from_secs(3));
        let diag = sol.diagnostics.expect("diagnostics should be present");
        assert!(
            diag.is_feasible,
            "expected feasible solution, got {:?}",
            sol.score
        );
        assert_eq!(
            diag.section_gaps, 0,
            "expected 0 section gaps, got {}",
            diag.section_gaps
        );
    }

    #[test]
    fn infeasible_teacher_quota_produces_clear_diagnostic() {
        let mut assignments = Vec::new();
        for h in 0..5 {
            assignments.push(make_assignment(
                &format!("a-{h}"),
                "sec-1",
                "math",
                "t-1",
                h,
            ));
        }

        let problem = TimetableProblem {
            job_id: "diag-test".into(),
            org_id: "org-1".into(),
            period_id: "period-1".into(),
            mode: SolveMode::Full,
            time_slots: vec![
                make_slot("s1", 1, "08:00", "08:45", false),
                make_slot("s2", 2, "08:45", "09:30", false),
            ],
            rooms: vec![RoomDto {
                id: "r-1".into(),
                name: "Room 1".into(),
                capacity: Some(30),
                room_type: "classroom".into(),
            }],
            assignments,
            pinned_lessons: vec![],
            unavailable_slots: vec![],
            teacher_constraints: vec![TeacherConstraintDto {
                teacher_id: "t-1".into(),
                max_weekly_hours: Some(3),
                ..Default::default()
            }],
            employment_type_rules: vec![],
            solver_preferences: SolverPreferencesDto::default(),
        };

        let cancelled = Arc::new(AtomicBool::new(false));
        let sol = solve_timetable(&problem, &cancelled, Duration::from_secs(1));
        let diag = sol.diagnostics.expect("diagnostics should be present");
        assert!(!diag.is_feasible);
        assert!(
            diag.items
                .iter()
                .any(|item| item.code == "teacher_weekly_quota_exceeded"),
            "expected teacher_weekly_quota_exceeded diagnostic, got {:?}",
            diag.items
        );
    }
}
