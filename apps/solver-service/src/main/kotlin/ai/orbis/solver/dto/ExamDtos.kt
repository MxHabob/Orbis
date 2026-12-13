package ai.orbis.solver.dto

import com.fasterxml.jackson.annotation.JsonAlias
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.annotation.JsonNaming
import io.quarkus.runtime.annotations.RegisterForReflection

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class ExamRoomDto(
    val id: String,
    val name: String,
    val capacity: Int? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class ExamProblemDto(
    val jobId: String,
    val orgId: String,
    val examSessionId: String,
    val slots: List<ExamTimeSlotDto>,
    val rooms: List<ExamRoomDto> = emptyList(),
    val assignments: List<ExamAssignmentDto>,
    val maxExamsPerDay: Int = 2,
    val unavailableSlots: List<ExamUnavailableSlotDto> = emptyList(),
    val minDaysBetweenExams: Int? = null,
    val preferCoreInMorning: Boolean = false,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class ExamUnavailableSlotDto(
    val date: String,
    val period: String? = null,
    @JsonAlias("class_id")
    val sectionId: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class ExamTimeSlotDto(
    val id: String,
    val date: String,
    val period: String,
    val startTime: String? = null,
    val endTime: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class ExamAssignmentDto(
    val id: String,
    val examSubjectId: String,
    val subjectId: String,
    @JsonAlias("class_id")
    val sectionId: String,
    val conflictGroupId: Int? = null,
    val unifyGroupId: String? = null,
    val isCore: Boolean? = null,
    val studentCount: Int? = null,
    val pinned: Boolean? = null,
    val slotId: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class ExamSolutionDto(
    val jobId: String,
    val assignments: List<ExamAssignmentDto>,
    val score: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class ExamSolveJobStatusDto(
    val jobId: String,
    val status: String,
    val score: String? = null,
    val bestSolution: ExamSolutionDto? = null,
    val error: String? = null,
)
