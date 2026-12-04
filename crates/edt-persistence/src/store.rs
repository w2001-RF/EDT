use crate::entities::{
    class, constraint, lesson, placement, room, subject, teacher, teacher_subject,
    timetable_version, version_teacher,
};
use crate::migration::Migrator;
use crate::queries::QueryCatalog;
use edt_domain::repository::*;
use edt_domain::*;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectOptions, Database, DatabaseConnection, DbBackend, DbErr,
    EntityTrait, NotSet, QueryFilter, QueryOrder, Set, TransactionTrait, sea_query::Expr,
};
use sea_orm_migration::MigratorTrait;
use std::sync::Arc;

/// One database connection implementing every repository of the domain.
#[derive(Clone)]
pub struct SqlStore {
    pub(crate) db: DatabaseConnection,
    pub(crate) queries: Arc<QueryCatalog>,
}

pub(crate) fn db_err(e: DbErr) -> RepositoryError {
    RepositoryError::Storage(e.to_string())
}

pub(crate) fn corrupt(what: impl std::fmt::Display) -> RepositoryError {
    RepositoryError::Corrupt(what.to_string())
}

pub(crate) fn to_u32(v: i32, what: &str) -> RepoResult<u32> {
    u32::try_from(v).map_err(|_| corrupt(format!("negative {what}: {v}")))
}

fn to_u16(v: i32, what: &str) -> RepoResult<u16> {
    u16::try_from(v).map_err(|_| corrupt(format!("{what} out of range: {v}")))
}

fn to_u8(v: i32, what: &str) -> RepoResult<u8> {
    u8::try_from(v).map_err(|_| corrupt(format!("{what} out of range: {v}")))
}

pub(crate) fn id(v: u32) -> i32 {
    // Ids are created by the school and stay far below i32::MAX.
    i32::try_from(v).unwrap_or(i32::MAX)
}

fn room_kind(code: &str) -> RepoResult<RoomKind> {
    RoomKind::from_code(code).ok_or_else(|| corrupt(format!("unknown room kind {code}")))
}

impl SqlStore {
    /// Connects to `url` (`postgres://…`, `mysql://…`, `sqlite://file.db?mode=rwc`,
    /// `sqlite::memory:`).
    pub async fn connect(url: &str) -> RepoResult<Self> {
        let mut opts = ConnectOptions::new(url.to_owned());
        if url.contains(":memory:") {
            // Each pooled connection would otherwise get its own empty database.
            opts.max_connections(1);
        }
        opts.sqlx_logging(false);
        // Some MySQL installs (e.g. WAMP) default to MyISAM, which ignores
        // transactions and limits keys to 1000 bytes. Force InnoDB on every
        // pooled connection, including for SeaORM's migration table.
        opts.map_sqlx_mysql_pool_opts(|pool| {
            pool.after_connect(|conn, _meta| {
                Box::pin(async move {
                    use sea_orm::sqlx::Executor;
                    conn.execute("SET SESSION default_storage_engine = InnoDB")
                        .await
                        .map(|_| ())
                })
            })
        });
        let db = Database::connect(opts).await.map_err(db_err)?;
        Ok(Self {
            db,
            queries: Arc::new(QueryCatalog::standard()),
        })
    }

    pub fn backend(&self) -> DbBackend {
        self.db.get_database_backend()
    }

    /// Applies pending migrations.
    pub async fn migrate(&self) -> RepoResult<()> {
        Migrator::up(&self.db, None).await.map_err(db_err)
    }

    /// Drops every table and re-applies all migrations (tests, demos).
    pub async fn reset(&self) -> RepoResult<()> {
        Migrator::fresh(&self.db).await.map_err(db_err)
    }

    async fn teacher_subjects(&self, teacher: i32) -> RepoResult<Vec<SubjectId>> {
        teacher_subject::Entity::find()
            .filter(teacher_subject::Column::TeacherId.eq(teacher))
            .order_by_asc(teacher_subject::Column::SubjectId)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(|r| to_u32(r.subject_id, "subject id").map(SubjectId))
            .collect()
    }

