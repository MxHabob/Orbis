package ai.orbis.solver.constraints

import ai.orbis.solver.domain.LessonAssignment
import ai.orbis.solver.domain.SolverConfigFact
import ai.orbis.solver.domain.TeacherRule
import ai.orbis.solver.domain.TeacherUnavailability
import ai.orbis.solver.domain.TimeSlot
import ai.timefold.solver.core.api.score.buildin.hardsoft.HardSoftScore
import ai.timefold.solver.core.api.score.stream.Constraint
import ai.timefold.solver.core.api.score.stream.ConstraintCollectors
import ai.timefold.solver.core.api.score.stream.ConstraintFactory
import ai.timefold.solver.core.api.score.stream.ConstraintProvider
import ai.timefold.solver.core.api.score.stream.Joiners

class TimetableConstraintProvider : ConstraintProvider {

    override fun defineConstraints(factory: ConstraintFactory): Array<Constraint> = arrayOf(
        // Hard constraints
        teacherConflict(factory),
        sectionConflict(factory),
        roomConflict(factory),
        noLessonDuringBreak(factory),
        unavailableSlotDay(factory),
        teacherUnavailableSlot(factory),
        teacherAllowedDays(factory),
        teacherSlotWindow(factory),
        teacherMaxWeeklyHours(factory),
        teacherMaxDailyHours(factory),
        labRoomRequired(factory),
        // Soft constraints (pedagogical & real-world quality)
        teacherMinWeeklyHours(factory),
        teacherMaxConsecutiveHours(factory),
        minimizeTeacherGaps(factory),
        minimizeSectionGaps(factory),
        spreadSubjectAcrossDays(factory),
        preferLastSlotsForRule(factory),
        preferEarlySlotsForRule(factory),
        preferCoreInMorning(factory),
        roomCapacityFit(factory),
    )

    // ── Hard Constraints ────────────────────────────────────────────────

    /**
     * Includes lessons where `room` (`nullable = true`) is `null` while ignoring
     * genuinely unscheduled lessons (`timeSlot == null || dayOfWeek == null`).
     */
    private fun scheduledLessons(factory: ConstraintFactory) =
        factory.forEachIncludingUnassigned(LessonAssignment::class.java)
            .filter { it.timeSlot != null && it.dayOfWeek != null }

    /**
     * Scheduled lessons that have an assigned teacher. Unassigned lessons
     * (`teacherId.isBlank()`) are still scheduled for section/room/slot
     * constraints, without creating phantom teacher conflicts against each other.
     */
    private fun scheduledLessonsWithTeacher(factory: ConstraintFactory) =
        scheduledLessons(factory)
            .filter { it.teacherId.isNotBlank() }

