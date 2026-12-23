//! Spreadsheet import: the whole school replaced in one transaction.

use crate::entities::{
    absence, class, constraint, cover, cover_refusal, lesson, placement, room, subject, teacher,
    teacher_subject, timetable_version, version_teacher,
};
use crate::store::{SqlStore, corrupt, db_err, id};
use edt_domain::SchoolData;
use edt_domain::repository::{RepoResult, SchoolDataRepository};
use sea_orm::{EntityTrait, Set, TransactionTrait};

impl SchoolDataRepository for SqlStore {
    async fn replace_school_data(&self, data: &SchoolData) -> RepoResult<()> {
        let txn = self.db.begin().await.map_err(db_err)?;

        // Children before parents, so foreign keys never dangle.
        macro_rules! clear {
            ($($entity:ident),*) => {$(
                $entity::Entity::delete_many().exec(&txn).await.map_err(db_err)?;
            )*};
        }
        clear!(
            cover_refusal,
            cover,
            absence,
            version_teacher,
            placement,
            timetable_version,
            lesson,
            constraint,
            teacher_subject,
            teacher,
            room,
            class,
            subject
        );

        macro_rules! insert {
            ($entity:ident, $rows:expr) => {{
                let rows: Vec<$entity::ActiveModel> = $rows;
                if !rows.is_empty() {
                    $entity::Entity::insert_many(rows)
                        .exec_without_returning(&txn)
                        .await
                        .map_err(db_err)?;
                }
            }};
        }
        insert!(
            subject,
            data.subjects
                .iter()
                .map(|s| subject::ActiveModel {
                    id: Set(id(s.id.0)),
                    name: Set(s.name.clone()),
                    room_kind: Set(s.room_kind.code().to_owned()),
                })
                .collect()
        );
        insert!(
            teacher,
            data.teachers
                .iter()
                .map(|t| teacher::ActiveModel {
                    id: Set(id(t.id.0)),
                    name: Set(t.name.clone()),
                    max_weekly_hours: Set(i32::from(t.max_weekly_hours)),
                })
                .collect()
        );
        insert!(
            teacher_subject,
            data.teachers
                .iter()
                .flat_map(|t| {
                    t.subjects.iter().map(|s| teacher_subject::ActiveModel {
                        teacher_id: Set(id(t.id.0)),
                        subject_id: Set(id(s.0)),
                    })
                })
                .collect()
        );
        insert!(
            room,
            data.rooms
                .iter()
                .map(|r| room::ActiveModel {
                    id: Set(id(r.id.0)),
                    name: Set(r.name.clone()),
                    kind: Set(r.kind.code().to_owned()),
                    capacity: Set(i32::from(r.capacity)),
                })
                .collect()
        );
        insert!(
            class,
            data.classes
                .iter()
                .map(|c| class::ActiveModel {
                    id: Set(id(c.id.0)),
                    code: Set(c.code.clone()),
                    size: Set(i32::from(c.size)),
                })
                .collect()
        );
        insert!(
            lesson,
            data.lessons
                .iter()
                .map(|l| lesson::ActiveModel {
                    id: Set(id(l.id.0)),
                    class_id: Set(id(l.class.0)),
                    subject_id: Set(id(l.subject.0)),
                    teacher_id: Set(id(l.teacher.0)),
                    duration: Set(i32::from(l.duration)),
                })
                .collect()
        );
        let mut constraints = Vec::with_capacity(data.constraints.len());
        for c in &data.constraints {
            constraints.push(constraint::ActiveModel {
                id: sea_orm::NotSet,
                spec_json: Set(serde_json::to_string(&c.spec).map_err(corrupt)?),
                source_text: Set(c.source_text.clone()),
                from_ai: Set(c.from_ai),
            });
        }
        insert!(constraint, constraints);

        txn.commit().await.map_err(db_err)
    }
}