    fn teacher_from(m: teacher::Model, subjects: Vec<SubjectId>) -> RepoResult<Teacher> {
        Ok(Teacher {
            id: TeacherId(to_u32(m.id, "teacher id")?),
            name: m.name,
            subjects,
            max_weekly_hours: to_u16(m.max_weekly_hours, "max weekly hours")?,
        })
    }

    fn lesson_from(m: lesson::Model) -> RepoResult<Lesson> {
        Ok(Lesson {
            id: LessonId(to_u32(m.id, "lesson id")?),
            class: ClassId(to_u32(m.class_id, "class id")?),
            subject: SubjectId(to_u32(m.subject_id, "subject id")?),
            teacher: TeacherId(to_u32(m.teacher_id, "teacher id")?),
            duration: to_u8(m.duration, "duration")?,
        })
    }

    fn version_info(m: &timetable_version::Model) -> RepoResult<VersionInfo> {
        Ok(VersionInfo {
            id: VersionId(to_u32(m.id, "version id")?),
            label: m.label.clone(),
            backend: m.backend.clone(),
            status: VersionStatus::from_code(&m.status)
                .ok_or_else(|| corrupt(format!("status {}", m.status)))?,
            created_at: m.created_at,
            solve_ms: m.solve_ms.map(i64::unsigned_abs),
            soft_penalty: m.soft_penalty.map(i64::unsigned_abs),
            parent: m
                .parent_id
                .map(|p| to_u32(p, "parent id").map(VersionId))
                .transpose()?,
            period: match (m.valid_from, m.valid_to) {
                (Some(first), Some(last)) => Some(Period { first, last }),
                (None, None) => None,
                _ => return Err(corrupt(format!("half-open period on version {}", m.id))),
            },
        })
    }