    private fun teacherConflict(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .join(
                scheduledLessonsWithTeacher(factory),
                Joiners.lessThan(LessonAssignment::id, LessonAssignment::id),
                Joiners.equal(LessonAssignment::teacherId, LessonAssignment::teacherId),
                Joiners.equal(LessonAssignment::dayOfWeek, LessonAssignment::dayOfWeek),
                Joiners.filtering { first, second -> overlaps(first, second) },
            )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Teacher conflict")

    private fun sectionConflict(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .join(
                scheduledLessons(factory),
                Joiners.lessThan(LessonAssignment::id, LessonAssignment::id),
                Joiners.equal(LessonAssignment::sectionId, LessonAssignment::sectionId),
                Joiners.equal(LessonAssignment::dayOfWeek, LessonAssignment::dayOfWeek),
                Joiners.filtering { first, second -> overlaps(first, second) },
            )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Section conflict")

    private fun roomConflict(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .filter { it.room != null }
            .join(
                scheduledLessons(factory).filter { it.room != null },
                Joiners.lessThan(LessonAssignment::id, LessonAssignment::id),
                Joiners.equal(LessonAssignment::room, LessonAssignment::room),
                Joiners.equal(LessonAssignment::dayOfWeek, LessonAssignment::dayOfWeek),
                Joiners.filtering { first, second -> overlaps(first, second) },
            )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Room conflict")

    private fun noLessonDuringBreak(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .filter { it.timeSlot?.isBreak == true }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("No lesson during break")

    private fun unavailableSlotDay(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .filter { assignment ->
                val slot = assignment.timeSlot ?: return@filter false
                val day = assignment.dayOfWeek ?: return@filter false
                day !in slot.applicableDays
            }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Time slot unavailable on selected day")

    private fun teacherUnavailableSlot(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .join(
                TeacherUnavailability::class.java,
                Joiners.equal(LessonAssignment::teacherId, TeacherUnavailability::teacherId),
                Joiners.equal(LessonAssignment::dayOfWeek, TeacherUnavailability::dayOfWeek),
                Joiners.filtering { assignment, unavail ->
                    overlaps(assignment.timeSlot, unavail.timeSlot)
                },
            )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Teacher unavailable")

    private fun teacherAllowedDays(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .join(
                TeacherRule::class.java,
                Joiners.equal(LessonAssignment::teacherId, TeacherRule::teacherId),
            )
            .filter { assignment, rule ->
                val day = assignment.dayOfWeek ?: return@filter false
                rule.allowedDays.isNotEmpty() && day !in rule.allowedDays
            }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Teacher allowed working days")

    private fun teacherSlotWindow(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .join(
                TeacherRule::class.java,
                Joiners.equal(LessonAssignment::teacherId, TeacherRule::teacherId),
            )
            .filter { assignment, rule ->
                val slotNum = assignment.timeSlot?.slotNumber ?: return@filter false
                (rule.minSlotNumber != null && slotNum < rule.minSlotNumber!!) ||
                    (rule.maxSlotNumber != null && slotNum > rule.maxSlotNumber!!)
            }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Teacher period window")

    private fun teacherMaxWeeklyHours(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .groupBy(
                LessonAssignment::teacherId,
                ConstraintCollectors.toList { a: LessonAssignment -> a.loadMinutes() },
            )
            .join(
                TeacherRule::class.java,
                Joiners.equal({ teacherId, _ -> teacherId }, TeacherRule::teacherId),
            )
            .join(SolverConfigFact::class.java)
            .filter { _, durations, rule, config ->
                val limit = rule.maxWeeklyHours ?: return@filter false
                excessLoad(durations, limit, config) > 0
            }
            .penalize(HardSoftScore.ONE_HARD) { _, durations, rule, config ->
                excessLoad(durations, rule.maxWeeklyHours!!, config)
            }
            .asConstraint("Teacher max weekly quota")

    private fun teacherMaxDailyHours(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .groupBy(
                LessonAssignment::teacherId,
                LessonAssignment::dayOfWeek,
                ConstraintCollectors.toList { a: LessonAssignment -> a.loadMinutes() },
            )
            .map { teacherId, _, durations -> teacherId to durations }
            .join(
                TeacherRule::class.java,
                Joiners.equal({ pair -> pair.first }, TeacherRule::teacherId),
            )
            .join(SolverConfigFact::class.java)
            .filter { pair, rule, config ->
                val limit = rule.maxDailyHours ?: return@filter false
                excessLoad(pair.second, limit, config) > 0
            }
            .penalize(HardSoftScore.ONE_HARD) { pair, rule, config ->
                excessLoad(pair.second, rule.maxDailyHours!!, config)
            }
            .asConstraint("Teacher max daily hours")

    private fun labRoomRequired(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .filter { it.requiresLab && it.room != null && !it.room!!.roomType.equals("laboratory", ignoreCase = true) }
            .join(SolverConfigFact::class.java)
            .filter { _, config -> config.enforceRoomTypeMatch && config.hasLabRoom }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Laboratory room required")

    // ── Soft Constraints ────────────────────────────────────────────────

    private fun teacherMinWeeklyHours(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .groupBy(
                LessonAssignment::teacherId,
                ConstraintCollectors.toList { a: LessonAssignment -> a.loadMinutes() },
            )
            .join(
                TeacherRule::class.java,
                Joiners.equal({ teacherId, _ -> teacherId }, TeacherRule::teacherId),
            )
            .join(SolverConfigFact::class.java)
            .filter { _, durations, rule, config ->
                val limit = rule.minWeeklyHours ?: return@filter false
                deficitLoad(durations, limit, config) > 0
            }
            .penalize(HardSoftScore.ofSoft(5)) { _, durations, rule, config ->
                deficitLoad(durations, rule.minWeeklyHours!!, config)
            }
            .asConstraint("Teacher min weekly quota")

    private fun teacherMaxConsecutiveHours(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .groupBy(
                LessonAssignment::teacherId,
                LessonAssignment::dayOfWeek,
                ConstraintCollectors.toList { a: LessonAssignment -> a.timeSlot!!.slotOrderIndex },
            )
            .join(
                TeacherRule::class.java,
                Joiners.equal({ teacherId, _, _ -> teacherId }, TeacherRule::teacherId),
            )
            .filter { _, _, slotIndices, rule ->
                val limit = rule.maxConsecutiveHours ?: return@filter false
                longestConsecutiveRun(slotIndices) > limit
            }
            .penalize(HardSoftScore.ofSoft(8)) { _, _, slotIndices, rule ->
                longestConsecutiveRun(slotIndices) - rule.maxConsecutiveHours!!
            }
            .asConstraint("Teacher max consecutive hours")

    private fun minimizeTeacherGaps(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .groupBy(
                LessonAssignment::teacherId,
                LessonAssignment::dayOfWeek,
                ConstraintCollectors.toList { a: LessonAssignment -> a.timeSlot!!.slotOrderIndex },
            )
            .join(SolverConfigFact::class.java)
            .filter { _, _, slotIndices, config ->
                config.minimizeTeacherGaps && countGaps(slotIndices) > 0
            }
            .penalize(HardSoftScore.ofSoft(6)) { _, _, slotIndices, _ ->
                countGaps(slotIndices)
            }
            .asConstraint("Minimize teacher daily gaps")

    private fun minimizeSectionGaps(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .groupBy(
                LessonAssignment::sectionId,
                LessonAssignment::dayOfWeek,
                ConstraintCollectors.toList { a: LessonAssignment -> a.timeSlot!!.slotOrderIndex },
            )
            .join(SolverConfigFact::class.java)
            .filter { _, _, slotIndices, config ->
                config.minimizeSectionGaps && countGaps(slotIndices) > 0
            }
            .penalize(HardSoftScore.ofSoft(10)) { _, _, slotIndices, _ ->
                countGaps(slotIndices)
            }
            .asConstraint("Minimize section daily gaps")

    private fun spreadSubjectAcrossDays(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .groupBy(
                LessonAssignment::sectionSubjectId,
                LessonAssignment::dayOfWeek,
                ConstraintCollectors.count(),
            )
            .join(SolverConfigFact::class.java)
            .filter { _, _, count, config ->
                config.spreadSubjectAcrossDays && count > config.maxSameSubjectPerDay
            }
            .penalize(HardSoftScore.ofSoft(12)) { _, _, count, config ->
                count - config.maxSameSubjectPerDay
            }
            .asConstraint("Spread subject across days")

    private fun preferLastSlotsForRule(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .join(
                TeacherRule::class.java,
                Joiners.equal(LessonAssignment::teacherId, TeacherRule::teacherId),
            )
            .filter { _, rule ->
                rule.preferLastSlots || rule.preferredPeriod.equals("late", ignoreCase = true)
            }
            .join(SolverConfigFact::class.java)
            .penalize(HardSoftScore.ofSoft(4)) { assignment, _, config ->
                (config.maxTeachingSlotNumber - assignment.timeSlot!!.slotNumber).coerceAtLeast(0)
            }
            .asConstraint("Prefer last periods for rule")

    private fun preferEarlySlotsForRule(factory: ConstraintFactory): Constraint =
        scheduledLessonsWithTeacher(factory)
            .join(
                TeacherRule::class.java,
                Joiners.equal(LessonAssignment::teacherId, TeacherRule::teacherId),
            )
            .filter { _, rule ->
                rule.preferredPeriod.equals("early", ignoreCase = true)
            }
            .join(SolverConfigFact::class.java)
            .penalize(HardSoftScore.ofSoft(4)) { assignment, _, config ->
                (assignment.timeSlot!!.slotNumber - config.minTeachingSlotNumber).coerceAtLeast(0)
            }
            .asConstraint("Prefer early periods for rule")

    private fun preferCoreInMorning(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .filter { it.isCore }
            .join(SolverConfigFact::class.java)
            .filter { _, config -> config.preferCoreInMorning }
            .penalize(HardSoftScore.ofSoft(2)) { assignment, _ ->
                assignment.timeSlot!!.slotOrderIndex
            }
            .asConstraint("Prefer core subjects in morning")

    private fun roomCapacityFit(factory: ConstraintFactory): Constraint =
        scheduledLessons(factory)
            .filter { assignment ->
                val cap = assignment.room?.capacity ?: return@filter false
                val students = assignment.studentCount ?: return@filter false
                students > cap
            }
            .join(SolverConfigFact::class.java)
            .filter { _, config -> config.enforceRoomCapacity }
            .penalize(HardSoftScore.ofSoft(15))
            .asConstraint("Room capacity fit")

    // ── Helpers ─────────────────────────────────────────────────────────

    private fun LessonAssignment.loadMinutes(): Int {
        val slot = timeSlot ?: return 0
        return (slot.endMinuteOfDay - slot.startMinuteOfDay).coerceAtLeast(0)
    }

    private fun excessLoad(durations: List<Int>, limit: Int, config: SolverConfigFact): Int {
        if (!config.quotaUnit.equals("clock_hours", ignoreCase = true)) {
            return (durations.size - limit).coerceAtLeast(0)
        }
        val excessMinutes = durations.sum() - (limit * 60)
        return if (excessMinutes > 0) (excessMinutes + 59) / 60 else 0
    }

    private fun deficitLoad(durations: List<Int>, limit: Int, config: SolverConfigFact): Int {
        if (!config.quotaUnit.equals("clock_hours", ignoreCase = true)) {
            return (limit - durations.size).coerceAtLeast(0)
        }
        val deficitMinutes = (limit * 60) - durations.sum()
        return if (deficitMinutes > 0) (deficitMinutes + 59) / 60 else 0
    }

    private fun countGaps(slotIndices: List<Int>): Int {
        if (slotIndices.size <= 1) return 0
        var minIdx = Int.MAX_VALUE
        var maxIdx = Int.MIN_VALUE
        val unique = HashSet<Int>(slotIndices.size)
        for (idx in slotIndices) {
            if (idx < minIdx) minIdx = idx
            if (idx > maxIdx) maxIdx = idx
            unique.add(idx)
        }
        return (maxIdx - minIdx + 1 - unique.size).coerceAtLeast(0)
    }

    private fun longestConsecutiveRun(slotIndices: List<Int>): Int {
        if (slotIndices.isEmpty()) return 0
        val sorted = slotIndices.distinct().sorted()
        var longest = 1
        var current = 1
        for (i in 1 until sorted.size) {
            if (sorted[i] == sorted[i - 1] + 1) {
                current++
                if (current > longest) longest = current
            } else {
                current = 1
            }
        }
        return longest
    }

    private fun overlaps(first: LessonAssignment, second: LessonAssignment): Boolean {
        return overlaps(first.timeSlot, second.timeSlot)
    }

    private fun overlaps(firstSlot: TimeSlot?, secondSlot: TimeSlot?): Boolean {
        if (firstSlot == null || secondSlot == null) return false
        return firstSlot.startMinuteOfDay < secondSlot.endMinuteOfDay &&
            secondSlot.startMinuteOfDay < firstSlot.endMinuteOfDay
    }
}
