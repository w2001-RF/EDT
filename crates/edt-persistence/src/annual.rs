//! Phase 2 repositories: absences with their covers, and the school calendar.

use crate::entities::{absence, calendar_entry, cover, cover_refusal, school_calendar};
use crate::store::{SqlStore, corrupt, db_err, id, to_u32};
use chrono::NaiveDate;
use edt_calendar::{CalendarEntry, CalendarRepository, EntryKind, SchoolCalendar};
use edt_domain::repository::*;
use edt_domain::*;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, NotSet, QueryFilter, QueryOrder, Set,
    TransactionTrait, sea_query::Expr,
};

fn absence_from(m: absence::Model) -> RepoResult<Absence> {
    Ok(Absence {
        id: AbsenceId(to_u32(m.id, "absence id")?),
        teacher: TeacherId(to_u32(m.teacher_id, "teacher id")?),
        first: m.first_day,
        last: m.last_day,
        reason: m.reason,
        instructions: m.instructions,
        status: AbsenceStatus::from_code(&m.status)
            .ok_or_else(|| corrupt(format!("absence status {}", m.status)))?,
        version: m
            .version_id
            .map(|v| to_u32(v, "version id").map(VersionId))
            .transpose()?,
    })
}

fn cover_from(m: cover::Model) -> RepoResult<CoverAssignment> {
    let teacher = m
        .teacher_id
        .map(|t| to_u32(t, "teacher id").map(TeacherId))
        .transpose()?;
    let cover = match (m.kind.as_str(), teacher) {
        ("teacher", Some(teacher)) => Cover::Teacher { teacher },
        ("study", supervisor) => Cover::Study { supervisor },
        (kind, _) => return Err(corrupt(format!("cover kind {kind} on cover {}", m.id))),
    };
    Ok(CoverAssignment {
        absence: AbsenceId(to_u32(m.absence_id, "absence id")?),
        date: m.on_date,
        lesson: LessonId(to_u32(m.lesson_id, "lesson id")?),
        cover,
        status: CoverStatus::from_code(&m.status)
            .ok_or_else(|| corrupt(format!("cover status {} on cover {}", m.status, m.id)))?,
    })
}

fn refusal_from(m: cover_refusal::Model) -> RepoResult<CoverRefusal> {
    Ok(CoverRefusal {
        absence: AbsenceId(to_u32(m.absence_id, "absence id")?),
        date: m.on_date,
        lesson: LessonId(to_u32(m.lesson_id, "lesson id")?),
        teacher: TeacherId(to_u32(m.teacher_id, "teacher id")?),
    })
}

impl AbsenceRepository for SqlStore {
    async fn add_absence(&self, a: &NewAbsence) -> RepoResult<AbsenceId> {
        let m = absence::ActiveModel {
            id: NotSet,
            teacher_id: Set(id(a.teacher.0)),
            first_day: Set(a.first),
            last_day: Set(a.last),
            reason: Set(a.reason.clone()),
            instructions: Set(a.instructions.clone()),
            status: Set(AbsenceStatus::ToCover.code().to_owned()),
            version_id: Set(None),
        }
        .insert(&self.db)
        .await
        .map_err(db_err)?;
        Ok(AbsenceId(to_u32(m.id, "absence id")?))
    }

    async fn absence(&self, aid: AbsenceId) -> RepoResult<Absence> {
        absence::Entity::find_by_id(id(aid.0))
            .one(&self.db)
            .await
            .map_err(db_err)?
            .ok_or_else(|| RepositoryError::NotFound(aid.to_string()))
            .and_then(absence_from)
    }

