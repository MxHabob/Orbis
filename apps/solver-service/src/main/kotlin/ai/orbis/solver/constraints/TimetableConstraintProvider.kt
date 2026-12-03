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

    private fun teacherConflict(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .join(
                LessonAssignment::class.java,
                Joiners.lessThan(LessonAssignment::id, LessonAssignment::id),
                Joiners.equal(LessonAssignment::teacherId, LessonAssignment::teacherId),
                Joiners.equal(LessonAssignment::dayOfWeek, LessonAssignment::dayOfWeek),
                Joiners.filtering { first, second -> overlaps(first, second) },
            )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Teacher conflict")

    private fun sectionConflict(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .join(
                LessonAssignment::class.java,
                Joiners.lessThan(LessonAssignment::id, LessonAssignment::id),
                Joiners.equal(LessonAssignment::sectionId, LessonAssignment::sectionId),
                Joiners.equal(LessonAssignment::dayOfWeek, LessonAssignment::dayOfWeek),
                Joiners.filtering { first, second -> overlaps(first, second) },
            )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Section conflict")

    private fun roomConflict(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .filter { it.room != null }
            .join(
                factory.forEach(LessonAssignment::class.java).filter { it.room != null },
                Joiners.lessThan(LessonAssignment::id, LessonAssignment::id),
                Joiners.equal(LessonAssignment::room, LessonAssignment::room),
                Joiners.equal(LessonAssignment::dayOfWeek, LessonAssignment::dayOfWeek),
                Joiners.filtering { first, second -> overlaps(first, second) },
            )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Room conflict")

    private fun noLessonDuringBreak(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .filter { it.timeSlot?.isBreak == true }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("No lesson during break")

    private fun unavailableSlotDay(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .filter { assignment ->
                val slot = assignment.timeSlot ?: return@filter false
                val day = assignment.dayOfWeek ?: return@filter false
                day !in slot.applicableDays
            }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Time slot unavailable on selected day")

    private fun teacherUnavailableSlot(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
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
        factory.forEach(LessonAssignment::class.java)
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
        factory.forEach(LessonAssignment::class.java)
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
        factory.forEach(LessonAssignment::class.java)
            .groupBy(LessonAssignment::teacherId, ConstraintCollectors.count())
            .join(
                TeacherRule::class.java,
                Joiners.equal({ teacherId, _ -> teacherId }, TeacherRule::teacherId),
            )
            .filter { _, count, rule ->
                rule.maxWeeklyHours != null && count > rule.maxWeeklyHours!!
            }
            .penalize(HardSoftScore.ONE_HARD) { _, count, rule ->
                count - rule.maxWeeklyHours!!
            }
            .asConstraint("Teacher max weekly quota")

    private fun teacherMaxDailyHours(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .filter { it.dayOfWeek != null }
            .groupBy(
                LessonAssignment::teacherId,
                LessonAssignment::dayOfWeek,
                ConstraintCollectors.count(),
            )
            .join(
                TeacherRule::class.java,
                Joiners.equal({ teacherId, _, _ -> teacherId }, TeacherRule::teacherId),
            )
            .filter { _, _, count, rule ->
                rule.maxDailyHours != null && count > rule.maxDailyHours!!
            }
            .penalize(HardSoftScore.ONE_HARD) { _, _, count, rule ->
                count - rule.maxDailyHours!!
            }
            .asConstraint("Teacher max daily hours")

    private fun labRoomRequired(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .filter { it.requiresLab && it.room != null && !it.room!!.roomType.equals("laboratory", ignoreCase = true) }
            .join(SolverConfigFact::class.java)
            .filter { _, config -> config.enforceRoomTypeMatch && config.hasLabRoom }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Laboratory room required")

    // ── Soft Constraints ────────────────────────────────────────────────

    private fun teacherMinWeeklyHours(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .groupBy(LessonAssignment::teacherId, ConstraintCollectors.count())
            .join(
                TeacherRule::class.java,
                Joiners.equal({ teacherId, _ -> teacherId }, TeacherRule::teacherId),
            )
            .filter { _, count, rule ->
                rule.minWeeklyHours != null && count < rule.minWeeklyHours!!
            }
            .penalize(HardSoftScore.ofSoft(5)) { _, count, rule ->
                rule.minWeeklyHours!! - count
            }
            .asConstraint("Teacher min weekly quota")

    private fun teacherMaxConsecutiveHours(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
            .filter { it.dayOfWeek != null && it.timeSlot != null }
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
        factory.forEach(LessonAssignment::class.java)
            .filter { it.dayOfWeek != null && it.timeSlot != null }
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
        factory.forEach(LessonAssignment::class.java)
            .filter { it.dayOfWeek != null && it.timeSlot != null }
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
        factory.forEach(LessonAssignment::class.java)
            .filter { it.dayOfWeek != null }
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
        factory.forEach(LessonAssignment::class.java)
            .filter { it.timeSlot != null }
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
        factory.forEach(LessonAssignment::class.java)
            .filter { it.timeSlot != null }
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
        factory.forEach(LessonAssignment::class.java)
            .filter { it.isCore && it.timeSlot != null }
            .join(SolverConfigFact::class.java)
            .filter { _, config -> config.preferCoreInMorning }
            .penalize(HardSoftScore.ofSoft(2)) { assignment, _ ->
                assignment.timeSlot!!.slotOrderIndex
            }
            .asConstraint("Prefer core subjects in morning")

    private fun roomCapacityFit(factory: ConstraintFactory): Constraint =
        factory.forEach(LessonAssignment::class.java)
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
