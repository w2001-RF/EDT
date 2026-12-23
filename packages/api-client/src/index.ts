// Typed HTTP client. `schema.d.ts` is GENERATED from the Rust API
// (`pnpm --filter @edt/api-client generate`): never edit it by hand.
import createClient from "openapi-fetch";
import type { components, paths } from "./schema";

export type { paths } from "./schema";
export type Schemas = components["schemas"];

export type Instance = Schemas["Instance"];
export type Teacher = Schemas["Teacher"];
export type Room = Schemas["Room"];
export type SchoolClass = Schemas["SchoolClass"];
export type Subject = Schemas["Subject"];
export type Lesson = Schemas["Lesson"];
export type Placement = Schemas["Placement"];
export type Slot = Schemas["Slot"];
export type Weekday = Schemas["Weekday"];
export type Timetable = Schemas["Timetable"];
export type VersionInfo = Schemas["VersionInfo"];
export type VersionView = Schemas["VersionView"];
export type Violation = Schemas["Violation"];
export type ConstraintSpec = Schemas["ConstraintSpec"];
export type GenerationReport = Schemas["GenerationReport"];
export type PlacementEdit = Schemas["PlacementEdit"];
export type CalendarView = Schemas["CalendarView"];
export type CalendarDay = Schemas["CalendarDay"];
export type DayKind = Schemas["DayKind"];
export type AnnualReport = Schemas["AnnualReport"];
export type VolumeLine = Schemas["VolumeLine"];
export type ExceptionalDay = Schemas["ExceptionalDay"];
export type HolidayConfirmation = Schemas["HolidayConfirmation"];
export type NewAbsence = Schemas["NewAbsence"];
export type Absence = Schemas["Absence"];
export type AbsenceStatus = Schemas["AbsenceStatus"];
export type AbsenceSummary = Schemas["AbsenceSummary"];
export type AbsenceDetail = Schemas["AbsenceDetail"];
export type SessionCover = Schemas["SessionCover"];
export type CoverOption = Schemas["CoverOption"];
export type Cover = Schemas["Cover"];
export type CoverChoice = Schemas["CoverChoice"];
export type PeriodRequest = Schemas["PeriodRequest"];
export type PeriodPlan = Schemas["PeriodPlan"];
export type SubstituteChoice = Schemas["SubstituteChoice"];
export type VersionDiff = Schemas["VersionDiff"];
export type TimetableDiff = Schemas["TimetableDiff"];
export type PlacementChange = Schemas["PlacementChange"];
export type SessionAt = Schemas["SessionAt"];
export type ApiErrorBody = Schemas["ApiErrorBody"];
export type Lang = Schemas["Lang"];
export type Strength = Schemas["Strength"];
export type HalfDay = Schemas["HalfDay"];
export type RecordedConstraint = Schemas["RecordedConstraint"];
export type StoredConstraint = Schemas["StoredConstraint"];
export type SchoolData = Schemas["SchoolData"];
export type ImportReport = Schemas["ImportReport"];
export type Conflict = Schemas["Conflict"];
export type WhatIfRequest = Schemas["WhatIfRequest"];
export type WhatIfResult = Schemas["WhatIfResult"];
export type WhatIfAdvice = Schemas["WhatIfAdvice"];
export type ConstraintProposal = Schemas["ConstraintProposal"];
export type Explanation = Schemas["Explanation"];
export type SubstituteAdvice = Schemas["SubstituteAdvice"];
export type Notification = Schemas["Notification"];
export type Health = Schemas["Health"];
export type TeacherWeek = Schemas["TeacherWeek"];
export type TeacherDay = Schemas["TeacherDay"];
export type TeacherSession = Schemas["TeacherSession"];
export type CoverRef = Schemas["CoverRef"];
export type CoverStatus = Schemas["CoverStatus"];
export type Proposal = Schemas["Proposal"];
export type ProposalAnswer = Schemas["ProposalAnswer"];
export type ProposalOutcome = Schemas["ProposalOutcome"];

export type ApiClient = ReturnType<typeof createApiClient>;

/** `baseUrl` is empty when the web app is served by the API itself. */
export function createApiClient(baseUrl = "", fetchImpl?: typeof fetch) {
  return createClient<paths>({ baseUrl, fetch: fetchImpl });
}

/** Error thrown by the helpers below, with the API's message. */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly body: ApiErrorBody | undefined,
  ) {
    super(body?.error ?? `HTTP ${status}`);
  }
}

/** Unwraps an openapi-fetch result or throws `ApiError`. */
export function unwrap<T>(result: { data?: T; error?: unknown; response: Response }): T {
  if (result.data === undefined || result.error !== undefined) {
    throw new ApiError(result.response.status, result.error as ApiErrorBody | undefined);
  }
  return result.data;
}
