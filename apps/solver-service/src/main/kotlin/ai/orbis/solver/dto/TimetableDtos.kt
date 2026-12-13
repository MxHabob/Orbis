package ai.orbis.solver.dto

import com.fasterxml.jackson.annotation.JsonAlias
import com.fasterxml.jackson.databind.PropertyNamingStrategies
import com.fasterxml.jackson.databind.annotation.JsonNaming
import io.quarkus.runtime.annotations.RegisterForReflection

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class TimetableProblemDto(
    val jobId: String,
    val orgId: String,
    val cycleId: String,
    val mode: String,
    val timeSlots: List<TimeSlotDto>,
    val rooms: List<RoomDto>,
    val assignments: List<LessonAssignmentDto>,
    val pinnedLessons: List<PinnedLessonDto> = emptyList(),
    val unavailableSlots: List<TeacherUnavailableDto> = emptyList(),
    val teacherConstraints: List<TeacherConstraintDto> = emptyList(),
    val employmentTypeRules: List<EmploymentTypeRuleDto> = emptyList(),
    val solverPreferences: SolverPreferencesDto = SolverPreferencesDto(),
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class TeacherConstraintDto @JvmOverloads constructor(
    val teacherId: String,
    val employmentType: String? = null,
    val allowedDays: List<Int>? = null,
    val minSlotNumber: Int? = null,
    val maxSlotNumber: Int? = null,
    val maxWeeklyHours: Int? = null,
    val minWeeklyHours: Int? = null,
    val maxDailyHours: Int? = null,
    val maxConsecutiveHours: Int? = null,
    val preferredPeriod: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class EmploymentTypeRuleDto @JvmOverloads constructor(
    val employmentType: String,
    val allowedDays: List<Int>? = null,
    val minSlotNumber: Int? = null,
    val maxSlotNumber: Int? = null,
    val preferLastSlots: Boolean = false,
    val maxWeeklyHours: Int? = null,
    val maxDailyHours: Int? = null,
    val maxConsecutiveHours: Int? = null,
    val preferredPeriod: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class SolverPreferencesDto @JvmOverloads constructor(
    val quotaUnit: String = "periods",
    val minimizeTeacherGaps: Boolean = true,
    val minimizeSectionGaps: Boolean = true,
    val spreadSubjectAcrossDays: Boolean = true,
    val maxSameSubjectPerDay: Int = 1,
    val enforceRoomTypeMatch: Boolean = true,
    val preferCoreInMorning: Boolean = false,
    val enforceRoomCapacity: Boolean = true,
    val defaultMaxDailyHours: Int? = null,
    val defaultMaxConsecutiveHours: Int? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class TeacherUnavailableDto(
    val teacherId: String,
    val dayOfWeek: Int,
    val timeSlotId: String,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class TimeSlotDto(
    val id: String,
    val slotNumber: Int,
    val startTime: String,
    val endTime: String,
    val isBreak: Boolean,
    val applicableDays: List<Int>? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class RoomDto(
    val id: String,
    val name: String,
    val capacity: Int? = null,
    val roomType: String,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class LessonAssignmentDto(
    val id: String,
    @JsonAlias("class_subject_id")
    val sectionSubjectId: String,
    @JsonAlias("class_id")
    val sectionId: String,
    val subjectId: String,
    val teacherId: String? = null,
    val hourIndex: Int,
    val requiresLab: Boolean? = null,
    val isCore: Boolean? = null,
    val studentCount: Int? = null,
    val timeSlotId: String? = null,
    val dayOfWeek: Int? = null,
    val roomId: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class PinnedLessonDto(
    val id: String,
    @JsonAlias("class_id")
    val sectionId: String,
    val teacherId: String? = null,
    val subjectId: String,
    @JsonAlias("class_subject_id")
    val sectionSubjectId: String,
    val timeSlotId: String,
    val dayOfWeek: Int,
    val roomId: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class SolveJobStatusDto(
    val jobId: String,
    val status: String,
    val score: String? = null,
    val bestSolution: TimetableSolutionDto? = null,
    val error: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class TimetableSolutionDto(
    val jobId: String,
    val assignments: List<LessonAssignmentDto>,
    val score: String? = null,
)

@RegisterForReflection
@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy::class)
data class SubmitResponseDto(
    val jobId: String,
    val accepted: Boolean,
)

@RegisterForReflection
enum class JobStatus { pending, running, completed, failed, cancelled }
