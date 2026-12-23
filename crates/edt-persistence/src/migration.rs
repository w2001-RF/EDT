//! Schema migrations. Each migration is a frozen snapshot: never edit one
//! that has shipped, add a new one instead.

use sea_orm_migration::prelude::*;
use sea_orm_migration::schema::*;

pub struct Migrator;

#[sea_orm_migration::async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(M0001Init),
            Box::new(M0002VersionStatus),
            Box::new(M0003Annual),
            Box::new(M0004Proposals),
        ]
    }
}

// Names are explicit: `DeriveMigrationName` uses the file name, and several
// migrations share this file. Never rename a shipped migration.
struct M0001Init;

impl MigrationName for M0001Init {
    fn name(&self) -> &str {
        "m0001_init"
    }
}

#[derive(DeriveIden)]
enum Subjects {
    Table,
    Id,
    Name,
    RoomKind,
}

#[derive(DeriveIden)]
enum Teachers {
    Table,
    Id,
    Name,
    MaxWeeklyHours,
}

#[derive(DeriveIden)]
enum TeacherSubjects {
    Table,
    TeacherId,
    SubjectId,
}

#[derive(DeriveIden)]
enum Rooms {
    Table,
    Id,
    Name,
    Kind,
    Capacity,
}

#[derive(DeriveIden)]
enum Classes {
    Table,
    Id,
    Code,
    Size,
}

#[derive(DeriveIden)]
enum Lessons {
    Table,
    Id,
    ClassId,
    SubjectId,
    TeacherId,
    Duration,
}

#[derive(DeriveIden)]
enum Constraints {
    Table,
    Id,
    SpecJson,
    SourceText,
    FromAi,
}

#[derive(DeriveIden)]
enum TimetableVersions {
    Table,
    Id,
    Label,
    Backend,
    CreatedAt,
}

#[derive(DeriveIden)]
enum Placements {
    Table,
    Id,
    VersionId,
    LessonId,
    Day,
    SlotIndex,
    RoomId,
    Pinned,
}

#[sea_orm_migration::async_trait::async_trait]
impl MigrationTrait for M0001Init {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.create_table(
            Table::create()
                .table(Subjects::Table)
                .col(integer(Subjects::Id).primary_key())
                .col(string(Subjects::Name))
                .col(string(Subjects::RoomKind))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(Teachers::Table)
                .col(integer(Teachers::Id).primary_key())
                .col(string(Teachers::Name))
                .col(integer(Teachers::MaxWeeklyHours))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(TeacherSubjects::Table)
                .col(integer(TeacherSubjects::TeacherId))
                .col(integer(TeacherSubjects::SubjectId))
                .primary_key(
                    Index::create()
                        .col(TeacherSubjects::TeacherId)
                        .col(TeacherSubjects::SubjectId),
                )
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(Rooms::Table)
                .col(integer(Rooms::Id).primary_key())
                .col(string(Rooms::Name))
                .col(string(Rooms::Kind))
                .col(integer(Rooms::Capacity))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(Classes::Table)
                .col(integer(Classes::Id).primary_key())
                .col(string(Classes::Code))
                .col(integer(Classes::Size))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(Lessons::Table)
                .col(integer(Lessons::Id).primary_key())
                .col(integer(Lessons::ClassId))
                .col(integer(Lessons::SubjectId))
                .col(integer(Lessons::TeacherId))
                .col(integer(Lessons::Duration))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(Constraints::Table)
                .col(pk_auto(Constraints::Id))
                .col(text(Constraints::SpecJson))
                .col(text_null(Constraints::SourceText))
                .col(boolean(Constraints::FromAi))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(TimetableVersions::Table)
                .col(pk_auto(TimetableVersions::Id))
                .col(string(TimetableVersions::Label))
                .col(string(TimetableVersions::Backend))
                .col(timestamp_with_time_zone(TimetableVersions::CreatedAt))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(Placements::Table)
                .col(pk_auto(Placements::Id))
                .col(integer(Placements::VersionId))
                .col(integer(Placements::LessonId))
                .col(integer(Placements::Day))
                .col(integer(Placements::SlotIndex))
                .col(integer(Placements::RoomId))
                .col(boolean(Placements::Pinned))
                .to_owned(),
        )
        .await?;
        m.create_index(
            Index::create()
                .name("idx_placements_version")
                .table(Placements::Table)
                .col(Placements::VersionId)
                .to_owned(),
        )
        .await?;
        m.create_index(
            Index::create()
                .name("idx_lessons_class")
                .table(Lessons::Table)
                .col(Lessons::ClassId)
                .to_owned(),
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for t in [
            Placements::Table.into_iden(),
            TimetableVersions::Table.into_iden(),
            Constraints::Table.into_iden(),
            Lessons::Table.into_iden(),
            Classes::Table.into_iden(),
            Rooms::Table.into_iden(),
            TeacherSubjects::Table.into_iden(),
            Teachers::Table.into_iden(),
            Subjects::Table.into_iden(),
        ] {
            m.drop_table(Table::drop().table(t).to_owned()).await?;
        }
        Ok(())
    }
}

