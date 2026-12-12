package ai.orbis.solver.domain

import ai.timefold.solver.core.api.domain.entity.PlanningEntity
import ai.timefold.solver.core.api.domain.entity.PlanningPin
import ai.timefold.solver.core.api.domain.lookup.PlanningId
import ai.timefold.solver.core.api.domain.variable.PlanningVariable

class ExamTimeSlot {
    @PlanningId
    var id: String = ""
    var date: String = ""
    var dayIndex: Long = 0L
    var period: String = "" // "morning" or "afternoon"
}

class ExamRule {
    var maxExamsPerDay: Int = 2
    var minDaysBetweenExams: Int? = null
    var preferCoreInMorning: Boolean = false
    var totalExamCapacity: Int = 0
}

class ExamUnavailableSlot {
    @PlanningId
    var id: String = ""
    var date: String = ""
    var period: String? = null
    var classId: String? = null
}

@PlanningEntity
class ExamAssignment {
    @PlanningId
    var id: String = ""
    var examSubjectId: String = ""
    var subjectId: String = ""
    var classId: String = ""
    var conflictGroupId: Int? = null
    var unifyGroupId: String? = null
    var isCore: Boolean = false
    var studentCount: Int? = null

    @PlanningPin
    var pinned: Boolean = false

    @PlanningVariable
    var slot: ExamTimeSlot? = null
}
