package ai.orbis.solver.mapper

import ai.orbis.solver.domain.ExamAssignment
import ai.orbis.solver.domain.ExamRule
import ai.orbis.solver.domain.ExamSchedule
import ai.orbis.solver.domain.ExamTimeSlot
import ai.orbis.solver.domain.ExamUnavailableSlot
import ai.orbis.solver.dto.ExamAssignmentDto
import ai.orbis.solver.dto.ExamProblemDto
import ai.orbis.solver.dto.ExamSolutionDto
import java.time.LocalDate

object ExamProblemMapper {

    fun toSolution(problem: ExamProblemDto, schedule: ExamSchedule): ExamSolutionDto {
        val mapped = schedule.assignments.map { toDto(it) }
        return ExamSolutionDto(
            jobId = problem.jobId,
            assignments = mapped,
            score = schedule.score?.toString(),
        )
    }

    fun toSchedule(problem: ExamProblemDto): ExamSchedule {
        val slotById = problem.slots.associate { dto ->
            val parsedDayIndex = runCatching { LocalDate.parse(dto.date).toEpochDay() }.getOrDefault(0L)
            dto.id to ExamTimeSlot().apply {
                id = dto.id
                date = dto.date
                dayIndex = parsedDayIndex
                period = dto.period
            }
        }

        val assignmentsList = problem.assignments.map { dto ->
            ExamAssignment().apply {
                id = dto.id
                examSubjectId = dto.examSubjectId
                subjectId = dto.subjectId
                classId = dto.sectionId
                conflictGroupId = dto.conflictGroupId
                isCore = dto.isCore ?: false
                studentCount = dto.studentCount
                pinned = dto.pinned == true && dto.slotId != null && slotById.containsKey(dto.slotId)
                slot = dto.slotId?.let { slotById[it] }
            }
        }

        val rule = ExamRule().apply {
            maxExamsPerDay = problem.maxExamsPerDay.coerceAtLeast(1)
            minDaysBetweenExams = problem.minDaysBetweenExams?.coerceAtLeast(1)
            preferCoreInMorning = problem.preferCoreInMorning
            totalExamCapacity = problem.rooms.sumOf { (it.capacity ?: 0).coerceAtLeast(0) }
        }

        val unavailable = problem.unavailableSlots.mapIndexed { index, dto ->
            ExamUnavailableSlot().apply {
                id = "${dto.date}-${dto.period ?: "*"}-${dto.sectionId ?: "*"}-$index"
                date = dto.date
                period = dto.period
                classId = dto.sectionId
            }
        }

        return ExamSchedule().apply {
            jobId = problem.jobId
            slots = slotById.values.toList()
            assignments = assignmentsList
            unavailableSlots = unavailable
            examRule = rule
        }
    }

    private fun toDto(entity: ExamAssignment): ExamAssignmentDto = ExamAssignmentDto(
        id = entity.id,
        examSubjectId = entity.examSubjectId,
        subjectId = entity.subjectId,
        sectionId = entity.classId,
        conflictGroupId = entity.conflictGroupId,
        isCore = entity.isCore,
        pinned = entity.pinned,
        slotId = entity.slot?.id,
    )
}
