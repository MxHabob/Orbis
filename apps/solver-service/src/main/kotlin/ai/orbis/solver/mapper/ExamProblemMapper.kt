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

    fun validate(problem: ExamProblemDto) {
        require(problem.jobId.isNotBlank()) { "job_id is required" }
        require(problem.orgId.isNotBlank()) { "org_id is required" }
        require(problem.examSessionId.isNotBlank()) { "exam_session_id is required" }
        require(problem.slots.isNotEmpty()) { "At least one exam slot is required" }

        val slotIds = problem.slots.map { it.id }
        require(slotIds.all { it.isNotBlank() } && slotIds.distinct().size == slotIds.size) {
            "Exam slot IDs must be non-empty and unique"
        }
        val slotIdSet = slotIds.toSet()
        for (slot in problem.slots) {
            runCatching { LocalDate.parse(slot.date) }.getOrElse {
                throw IllegalArgumentException("Invalid exam slot date: ${slot.id}")
            }
            require(slot.period.isNotBlank()) { "Exam slot period is required: ${slot.id}" }
        }

        require(problem.assignments.isNotEmpty()) {
            "At least one exam assignment is required"
        }
        val assignmentIds = problem.assignments.map { it.id }
        require(assignmentIds.all { it.isNotBlank() } && assignmentIds.distinct().size == assignmentIds.size) {
            "Exam assignment IDs must be non-empty and unique"
        }
        for (assignment in problem.assignments) {
            require(assignment.examSubjectId.isNotBlank() &&
                assignment.subjectId.isNotBlank() &&
                assignment.sectionId.isNotBlank()
            ) { "Each exam assignment must include exam_subject_id, subject_id, and section_id" }
            if (assignment.pinned == true && assignment.slotId != null) {
                require(assignment.slotId in slotIdSet) {
                    "Pinned exam assignment references an unknown slot: ${assignment.slotId}"
                }
            }
        }
    }

    fun toSolution(problem: ExamProblemDto, schedule: ExamSchedule): ExamSolutionDto {
        val mapped = schedule.assignments.map { toDto(it) }
        return ExamSolutionDto(
            jobId = problem.jobId,
            assignments = mapped,
            score = schedule.score?.toString(),
        )
    }

    fun toSchedule(problem: ExamProblemDto): ExamSchedule {
        validate(problem)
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
                unifyGroupId = dto.unifyGroupId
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
        unifyGroupId = entity.unifyGroupId,
        isCore = entity.isCore,
        pinned = entity.pinned,
        slotId = entity.slot?.id,
    )
}
