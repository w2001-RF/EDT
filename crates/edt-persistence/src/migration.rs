//! Schema migrations. Each migration is a frozen snapshot: never edit one
//! that has shipped, add a new one instead.

use sea_orm_migration::prelude::*;
use sea_orm_migration::schema::*;

pub struct Migrator;

#[sea_orm_migration::async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(M0001Init)]
    }
}

#[derive(DeriveMigrationName)]
struct M0001Init;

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