/// Version status (draft / validated) and solve statistics.
struct M0002VersionStatus;

impl MigrationName for M0002VersionStatus {
    fn name(&self) -> &str {
        "m0002_version_status"
    }
}

#[derive(DeriveIden)]
enum VersionCols {
    #[sea_orm(iden = "timetable_versions")]
    Table,
    Status,
    SolveMs,
    SoftPenalty,
}

#[sea_orm_migration::async_trait::async_trait]
impl MigrationTrait for M0002VersionStatus {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // One column per statement: SQLite cannot add several at once.
        for col in [
            string(VersionCols::Status).default("draft").to_owned(),
            big_integer_null(VersionCols::SolveMs),
            big_integer_null(VersionCols::SoftPenalty),
        ] {
            m.alter_table(
                Table::alter()
                    .table(VersionCols::Table)
                    .add_column(col)
                    .to_owned(),
            )
            .await?;
        }
        Ok(())
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for col in [
            VersionCols::SoftPenalty,
            VersionCols::SolveMs,
            VersionCols::Status,
        ] {
            m.alter_table(
                Table::alter()
                    .table(VersionCols::Table)
                    .drop_column(col)
                    .to_owned(),
            )
            .await?;
        }
        Ok(())
    }
}

/// Phase 2: period versions, absences and covers, stored calendar.
struct M0003Annual;

impl MigrationName for M0003Annual {
    fn name(&self) -> &str {
        "m0003_annual"
    }
}

#[derive(DeriveIden)]
enum VersionPeriod {
    #[sea_orm(iden = "timetable_versions")]
    Table,
    ParentId,
    ValidFrom,
    ValidTo,
}

#[derive(DeriveIden)]
enum VersionTeachers {
    Table,
    Id,
    VersionId,
    LessonId,
    TeacherId,
}

#[derive(DeriveIden)]
enum Absences {
    Table,
    Id,
    TeacherId,
    FirstDay,
    LastDay,
    Reason,
    Status,
    VersionId,
}

#[derive(DeriveIden)]
enum Covers {
    Table,
    Id,
    AbsenceId,
    OnDate,
    LessonId,
    Kind,
    TeacherId,
}

#[derive(DeriveIden)]
enum SchoolCalendars {
    Table,
    Id,
    Name,
    FirstDay,
    LastDay,
    RamadanSlotMinutes,
}

#[derive(DeriveIden)]
enum CalendarEntries {
    Table,
    Id,
    Label,
    Kind,
    FirstDay,
    LastDay,
}

