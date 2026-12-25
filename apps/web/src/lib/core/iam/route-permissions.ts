/**
 * Centralized module-level permission requirements for navigation and route gating.
 * All permission strings match `orbis_domain::iam::permission::Permission::as_str()`.
 */

export const MODULE_PERMISSIONS = {
  students: [
    "student:read",
    "student:create",
    "student:update",
    "student:write",
    "student:delete",
    "guardian:read",
    "enrollment:read",
  ],
  employees: [
    "employee:read",
    "employee:create",
    "employee:update",
    "employee:write",
    "employee:delete",
  ],
  academics: [
    "period:read",
    "section:read",
    "subject:read",
    "schedule:read",
    "assessment:read",
    "grade:read",
    "attendance:read",
    "behavior:read",
    "exam_session:read",
    "promotion:read",
  ],
  finance: ["finance:read", "finance:write", "finance:payment"],
  learning: [
    "lms:course:read",
    "lms:course:write",
    "lms:course:observe",
    "lms:grade:write",
    "lms:quiz:attempt",
    "lms:discussion:write",
    "lms:analytics:read",
  ],
  live: [
    "live:session:read",
    "live:session:manage",
    "live:session:join",
    "live:session:observe",
  ],
  templates: [
    "template:read",
    "template:write",
    "template:publish",
    "template:generate_single",
    "template:generate_batch",
  ],
  settings: [
    "organization:read",
    "organization:write",
    "user:read",
    "group:read",
    "org_unit:read",
    "period:read",
    "subject:read",
    "audit:read",
    "document:read",
  ],
} as const;
