package ai.orbis.solver.domain

import ai.timefold.solver.core.api.domain.lookup.PlanningId

class TimeSlot {
    @PlanningId
    var id: String = ""
    var slotNumber: Int = 0
    var slotOrderIndex: Int = 0
    var startTime: String = ""
    var endTime: String = ""
    var startMinuteOfDay: Int = 0
    var endMinuteOfDay: Int = 0
    var isBreak: Boolean = false
    var applicableDays: MutableSet<Int> = mutableSetOf()
}

class Room {
    @PlanningId
    var id: String = ""
    var name: String = ""
    var capacity: Int? = null
    var roomType: String = "classroom"
}

class TeacherRule {
    @PlanningId
    var teacherId: String = ""
    var allowedDays: Set<Int> = emptySet()
    var minSlotNumber: Int? = null
    var maxSlotNumber: Int? = null
    var preferLastSlots: Boolean = false
    var preferredPeriod: String? = null
    var maxWeeklyHours: Int? = null
    var minWeeklyHours: Int? = null
    var maxDailyHours: Int? = null
    var maxConsecutiveHours: Int? = null
}

class SolverConfigFact {
    var quotaUnit: String = "periods"
    var minimizeTeacherGaps: Boolean = true
    var minimizeSectionGaps: Boolean = true
    var spreadSubjectAcrossDays: Boolean = true
    var maxSameSubjectPerDay: Int = 1
    var enforceRoomTypeMatch: Boolean = true
    var preferCoreInMorning: Boolean = false
    var enforceRoomCapacity: Boolean = true
    var hasLabRoom: Boolean = false
    var minTeachingSlotNumber: Int = 1
    var maxTeachingSlotNumber: Int = 1
}
