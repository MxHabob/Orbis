package ai.orbis.solver.constraints

import ai.orbis.solver.domain.ExamAssignment
import ai.orbis.solver.domain.ExamRule
import ai.orbis.solver.domain.ExamUnavailableSlot
import ai.timefold.solver.core.api.score.buildin.hardsoft.HardSoftScore
import ai.timefold.solver.core.api.score.stream.Constraint
import ai.timefold.solver.core.api.score.stream.ConstraintCollectors
import ai.timefold.solver.core.api.score.stream.ConstraintFactory
import ai.timefold.solver.core.api.score.stream.ConstraintProvider
import ai.timefold.solver.core.api.score.stream.Joiners
import kotlin.math.abs

class ExamConstraintProvider : ConstraintProvider {
    override fun defineConstraints(factory: ConstraintFactory): Array<Constraint> = arrayOf(
        classConflict(factory),
        conflictGroupConflict(factory),
        unifiedGroupSameSlot(factory),
        maxExamsPerDayPerClass(factory),
        unavailableExamSlot(factory),
        parallelExamCapacity(factory),
        examSpacingPerClass(factory),
        preferCoreInMorning(factory),
    )

    private fun classConflict(factory: ConstraintFactory): Constraint =
        factory.forEach(ExamAssignment::class.java)
            .filter { it.slot != null }
            .join(
                factory.forEach(ExamAssignment::class.java).filter { it.slot != null },
                Joiners.lessThan(ExamAssignment::id, ExamAssignment::id),
                Joiners.equal(ExamAssignment::classId),
                Joiners.equal(ExamAssignment::slot),
            )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Class exam slot conflict")

    private fun conflictGroupConflict(factory: ConstraintFactory): Constraint =
        factory.forEachUniquePair(
            ExamAssignment::class.java,
            Joiners.equal(ExamAssignment::conflictGroupId),
            Joiners.filtering { a, b ->
                a.conflictGroupId != null && a.slot != null && b.slot != null && a.slot!!.date == b.slot!!.date
            },
        )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Conflict group date conflict")

    private fun unifiedGroupSameSlot(factory: ConstraintFactory): Constraint =
        factory.forEachUniquePair(
            ExamAssignment::class.java,
            Joiners.equal(ExamAssignment::unifyGroupId),
            Joiners.filtering { a, b ->
                !a.unifyGroupId.isNullOrBlank() && a.slot != null && b.slot != null && a.slot != b.slot
            },
        )
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Unified exam group must share the same slot")

    private fun maxExamsPerDayPerClass(factory: ConstraintFactory): Constraint =
        factory.forEach(ExamAssignment::class.java)
            .filter { it.slot != null }
            .groupBy(
                ExamAssignment::classId,
                { a -> a.slot!!.date },
                ConstraintCollectors.count(),
            )
            .join(ExamRule::class.java)
            .filter { _, _, count, rule -> count > rule.maxExamsPerDay }
            .penalize(HardSoftScore.ONE_HARD) { _, _, count, rule ->
                count - rule.maxExamsPerDay
            }
            .asConstraint("Max exams per day per class")

    private fun unavailableExamSlot(factory: ConstraintFactory): Constraint =
        factory.forEach(ExamAssignment::class.java)
            .filter { it.slot != null }
            .join(
                ExamUnavailableSlot::class.java,
                Joiners.equal({ a -> a.slot!!.date }, ExamUnavailableSlot::date),
            )
            .filter { assignment, unavail ->
                val periodMatch = unavail.period.isNullOrBlank() ||
                    unavail.period.equals(assignment.slot!!.period, ignoreCase = true)
                val classMatch = unavail.classId.isNullOrBlank() ||
                    unavail.classId == assignment.classId
                periodMatch && classMatch
            }
            .penalize(HardSoftScore.ONE_HARD)
            .asConstraint("Exam slot unavailable")

    private fun parallelExamCapacity(factory: ConstraintFactory): Constraint =
        factory.forEach(ExamAssignment::class.java)
            .filter { it.slot != null && (it.studentCount ?: 0) > 0 }
            .groupBy(
                { a -> a.slot!! },
                ConstraintCollectors.sum { a: ExamAssignment -> a.studentCount ?: 0 },
            )
            .join(ExamRule::class.java)
            .filter { _, totalStudents, rule ->
                rule.totalExamCapacity > 0 && totalStudents > rule.totalExamCapacity
            }
            .penalize(HardSoftScore.ONE_HARD) { _, totalStudents, rule ->
                totalStudents - rule.totalExamCapacity
            }
            .asConstraint("Parallel exam hall capacity exceeded")

    private fun examSpacingPerClass(factory: ConstraintFactory): Constraint =
        factory.forEachUniquePair(
            ExamAssignment::class.java,
            Joiners.equal(ExamAssignment::classId),
        )
            .filter { a, b -> a.slot != null && b.slot != null }
            .join(ExamRule::class.java)
            .filter { a, b, rule ->
                val minDays = rule.minDaysBetweenExams ?: return@filter false
                abs(a.slot!!.dayIndex - b.slot!!.dayIndex) < minDays
            }
            .penalize(HardSoftScore.ofSoft(8)) { a, b, rule ->
                val diff = abs(a.slot!!.dayIndex - b.slot!!.dayIndex).toInt()
                (rule.minDaysBetweenExams!! - diff).coerceAtLeast(1)
            }
            .asConstraint("Exam spacing per class")

    private fun preferCoreInMorning(factory: ConstraintFactory): Constraint =
        factory.forEach(ExamAssignment::class.java)
            .filter { it.isCore && it.slot != null && !it.slot!!.period.equals("morning", ignoreCase = true) }
            .join(ExamRule::class.java)
            .filter { _, rule -> rule.preferCoreInMorning }
            .penalize(HardSoftScore.ofSoft(4))
            .asConstraint("Prefer core exams in morning")
}
