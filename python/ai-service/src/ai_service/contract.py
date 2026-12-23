# Generated from packages/api-client/openapi.json by python/generate_contract.py.
# Do not edit: change the Rust types, then regenerate.

from __future__ import annotations

from datetime import date as date_aliased
from typing import Annotated, Any, Literal

from pydantic import AwareDatetime, BaseModel, Field, RootModel


class AbsenceId(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class AbsenceStatus(RootModel[Literal['to_cover', 'period_created', 'covered']]):
    root: Literal['to_cover', 'period_created', 'covered']


class ApiErrorBody(BaseModel):
    detail: Annotated[
        dict[str, Any] | None,
        Field(
            description='Structured detail for solver errors (conflicting lessons and constraints).'
        ),
    ] = None
    error: str


class CatalogEntry(BaseModel):
    id: Annotated[int, Field(ge=0)]
    name: str


class ClassId(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class Constraint(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class ConstraintId(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class CoverStatus(RootModel[Literal['proposed', 'accepted']]):
    root: Annotated[
        Literal['proposed', 'accepted'],
        Field(description='Where a cover stands with the teacher who takes it.'),
    ]


class DayKind(
    RootModel[
        Literal[
            'outside_year',
            'sunday',
            'staggered_start',
            'break',
            'public_holiday',
            'provisional_holiday',
            'exceptional',
            'teaching',
            'ramadan_teaching',
        ]
    ]
):
    root: Annotated[
        Literal[
            'outside_year',
            'sunday',
            'staggered_start',
            'break',
            'public_holiday',
            'provisional_holiday',
            'exceptional',
            'teaching',
            'ramadan_teaching',
        ],
        Field(
            description='Classification of a single date, as drawn in the annual timeline.'
        ),
    ]


class ExceptionalDay(BaseModel):
    date: date_aliased
    label: str


class Explanation(BaseModel):
    suggestions: Annotated[
        list[str],
        Field(
            description='Changes that would make the week feasible, most promising first.'
        ),
    ]
    text: str


class GenerateOptions(BaseModel):
    time_limit_s: Annotated[
        int | None,
        Field(description='Solver time limit in seconds (default 60).', ge=0),
    ] = None


class HalfDay(RootModel[Literal['morning', 'afternoon']]):
    root: Literal['morning', 'afternoon']


class Health(BaseModel):
    assistant: Annotated[bool, Field(description='The AI assistant is configured.')]
    cache: Annotated[str, Field(description='`memory`, `redis` or `disabled`.')]
    solver: str
    status: str


class HolidayConfirmation(BaseModel):
    label: Annotated[
        str, Field(description='Label of the provisional holiday, e.g. "Aïd Al-Fitr".')
    ]
    shift_days: Annotated[
        int,
        Field(
            description='Days between the provisional and the official date (-3 to 3).'
        ),
    ]


class ImportReport(BaseModel):
    absences_removed: Annotated[int, Field(ge=0)]
    classes: Annotated[int, Field(ge=0)]
    constraints: Annotated[int, Field(ge=0)]
    lessons: Annotated[int, Field(ge=0)]
    rooms: Annotated[int, Field(ge=0)]
    subjects: Annotated[int, Field(ge=0)]
    teachers: Annotated[int, Field(ge=0)]
    versions_removed: Annotated[
        int,
        Field(
            description='Timetable versions and absences removed with the old data.',
            ge=0,
        ),
    ]


class Lang(RootModel[Literal['fr', 'ar']]):
    root: Annotated[
        Literal['fr', 'ar'], Field(description="Language of the assistant's answers.")
    ]


class LessonId(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class Period(BaseModel):
    first: date_aliased
    last: date_aliased


class ProposalAnswer(BaseModel):
    absence: AbsenceId
    accept: bool
    date: date_aliased
    lesson: LessonId


class ProposeConstraintRequest(BaseModel):
    lang: Lang | None = None
    text: str


class ReplanStrategy(
    RootModel[Literal['same_slots', 'moved_absent_lessons', 'minimal_change']]
):
    root: Annotated[
        Literal['same_slots', 'moved_absent_lessons', 'minimal_change'],
        Field(
            description='How the period version was obtained, from least to most disruptive.'
        ),
    ]


class RoomId(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class RoomKind(
    RootModel[
        Literal[
            'classroom',
            'physics_lab',
            'science_lab',
            'computer_room',
            'sports_field',
            'gym',
        ]
    ]
):
    root: Literal[
        'classroom',
        'physics_lab',
        'science_lab',
        'computer_room',
        'sports_field',
        'gym',
    ]


class SchoolClass(BaseModel):
    code: Annotated[
        str, Field(description='Short code shown in the UI, e.g. `"1AC-A"`.')
    ]
    id: ClassId
    size: Annotated[int, Field(ge=0)]


class SlotStart(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class SolveStats(BaseModel):
    backend: str
    elapsed_ms: Annotated[int, Field(ge=0)]
    optimal: Annotated[
        bool, Field(description='True when the solver proved the penalty is minimal.')
    ]
    soft_penalty: Annotated[
        int,
        Field(
            description='Weighted sum of soft-constraint penalties (0 when not optimised).',
            ge=0,
        ),
    ]


class Hard(BaseModel):
    kind: Literal['hard']


class Soft(BaseModel):
    kind: Literal['soft']
    weight: Annotated[int, Field(ge=0)]


class Strength(RootModel[Hard | Soft]):
    root: Annotated[
        Hard | Soft,
        Field(
            description='Hard constraints must hold; soft ones carry a penalty weight.'
        ),
    ]


class SubjectId(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class SubstituteChoice2(BaseModel):
    kind: Literal['new']
    name: str


class TeacherId(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class TeacherOverride(BaseModel):
    lesson: LessonId
    teacher: TeacherId


class VersionId(RootModel[int]):
    root: Annotated[int, Field(ge=0)]


class VersionStatus(RootModel[Literal['draft', 'validated']]):
    root: Annotated[
        Literal['draft', 'validated'],
        Field(
            description='A draft can still be edited (moves, pins); a validated version is frozen.'
        ),
    ]


class Violation1(BaseModel):
    lesson: LessonId
    type: Literal['UnknownLesson']


class Violation2(BaseModel):
    lesson: LessonId
    room: RoomId
    type: Literal['UnknownRoom']


class Violation3(BaseModel):
    lesson: LessonId
    type: Literal['NotPlaced']


class Violation4(BaseModel):
    lesson: LessonId
    type: Literal['PlacedTwice']


class Violation9(BaseModel):
    lesson: LessonId
    room: RoomId
    type: Literal['WrongRoomKind']


class Violation10(BaseModel):
    capacity: Annotated[int, Field(ge=0)]
    lesson: LessonId
    room: RoomId
    students: Annotated[int, Field(ge=0)]
    type: Literal['RoomTooSmall']


class Violation11(BaseModel):
    lesson: LessonId
    teacher: TeacherId
    type: Literal['TeacherNotQualified']


class Violation13(BaseModel):
    hours: Annotated[int, Field(ge=0)]
    max: Annotated[int, Field(ge=0)]
    teacher: TeacherId
    type: Literal['TeacherOverloaded']


class VolumeLine(BaseModel):
    class_: Annotated[ClassId, Field(alias='class')]
    lost_absences: Annotated[
        int, Field(description='Lost to absences without a qualified substitute.', ge=0)
    ]
    lost_exceptional: Annotated[
        int, Field(description='Lost to days off decided by the school.', ge=0)
    ]
    lost_holidays: Annotated[
        int, Field(description='Lost to confirmed public holidays.', ge=0)
    ]
    lost_provisional: Annotated[
        int, Field(description='Lost to lunar holidays not confirmed yet.', ge=0)
    ]
    lost_ramadan: Annotated[
        int, Field(description='Lost to the shortened Ramadan slots.', ge=0)
    ]
    nominal_minutes: Annotated[
        int,
        Field(
            description='Weekly volume times every school week (holidays included).',
            ge=0,
        ),
    ]
    planned_minutes: Annotated[int, Field(description='Really taught.', ge=0)]
    subject: SubjectId
    target_minutes: Annotated[
        int,
        Field(description='Official target if known, else the nominal volume.', ge=0),
    ]


class Weekday(RootModel[Literal['MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT']]):
    root: Annotated[
        Literal['MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT'],
        Field(description='School days. Sunday is never a teaching day.'),
    ]


class WhatIfSummary(BaseModel):
    text: str


class Absence(BaseModel):
    first: date_aliased
    id: AbsenceId
    instructions: str | None = None
    last: date_aliased
    reason: str | None = None
    status: AbsenceStatus
    teacher: TeacherId
    version: VersionId | None = None


class AbsenceSummary(Absence):
    covered: Annotated[int, Field(ge=0)]
    sessions: Annotated[
        int,
        Field(
            description='Sessions of the teacher on the teaching days of the absence.',
            ge=0,
        ),
    ]
    suggest_period: Annotated[
        bool,
        Field(
            description='Long enough to suggest a period version rather than session covers.'
        ),
    ]
    teacher_name: str


class AnnualReport(BaseModel):
    lines: Annotated[
        list[VolumeLine],
        Field(
            description='Per class and subject: target, planned, and lost hours by cause.'
        ),
    ]
    period_versions: Annotated[
        list[VersionId],
        Field(description='Validated period versions used for their dates.'),
    ]
    sessions: Annotated[int, Field(ge=0)]
    teaching_days: Annotated[int, Field(ge=0)]
    version: Annotated[
        VersionId, Field(description='Base week unfolded over the year.')
    ]


class CalendarDay(BaseModel):
    date: date_aliased
    kind: DayKind
    label: str | None = None


class CalendarView(BaseModel):
    days: list[CalendarDay]
    first_day: date_aliased
    last_day: date_aliased
    name: str
    provisional: Annotated[
        list[str], Field(description='Lunar holidays still to confirm (labels).')
    ]


class CatalogTeacher(BaseModel):
    id: TeacherId
    name: str
    subjects: list[str]


class Conflict(BaseModel):
    constraints: Annotated[
        list[Constraint],
        Field(
            description='Indexes in `WhatIfResult::constraints` of the constraints involved.'
        ),
    ]
    lessons: Annotated[
        list[LessonId], Field(description='Lessons that cannot all be placed together.')
    ]
    reason: str


class ConflictFacts(BaseModel):
    constraints: Annotated[list[str], Field(description='School constraints involved.')]
    context: Annotated[
        list[str],
        Field(
            description="Resources those lessons compete for (rooms, teachers' hours)."
        ),
    ]
    lang: Lang
    lessons: Annotated[
        list[str],
        Field(
            description='Lessons that cannot all be placed (class, size, subject, teacher,\nlength, room kind).'
        ),
    ]
    reason: Annotated[str, Field(description="The solver's own summary.")]


class TeacherUnavailable(BaseModel):
    day: Weekday
    half_day: HalfDay | None = None
    strength: Strength
    teacher: TeacherId
    type: Literal['TeacherUnavailable']


class SubjectInMorning(BaseModel):
    strength: Strength
    subject: SubjectId
    type: Literal['SubjectInMorning']


class MaxDailyHours(BaseModel):
    class_: Annotated[ClassId, Field(alias='class')]
    max: Annotated[int, Field(ge=0)]
    strength: Strength
    subject: SubjectId
    type: Literal['MaxDailyHours']


class TeacherMaxGaps(BaseModel):
    max_per_week: Annotated[int, Field(ge=0)]
    strength: Strength
    teacher: TeacherId
    type: Literal['TeacherMaxGaps']


class ConstraintSpec(
    RootModel[TeacherUnavailable | SubjectInMorning | MaxDailyHours | TeacherMaxGaps]
):
    root: TeacherUnavailable | SubjectInMorning | MaxDailyHours | TeacherMaxGaps


class Cover1(BaseModel):
    kind: Literal['teacher']
    teacher: TeacherId


class Cover2(BaseModel):
    kind: Literal['study']
    supervisor: TeacherId | None = None


class Cover(RootModel[Cover1 | Cover2]):
    root: Annotated[
        Cover1 | Cover2, Field(description='Who takes a session of the absent teacher.')
    ]


class CoverChoice(BaseModel):
    cover: Cover
    date: date_aliased
    lesson: LessonId


class CoverOption(BaseModel):
    cover: Cover
    max_weekly_hours: Annotated[int, Field(ge=0)]
    qualified: Annotated[
        bool,
        Field(
            description='The teacher may teach the subject (the hours count for the class).'
        ),
    ]
    week_hours: Annotated[
        int,
        Field(
            description='Hours of the teacher that week (own lessons and covers), before this one.',
            ge=0,
        ),
    ]


class CoverOptionFacts(BaseModel):
    label: str
    max_weekly_hours: Annotated[int, Field(ge=0)]
    qualified: bool
    teacher: TeacherId | None = None
    week_hours: Annotated[int, Field(ge=0)]


class CoverRef(BaseModel):
    absence: AbsenceId
    absent_teacher: str
    status: CoverStatus
    study: Annotated[
        bool, Field(description='Supervised study rather than the lesson itself.')
    ]


class CoverSessionFacts(BaseModel):
    assigned: Annotated[str | None, Field(description='Cover already assigned.')] = None
    date: date_aliased
    options: Annotated[
        list[CoverOptionFacts],
        Field(description='Ranked by the engine: the first one is its choice.'),
    ]
    what: Annotated[str, Field(description='"1AC-A · Français"')]
    when: Annotated[str, Field(description='"lundi 08:00, 1 h"')]


class ExplainConflictRequest(BaseModel):
    conflict: Conflict
    lang: Lang | None = None
    scenario: Annotated[
        list[ConstraintSpec] | None,
        Field(
            description="The constraints the conflict's indexes refer to (a what-if\nscenario); the recorded constraints when absent."
        ),
    ] = None


class Lesson(BaseModel):
    class_: Annotated[ClassId, Field(alias='class')]
    duration: Annotated[
        int,
        Field(description='Length in slots (e.g. 2 for a two-hour PE block).', ge=0),
    ]
    id: LessonId
    subject: SubjectId
    teacher: TeacherId


class NewAbsence(BaseModel):
    first: date_aliased
    instructions: Annotated[
        str | None,
        Field(
            description='Instructions for the substitutes (pages to cover, homework), shown to\nthem on mobile. Unlike `reason`, not private.'
        ),
    ] = None
    last: Annotated[date_aliased, Field(description='Inclusive.')]
    reason: Annotated[
        str | None,
        Field(
            description='Free text for the school only. Never sent to the AI assistant: an\nabsence is passed on as an anonymous unavailability.'
        ),
    ] = None
    teacher: TeacherId


class Notification(BaseModel):
    message: str
    teacher: TeacherId


class ProposalOutcome(BaseModel):
    accepted: bool
    next: Cover | None = None


class RecordedConstraint(BaseModel):
    from_ai: bool
    source_text: str | None = None
    spec: ConstraintSpec


class Room(BaseModel):
    capacity: Annotated[int, Field(ge=0)]
    id: RoomId
    kind: RoomKind
    name: str


class Slot(BaseModel):
    day: Weekday
    index: Annotated[int, Field(ge=0)]


class SlotGrid(BaseModel):
    afternoon_start: Annotated[
        int,
        Field(
            description='Index of the first afternoon slot (morning = `0..afternoon_start`).',
            ge=0,
        ),
    ]
    closed: Annotated[
        list[Slot],
        Field(
            description='Slots that are not taught (e.g. Wednesday and Saturday afternoons).'
        ),
    ]
    slot_minutes: Annotated[int, Field(description='Slot length in minutes.', ge=0)]
    slot_starts: Annotated[
        list[SlotStart],
        Field(
            description='Start time of each slot of the day, in minutes after midnight.'
        ),
    ]


class StoredConstraint(RecordedConstraint):
    id: ConstraintId


class Subject(BaseModel):
    id: SubjectId
    name: str
    room_kind: Annotated[
        RoomKind, Field(description='Room type required by the subject.')
    ]


class SubstituteAdvice(BaseModel):
    notifications: Annotated[
        list[Notification],
        Field(description='Draft messages to the teachers who would cover (not sent).'),
    ]
    summary: Annotated[str, Field(description='Which options to pick and why.')]


class SubstituteChoice1(BaseModel):
    kind: Literal['existing']
    teacher: TeacherId


class SubstituteChoice(RootModel[SubstituteChoice1 | SubstituteChoice2]):
    root: SubstituteChoice1 | SubstituteChoice2


class Teacher(BaseModel):
    id: TeacherId
    max_weekly_hours: Annotated[
        int,
        Field(
            description='Weekly teaching ceiling in hours (contract or legal limit).',
            ge=0,
        ),
    ]
    name: str
    subjects: Annotated[
        list[SubjectId],
        Field(description='Subjects this teacher is qualified to teach.'),
    ]


class TeacherSession(BaseModel):
    absent: Annotated[
        bool,
        Field(
            description='Own lesson on a day the teacher is absent (someone else covers it).'
        ),
    ]
    class_: Annotated[ClassId, Field(alias='class')]
    covering: CoverRef | None = None
    duration: Annotated[int, Field(ge=0)]
    lesson: LessonId
    room: RoomId
    start: Slot
    subject: SubjectId


class VersionInfo(BaseModel):
    backend: str
    created_at: AwareDatetime
    id: VersionId
    label: str
    parent: VersionId | None = None
    period: Period | None = None
    soft_penalty: Annotated[int | None, Field(ge=0)] = None
    solve_ms: Annotated[int | None, Field(ge=0)] = None
    status: VersionStatus


class Violation5(BaseModel):
    lesson: LessonId
    start: Slot
    type: Literal['OutsideGrid']


class Violation6(BaseModel):
    class_: Annotated[ClassId, Field(alias='class')]
    lessons: list[LessonId]
    slot: Slot
    type: Literal['ClassClash']


class Violation7(BaseModel):
    lessons: list[LessonId]
    slot: Slot
    teacher: TeacherId
    type: Literal['TeacherClash']


class Violation8(BaseModel):
    lessons: list[LessonId]
    room: RoomId
    slot: Slot
    type: Literal['RoomClash']


class Violation12(BaseModel):
    lesson: LessonId
    slot: Slot
    teacher: TeacherId
    type: Literal['TeacherUnavailable']


class Violation(
    RootModel[
        Violation1
        | Violation2
        | Violation3
        | Violation4
        | Violation5
        | Violation6
        | Violation7
        | Violation8
        | Violation9
        | Violation10
        | Violation11
        | Violation12
        | Violation13
    ]
):
    root: (
        Violation1
        | Violation2
        | Violation3
        | Violation4
        | Violation5
        | Violation6
        | Violation7
        | Violation8
        | Violation9
        | Violation10
        | Violation11
        | Violation12
        | Violation13
    )


class WhatIfFacts(BaseModel):
    changes: Annotated[
        list[str],
        Field(
            description='Moved sessions, at most 30: "1AC-A · Maths · M. Alami : lundi 08:00 -> mardi 10:00".'
        ),
    ]
    conflict: ConflictFacts | None = None
    feasible: bool
    lang: Lang
    moved: Annotated[int, Field(ge=0)]
    scenario: Annotated[list[str], Field(description='"ajout : …", "retrait : …"')]
    teacher_changed: Annotated[int, Field(ge=0)]
    unchanged: Annotated[int, Field(ge=0)]


class WhatIfRequest(BaseModel):
    add: Annotated[
        list[ConstraintSpec] | None,
        Field(description='Constraints added for the scenario (not recorded).'),
    ] = None
    remove: Annotated[
        list[ConstraintId] | None,
        Field(description='Recorded constraints left out of the scenario.'),
    ] = None
    time_limit_s: Annotated[
        int | None,
        Field(description='Solver time limit in seconds (default 30).', ge=0),
    ] = None


class Catalog(BaseModel):
    classes: list[CatalogEntry]
    subjects: list[CatalogEntry]
    teachers: list[CatalogTeacher]


class ConstraintDraft(BaseModel):
    constraint: ConstraintSpec | None = None
    explanation: Annotated[
        str,
        Field(
            description='How the sentence was understood, or why it cannot be expressed.'
        ),
    ]


class ConstraintProposal(BaseModel):
    constraint: ConstraintSpec | None = None
    description: Annotated[
        str | None,
        Field(
            description='The constraint as the engine reads it (written by the engine, not\nthe LLM).'
        ),
    ] = None
    explanation: str
    problems: Annotated[
        list[str],
        Field(
            description='References that do not exist: the proposal cannot be recorded.'
        ),
    ]


class ConstraintQuestion(BaseModel):
    catalog: Catalog
    lang: Lang
    text: str


class CoverFacts(BaseModel):
    absent_teacher: str
    first: date_aliased
    lang: Lang
    last: date_aliased
    sessions: list[CoverSessionFacts]


class GenerationReport(BaseModel):
    label: str
    pinned_kept: Annotated[int, Field(ge=0)]
    placed: Annotated[int, Field(ge=0)]
    stats: SolveStats
    version: VersionId
    violations: list[Violation]


class Instance(BaseModel):
    classes: list[SchoolClass]
    constraints: list[ConstraintSpec]
    grid: SlotGrid | None = None
    lessons: list[Lesson]
    rooms: list[Room]
    subjects: list[Subject]
    teachers: list[Teacher]


class PeriodRequest(BaseModel):
    substitute: SubstituteChoice
    time_limit_s: Annotated[
        int | None,
        Field(description='Solver time limit in seconds (default 60).', ge=0),
    ] = None


class Placement(BaseModel):
    lesson: LessonId
    pinned: Annotated[
        bool, Field(description='Pinned placements are kept as-is by re-solves.')
    ]
    room: RoomId
    start: Slot


class PlacementEdit(BaseModel):
    pinned: Annotated[
        bool | None, Field(description='Pin or unpin (unchanged if absent).')
    ] = None
    room: RoomId | None = None
    start: Slot | None = None


class SchoolData(BaseModel):
    classes: list[SchoolClass]
    constraints: list[RecordedConstraint] | None = None
    lessons: list[Lesson]
    rooms: list[Room]
    subjects: list[Subject]
    teachers: list[Teacher]


class SessionAt(BaseModel):
    room: RoomId
    start: Slot
    teacher: TeacherId


class SessionToCover(BaseModel):
    class_: Annotated[ClassId, Field(alias='class')]
    date: date_aliased
    duration: Annotated[int, Field(ge=0)]
    lesson: LessonId
    start: Slot
    subject: SubjectId


class TeacherDay(BaseModel):
    date: date_aliased
    kind: DayKind
    label: Annotated[
        str | None,
        Field(description='Name of the break, holiday or exceptional day, if any.'),
    ] = None
    sessions: Annotated[
        list[TeacherSession],
        Field(description='In chronological order; empty on a day without classes.'),
    ]


class TeacherWeek(BaseModel):
    days: list[TeacherDay]
    max_weekly_hours: Annotated[int, Field(ge=0)]
    name: str
    teacher: TeacherId
    week_hours: Annotated[
        int,
        Field(
            description='Hours actually taught that week: own lessons on teaching days when\npresent, plus accepted covers.',
            ge=0,
        ),
    ]


class Timetable(BaseModel):
    placements: list[Placement]


class TimetableVersion(VersionInfo):
    overrides: Annotated[
        list[TeacherOverride],
        Field(
            description='Lessons taught by another teacher in this version (period versions).'
        ),
    ]
    timetable: Timetable


class VersionView(BaseModel):
    version: TimetableVersion
    violations: list[Violation]


class WhatIfQuestion(WhatIfRequest):
    lang: Lang | None = None


class PlacementChange(BaseModel):
    after: SessionAt | None = None
    before: SessionAt | None = None
    lesson: LessonId


class Proposal(SessionToCover):
    absence: AbsenceId
    absent_teacher: str
    cover: Cover
    instructions: Annotated[
        str | None, Field(description='Left by the absent teacher for the substitute.')
    ] = None
    least_loaded: Annotated[
        bool,
        Field(description='No other free qualified teacher has fewer hours that week.'),
    ]
    max_weekly_hours: Annotated[int, Field(ge=0)]
    qualified: Annotated[
        bool,
        Field(
            description='The teacher may teach the subject (the hours count for the class).'
        ),
    ]
    room: RoomId
    week_hours: Annotated[
        int,
        Field(
            description='Hours of the teacher that week before this cover: own lessons and\naccepted covers (other proposals not answered yet are left out).',
            ge=0,
        ),
    ]


class SessionCover(SessionToCover):
    cover: Cover | None = None
    cover_status: CoverStatus | None = None
    options: Annotated[
        list[CoverOption],
        Field(
            description='Best options, qualified teachers first, then supervised study.'
        ),
    ]


class TimetableDiff(BaseModel):
    added: Annotated[int, Field(ge=0)]
    changes: Annotated[
        list[PlacementChange], Field(description='Changed lessons, by lesson id.')
    ]
    moved: Annotated[
        int, Field(description='Sessions whose time or room changed.', ge=0)
    ]
    removed: Annotated[int, Field(ge=0)]
    teacher_changed: Annotated[
        int, Field(description='Sessions taught by another teacher.', ge=0)
    ]
    unchanged: Annotated[int, Field(ge=0)]


class VersionDiff(BaseModel):
    diff: TimetableDiff
    from_: Annotated[VersionInfo, Field(alias='from')]
    to: VersionInfo


class WhatIfResult(BaseModel):
    conflict: Conflict | None = None
    constraints: Annotated[
        list[ConstraintSpec],
        Field(
            description='Constraints of the scenario, in the order the solver saw them.'
        ),
    ]
    diff: TimetableDiff | None = None
    feasible: bool
    stats: SolveStats | None = None
    timetable: Timetable | None = None


class PeriodPlan(BaseModel):
    diff: TimetableDiff
    stats: SolveStats | None = None
    strategy: ReplanStrategy | None = None
    substitute: TeacherId | None = None
    version: VersionInfo


class WhatIfAdvice(BaseModel):
    result: WhatIfResult
    summary: str


class AbsenceDetail(BaseModel):
    period: PeriodPlan | None = None
    sessions: Annotated[
        list[SessionCover],
        Field(description='Empty once a period version covers the absence.'),
    ]
    summary: AbsenceSummary