#[sea_orm_migration::async_trait::async_trait]
impl MigrationTrait for M0003Annual {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for col in [
            integer_null(VersionPeriod::ParentId),
            date_null(VersionPeriod::ValidFrom),
            date_null(VersionPeriod::ValidTo),
        ] {
            m.alter_table(
                Table::alter()
                    .table(VersionPeriod::Table)
                    .add_column(col)
                    .to_owned(),
            )
            .await?;
        }
        m.create_table(
            Table::create()
                .table(VersionTeachers::Table)
                .col(pk_auto(VersionTeachers::Id))
                .col(integer(VersionTeachers::VersionId))
                .col(integer(VersionTeachers::LessonId))
                .col(integer(VersionTeachers::TeacherId))
                .to_owned(),
        )
        .await?;
        m.create_index(
            Index::create()
                .name("idx_version_teachers_version")
                .table(VersionTeachers::Table)
                .col(VersionTeachers::VersionId)
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(Absences::Table)
                .col(pk_auto(Absences::Id))
                .col(integer(Absences::TeacherId))
                .col(date(Absences::FirstDay))
                .col(date(Absences::LastDay))
                .col(text_null(Absences::Reason))
                .col(string(Absences::Status))
                .col(integer_null(Absences::VersionId))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(Covers::Table)
                .col(pk_auto(Covers::Id))
                .col(integer(Covers::AbsenceId))
                .col(date(Covers::OnDate))
                .col(integer(Covers::LessonId))
                // `teacher` or `study`; the teacher is the supervisor for study.
                .col(string(Covers::Kind))
                .col(integer_null(Covers::TeacherId))
                .to_owned(),
        )
        .await?;
        m.create_index(
            Index::create()
                .name("idx_covers_session")
                .table(Covers::Table)
                .col(Covers::AbsenceId)
                .col(Covers::OnDate)
                .col(Covers::LessonId)
                .unique()
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(SchoolCalendars::Table)
                .col(integer(SchoolCalendars::Id).primary_key())
                .col(string(SchoolCalendars::Name))
                .col(date(SchoolCalendars::FirstDay))
                .col(date(SchoolCalendars::LastDay))
                .col(integer(SchoolCalendars::RamadanSlotMinutes))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(CalendarEntries::Table)
                .col(pk_auto(CalendarEntries::Id))
                .col(string(CalendarEntries::Label))
                .col(string(CalendarEntries::Kind))
                .col(date(CalendarEntries::FirstDay))
                .col(date(CalendarEntries::LastDay))
                .to_owned(),
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        for t in [
            CalendarEntries::Table.into_iden(),
            SchoolCalendars::Table.into_iden(),
            Covers::Table.into_iden(),
            Absences::Table.into_iden(),
            VersionTeachers::Table.into_iden(),
        ] {
            m.drop_table(Table::drop().table(t).to_owned()).await?;
        }
        for col in [
            VersionPeriod::ValidTo,
            VersionPeriod::ValidFrom,
            VersionPeriod::ParentId,
        ] {
            m.alter_table(
                Table::alter()
                    .table(VersionPeriod::Table)
                    .drop_column(col)
                    .to_owned(),
            )
            .await?;
        }
        Ok(())
    }
}

/// Phase 5: covers proposed to teachers (accepted or refused on mobile), and
/// instructions left for the substitutes.
struct M0004Proposals;

impl MigrationName for M0004Proposals {
    fn name(&self) -> &str {
        "m0004_proposals"
    }
}

#[derive(DeriveIden)]
enum CoverStatusCol {
    #[sea_orm(iden = "covers")]
    Table,
    Status,
}

#[derive(DeriveIden)]
enum AbsenceInstructions {
    #[sea_orm(iden = "absences")]
    Table,
    Instructions,
}

#[derive(DeriveIden)]
enum CoverRefusals {
    Table,
    Id,
    AbsenceId,
    OnDate,
    LessonId,
    TeacherId,
}

#[sea_orm_migration::async_trait::async_trait]
impl MigrationTrait for M0004Proposals {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // Covers chosen before this migration were never proposed: accepted.
        m.alter_table(
            Table::alter()
                .table(CoverStatusCol::Table)
                .add_column(string(CoverStatusCol::Status).default("accepted"))
                .to_owned(),
        )
        .await?;
        m.alter_table(
            Table::alter()
                .table(AbsenceInstructions::Table)
                .add_column(text_null(AbsenceInstructions::Instructions))
                .to_owned(),
        )
        .await?;
        m.create_table(
            Table::create()
                .table(CoverRefusals::Table)
                .col(pk_auto(CoverRefusals::Id))
                .col(integer(CoverRefusals::AbsenceId))
                .col(date(CoverRefusals::OnDate))
                .col(integer(CoverRefusals::LessonId))
                .col(integer(CoverRefusals::TeacherId))
                .to_owned(),
        )
        .await?;
        m.create_index(
            Index::create()
                .name("idx_cover_refusals_session")
                .table(CoverRefusals::Table)
                .col(CoverRefusals::AbsenceId)
                .col(CoverRefusals::OnDate)
                .col(CoverRefusals::LessonId)
                .col(CoverRefusals::TeacherId)
                .unique()
                .to_owned(),
        )
        .await
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.drop_table(Table::drop().table(CoverRefusals::Table).to_owned())
            .await?;
        m.alter_table(
            Table::alter()
                .table(AbsenceInstructions::Table)
                .drop_column(AbsenceInstructions::Instructions)
                .to_owned(),
        )
        .await?;
        m.alter_table(
            Table::alter()
                .table(CoverStatusCol::Table)
                .drop_column(CoverStatusCol::Status)
                .to_owned(),
        )
        .await
    }
}