    async fn all_absences(&self) -> RepoResult<Vec<Absence>> {
        absence::Entity::find()
            .order_by_desc(absence::Column::FirstDay)
            .order_by_desc(absence::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(absence_from)
            .collect()
    }

    async fn set_absence_status(
        &self,
        aid: AbsenceId,
        status: AbsenceStatus,
        version: Option<VersionId>,
    ) -> RepoResult<()> {
        let res = absence::Entity::update_many()
            .col_expr(absence::Column::Status, Expr::value(status.code()))
            .col_expr(
                absence::Column::VersionId,
                Expr::value(version.map(|v| id(v.0))),
            )
            .filter(absence::Column::Id.eq(id(aid.0)))
            .exec(&self.db)
            .await
            .map_err(db_err)?;
        if res.rows_affected == 0 {
            return Err(RepositoryError::NotFound(aid.to_string()));
        }
        Ok(())
    }

    async fn covers(&self, aid: AbsenceId) -> RepoResult<Vec<CoverAssignment>> {
        cover::Entity::find()
            .filter(cover::Column::AbsenceId.eq(id(aid.0)))
            .order_by_asc(cover::Column::OnDate)
            .order_by_asc(cover::Column::LessonId)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(cover_from)
            .collect()
    }

    async fn covers_between(
        &self,
        first: NaiveDate,
        last: NaiveDate,
    ) -> RepoResult<Vec<CoverAssignment>> {
        cover::Entity::find()
            .filter(cover::Column::OnDate.gte(first))
            .filter(cover::Column::OnDate.lte(last))
            .order_by_asc(cover::Column::OnDate)
            .order_by_asc(cover::Column::LessonId)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(cover_from)
            .collect()
    }

    async fn save_cover(&self, c: &CoverAssignment) -> RepoResult<()> {
        let (kind, teacher) = match c.cover {
            Cover::Teacher { teacher } => ("teacher", Some(teacher)),
            Cover::Study { supervisor } => ("study", supervisor),
        };
        let txn = self.db.begin().await.map_err(db_err)?;
        cover::Entity::delete_many()
            .filter(cover::Column::AbsenceId.eq(id(c.absence.0)))
            .filter(cover::Column::OnDate.eq(c.date))
            .filter(cover::Column::LessonId.eq(id(c.lesson.0)))
            .exec(&txn)
            .await
            .map_err(db_err)?;
        cover::ActiveModel {
            id: NotSet,
            absence_id: Set(id(c.absence.0)),
            on_date: Set(c.date),
            lesson_id: Set(id(c.lesson.0)),
            kind: Set(kind.to_owned()),
            teacher_id: Set(teacher.map(|t| id(t.0))),
            status: Set(c.status.code().to_owned()),
        }
        .insert(&txn)
        .await
        .map_err(db_err)?;
        txn.commit().await.map_err(db_err)
    }

    async fn refusals_between(
        &self,
        first: NaiveDate,
        last: NaiveDate,
    ) -> RepoResult<Vec<CoverRefusal>> {
        cover_refusal::Entity::find()
            .filter(cover_refusal::Column::OnDate.gte(first))
            .filter(cover_refusal::Column::OnDate.lte(last))
            .order_by_asc(cover_refusal::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(refusal_from)
            .collect()
    }

    async fn add_refusal(&self, r: &CoverRefusal) -> RepoResult<()> {
        let exists = cover_refusal::Entity::find()
            .filter(cover_refusal::Column::AbsenceId.eq(id(r.absence.0)))
            .filter(cover_refusal::Column::OnDate.eq(r.date))
            .filter(cover_refusal::Column::LessonId.eq(id(r.lesson.0)))
            .filter(cover_refusal::Column::TeacherId.eq(id(r.teacher.0)))
            .one(&self.db)
            .await
            .map_err(db_err)?
            .is_some();
        if !exists {
            cover_refusal::ActiveModel {
                id: NotSet,
                absence_id: Set(id(r.absence.0)),
                on_date: Set(r.date),
                lesson_id: Set(id(r.lesson.0)),
                teacher_id: Set(id(r.teacher.0)),
            }
            .insert(&self.db)
            .await
            .map_err(db_err)?;
        }
        Ok(())
    }
}

/// The school has one calendar row (the current year).
const CALENDAR_ID: i32 = 1;

impl CalendarRepository for SqlStore {
    async fn calendar(&self) -> RepoResult<Option<SchoolCalendar>> {
        let Some(head) = school_calendar::Entity::find_by_id(CALENDAR_ID)
            .one(&self.db)
            .await
            .map_err(db_err)?
        else {
            return Ok(None);
        };
        let entries = calendar_entry::Entity::find()
            .order_by_asc(calendar_entry::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(|e| {
                let kind = EntryKind::from_code(&e.kind)
                    .ok_or_else(|| corrupt(format!("calendar entry kind {}", e.kind)))?;
                Ok(CalendarEntry::new(&e.label, kind, e.first_day, e.last_day))
            })
            .collect::<RepoResult<Vec<_>>>()?;
        Ok(Some(SchoolCalendar {
            name: head.name,
            first_day: head.first_day,
            last_day: head.last_day,
            entries,
            ramadan_slot_minutes: u16::try_from(head.ramadan_slot_minutes)
                .map_err(|_| corrupt("ramadan slot minutes"))?,
        }))
    }

    async fn save_calendar(&self, cal: &SchoolCalendar) -> RepoResult<()> {
        let txn = self.db.begin().await.map_err(db_err)?;
        calendar_entry::Entity::delete_many()
            .exec(&txn)
            .await
            .map_err(db_err)?;
        school_calendar::Entity::delete_many()
            .exec(&txn)
            .await
            .map_err(db_err)?;
        school_calendar::ActiveModel {
            id: Set(CALENDAR_ID),
            name: Set(cal.name.clone()),
            first_day: Set(cal.first_day),
            last_day: Set(cal.last_day),
            ramadan_slot_minutes: Set(i32::from(cal.ramadan_slot_minutes)),
        }
        .insert(&txn)
        .await
        .map_err(db_err)?;
        if !cal.entries.is_empty() {
            let rows = cal.entries.iter().map(|e| calendar_entry::ActiveModel {
                id: NotSet,
                label: Set(e.label.clone()),
                kind: Set(e.kind.code().to_owned()),
                first_day: Set(e.first),
                last_day: Set(e.last),
            });
            calendar_entry::Entity::insert_many(rows)
                .exec_without_returning(&txn)
                .await
                .map_err(db_err)?;
        }
        txn.commit().await.map_err(db_err)
    }
}