    pub(crate) async fn load_version(
        &self,
        m: timetable_version::Model,
    ) -> RepoResult<TimetableVersion> {
        let rows = placement::Entity::find()
            .filter(placement::Column::VersionId.eq(m.id))
            .order_by_asc(placement::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?;
        let placements = rows
            .into_iter()
            .map(|p| {
                let day =
                    Weekday::from_index(to_u8(p.day, "day")?).ok_or_else(|| corrupt("day"))?;
                Ok(Placement {
                    lesson: LessonId(to_u32(p.lesson_id, "lesson id")?),
                    start: Slot::new(day, to_u8(p.slot_index, "slot")?),
                    room: RoomId(to_u32(p.room_id, "room id")?),
                    pinned: p.pinned,
                })
            })
            .collect::<RepoResult<Vec<_>>>()?;
        let overrides = version_teacher::Entity::find()
            .filter(version_teacher::Column::VersionId.eq(m.id))
            .order_by_asc(version_teacher::Column::LessonId)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(|o| {
                Ok(TeacherOverride {
                    lesson: LessonId(to_u32(o.lesson_id, "lesson id")?),
                    teacher: TeacherId(to_u32(o.teacher_id, "teacher id")?),
                })
            })
            .collect::<RepoResult<Vec<_>>>()?;
        Ok(TimetableVersion {
            info: Self::version_info(&m)?,
            timetable: Timetable { placements },
            overrides,
        })
    }
}

impl TeacherRepository for SqlStore {
    async fn all_teachers(&self) -> RepoResult<Vec<Teacher>> {
        let rows = teacher::Entity::find()
            .order_by_asc(teacher::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?;
        let mut out = Vec::with_capacity(rows.len());
        for m in rows {
            let subjects = self.teacher_subjects(m.id).await?;
            out.push(Self::teacher_from(m, subjects)?);
        }
        Ok(out)
    }

    async fn teacher(&self, tid: TeacherId) -> RepoResult<Teacher> {
        let m = teacher::Entity::find_by_id(id(tid.0))
            .one(&self.db)
            .await
            .map_err(db_err)?
            .ok_or_else(|| RepositoryError::NotFound(tid.to_string()))?;
        let subjects = self.teacher_subjects(m.id).await?;
        Self::teacher_from(m, subjects)
    }

    async fn save_teacher(&self, t: &Teacher) -> RepoResult<()> {
        let txn = self.db.begin().await.map_err(db_err)?;
        teacher::Entity::delete_by_id(id(t.id.0))
            .exec(&txn)
            .await
            .map_err(db_err)?;
        teacher::ActiveModel {
            id: Set(id(t.id.0)),
            name: Set(t.name.clone()),
            max_weekly_hours: Set(i32::from(t.max_weekly_hours)),
        }
        .insert(&txn)
        .await
        .map_err(db_err)?;
        teacher_subject::Entity::delete_many()
            .filter(teacher_subject::Column::TeacherId.eq(id(t.id.0)))
            .exec(&txn)
            .await
            .map_err(db_err)?;
        if !t.subjects.is_empty() {
            let links = t.subjects.iter().map(|s| teacher_subject::ActiveModel {
                teacher_id: Set(id(t.id.0)),
                subject_id: Set(id(s.0)),
            });
            teacher_subject::Entity::insert_many(links)
                .exec_without_returning(&txn)
                .await
                .map_err(db_err)?;
        }
        txn.commit().await.map_err(db_err)
    }
}

impl SubjectRepository for SqlStore {
    async fn all_subjects(&self) -> RepoResult<Vec<Subject>> {
        subject::Entity::find()
            .order_by_asc(subject::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(|m| {
                Ok(Subject {
                    id: SubjectId(to_u32(m.id, "subject id")?),
                    name: m.name,
                    room_kind: room_kind(&m.room_kind)?,
                })
            })
            .collect()
    }

    async fn save_subject(&self, s: &Subject) -> RepoResult<()> {
        let txn = self.db.begin().await.map_err(db_err)?;
        subject::Entity::delete_by_id(id(s.id.0))
            .exec(&txn)
            .await
            .map_err(db_err)?;
        subject::ActiveModel {
            id: Set(id(s.id.0)),
            name: Set(s.name.clone()),
            room_kind: Set(s.room_kind.code().to_owned()),
        }
        .insert(&txn)
        .await
        .map_err(db_err)?;
        txn.commit().await.map_err(db_err)
    }
}

impl RoomRepository for SqlStore {
    async fn all_rooms(&self) -> RepoResult<Vec<Room>> {
        room::Entity::find()
            .order_by_asc(room::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(|m| {
                Ok(Room {
                    id: RoomId(to_u32(m.id, "room id")?),
                    name: m.name,
                    kind: room_kind(&m.kind)?,
                    capacity: to_u16(m.capacity, "capacity")?,
                })
            })
            .collect()
    }

    async fn save_room(&self, r: &Room) -> RepoResult<()> {
        let txn = self.db.begin().await.map_err(db_err)?;
        room::Entity::delete_by_id(id(r.id.0))
            .exec(&txn)
            .await
            .map_err(db_err)?;
        room::ActiveModel {
            id: Set(id(r.id.0)),
            name: Set(r.name.clone()),
            kind: Set(r.kind.code().to_owned()),
            capacity: Set(i32::from(r.capacity)),
        }
        .insert(&txn)
        .await
        .map_err(db_err)?;
        txn.commit().await.map_err(db_err)
    }
}

impl ClassRepository for SqlStore {
    async fn all_classes(&self) -> RepoResult<Vec<SchoolClass>> {
        class::Entity::find()
            .order_by_asc(class::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(|m| {
                Ok(SchoolClass {
                    id: ClassId(to_u32(m.id, "class id")?),
                    code: m.code,
                    size: to_u16(m.size, "class size")?,
                })
            })
            .collect()
    }

    async fn save_class(&self, c: &SchoolClass) -> RepoResult<()> {
        let txn = self.db.begin().await.map_err(db_err)?;
        class::Entity::delete_by_id(id(c.id.0))
            .exec(&txn)
            .await
            .map_err(db_err)?;
        class::ActiveModel {
            id: Set(id(c.id.0)),
            code: Set(c.code.clone()),
            size: Set(i32::from(c.size)),
        }
        .insert(&txn)
        .await
        .map_err(db_err)?;
        txn.commit().await.map_err(db_err)
    }
}

impl LessonRepository for SqlStore {
    async fn all_lessons(&self) -> RepoResult<Vec<Lesson>> {
        lesson::Entity::find()
            .order_by_asc(lesson::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(Self::lesson_from)
            .collect()
    }

    async fn lessons_by_class(&self, class: ClassId) -> RepoResult<Vec<Lesson>> {
        lesson::Entity::find()
            .filter(lesson::Column::ClassId.eq(id(class.0)))
            .order_by_asc(lesson::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(Self::lesson_from)
            .collect()
    }

    async fn save_lessons(&self, lessons: &[Lesson]) -> RepoResult<()> {
        if lessons.is_empty() {
            return Ok(());
        }
        let txn = self.db.begin().await.map_err(db_err)?;
        lesson::Entity::delete_many()
            .filter(lesson::Column::Id.is_in(lessons.iter().map(|l| id(l.id.0))))
            .exec(&txn)
            .await
            .map_err(db_err)?;
        let rows = lessons.iter().map(|l| lesson::ActiveModel {
            id: Set(id(l.id.0)),
            class_id: Set(id(l.class.0)),
            subject_id: Set(id(l.subject.0)),
            teacher_id: Set(id(l.teacher.0)),
            duration: Set(i32::from(l.duration)),
        });
        lesson::Entity::insert_many(rows)
            .exec_without_returning(&txn)
            .await
            .map_err(db_err)?;
        txn.commit().await.map_err(db_err)
    }
}

impl ConstraintRepository for SqlStore {
    async fn all_constraints(&self) -> RepoResult<Vec<StoredConstraint>> {
        constraint::Entity::find()
            .order_by_asc(constraint::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(|m| {
                Ok(StoredConstraint {
                    id: ConstraintId(to_u32(m.id, "constraint id")?),
                    constraint: RecordedConstraint {
                        spec: serde_json::from_str(&m.spec_json).map_err(corrupt)?,
                        source_text: m.source_text,
                        from_ai: m.from_ai,
                    },
                })
            })
            .collect()
    }

    async fn add_constraint(&self, c: &RecordedConstraint) -> RepoResult<ConstraintId> {
        let m = constraint::ActiveModel {
            id: NotSet,
            spec_json: Set(serde_json::to_string(&c.spec).map_err(corrupt)?),
            source_text: Set(c.source_text.clone()),
            from_ai: Set(c.from_ai),
        }
        .insert(&self.db)
        .await
        .map_err(db_err)?;
        Ok(ConstraintId(to_u32(m.id, "constraint id")?))
    }

    async fn delete_constraint(&self, cid: ConstraintId) -> RepoResult<()> {
        let res = constraint::Entity::delete_by_id(id(cid.0))
            .exec(&self.db)
            .await
            .map_err(db_err)?;
        if res.rows_affected == 0 {
            return Err(RepositoryError::NotFound(cid.to_string()));
        }
        Ok(())
    }
}

fn opt_i64(v: Option<u64>) -> Option<i64> {
    v.map(|x| i64::try_from(x).unwrap_or(i64::MAX))
}

impl TimetableRepository for SqlStore {
    async fn save_version(&self, version: &NewVersion, tt: &Timetable) -> RepoResult<VersionId> {
        let txn = self.db.begin().await.map_err(db_err)?;
        let v = timetable_version::ActiveModel {
            id: NotSet,
            label: Set(version.label.clone()),
            backend: Set(version.backend.clone()),
            created_at: Set(chrono::Utc::now()),
            status: Set(VersionStatus::Draft.code().to_owned()),
            solve_ms: Set(opt_i64(version.solve_ms)),
            soft_penalty: Set(opt_i64(version.soft_penalty)),
            parent_id: Set(version.parent.map(|p| id(p.0))),
            valid_from: Set(version.period.map(|p| p.first)),
            valid_to: Set(version.period.map(|p| p.last)),
        }
        .insert(&txn)
        .await
        .map_err(db_err)?;
        if !tt.placements.is_empty() {
            let rows = tt.placements.iter().map(|p| placement::ActiveModel {
                id: NotSet,
                version_id: Set(v.id),
                lesson_id: Set(id(p.lesson.0)),
                day: Set(i32::from(p.start.day.index())),
                slot_index: Set(i32::from(p.start.index)),
                room_id: Set(id(p.room.0)),
                pinned: Set(p.pinned),
            });
            placement::Entity::insert_many(rows)
                .exec_without_returning(&txn)
                .await
                .map_err(db_err)?;
        }
        if !version.overrides.is_empty() {
            let rows = version
                .overrides
                .iter()
                .map(|o| version_teacher::ActiveModel {
                    id: NotSet,
                    version_id: Set(v.id),
                    lesson_id: Set(id(o.lesson.0)),
                    teacher_id: Set(id(o.teacher.0)),
                });
            version_teacher::Entity::insert_many(rows)
                .exec_without_returning(&txn)
                .await
                .map_err(db_err)?;
        }
        txn.commit().await.map_err(db_err)?;
        Ok(VersionId(to_u32(v.id, "version id")?))
    }

    async fn version(&self, vid: VersionId) -> RepoResult<TimetableVersion> {
        let m = timetable_version::Entity::find_by_id(id(vid.0))
            .one(&self.db)
            .await
            .map_err(db_err)?
            .ok_or_else(|| RepositoryError::NotFound(vid.to_string()))?;
        self.load_version(m).await
    }

    async fn latest_version(&self) -> RepoResult<Option<TimetableVersion>> {
        let m = timetable_version::Entity::find()
            .filter(timetable_version::Column::ValidFrom.is_null())
            .order_by_desc(timetable_version::Column::Id)
            .one(&self.db)
            .await
            .map_err(db_err)?;
        match m {
            Some(m) => Ok(Some(self.load_version(m).await?)),
            None => Ok(None),
        }
    }

    async fn list_versions(&self) -> RepoResult<Vec<VersionInfo>> {
        timetable_version::Entity::find()
            .order_by_desc(timetable_version::Column::Id)
            .all(&self.db)
            .await
            .map_err(db_err)?
            .iter()
            .map(Self::version_info)
            .collect()
    }

    async fn update_placement(&self, vid: VersionId, p: &Placement) -> RepoResult<()> {
        let res = placement::Entity::update_many()
            .col_expr(
                placement::Column::Day,
                Expr::value(i32::from(p.start.day.index())),
            )
            .col_expr(
                placement::Column::SlotIndex,
                Expr::value(i32::from(p.start.index)),
            )
            .col_expr(placement::Column::RoomId, Expr::value(id(p.room.0)))
            .col_expr(placement::Column::Pinned, Expr::value(p.pinned))
            .filter(placement::Column::VersionId.eq(id(vid.0)))
            .filter(placement::Column::LessonId.eq(id(p.lesson.0)))
            .exec(&self.db)
            .await
            .map_err(db_err)?;
        if res.rows_affected == 0 {
            return Err(RepositoryError::NotFound(format!("{} in {vid}", p.lesson)));
        }
        Ok(())
    }

    async fn set_status(&self, vid: VersionId, status: VersionStatus) -> RepoResult<()> {
        let res = timetable_version::Entity::update_many()
            .col_expr(
                timetable_version::Column::Status,
                Expr::value(status.code()),
            )
            .filter(timetable_version::Column::Id.eq(id(vid.0)))
            .exec(&self.db)
            .await
            .map_err(db_err)?;
        if res.rows_affected == 0 {
            return Err(RepositoryError::NotFound(vid.to_string()));
        }
        Ok(())
    }
}
