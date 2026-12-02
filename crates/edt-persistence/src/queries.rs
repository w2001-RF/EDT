//! Query catalog: named, hand-optimised SQL with one variant per dialect and
//! a fallback on the ORM when no variant exists. Every hand-written query has
//! a test comparing its result with the ORM version.

use crate::entities::{lesson, placement};
use crate::store::{SqlStore, db_err};
use edt_domain::repository::RepoResult;
use edt_domain::{TeacherId, VersionId};
use sea_orm::{ColumnTrait, DbBackend, EntityTrait, FromQueryResult, QueryFilter, Statement};
use std::collections::{BTreeMap, HashMap};

/// A named query and its SQL per dialect.
#[derive(Debug, Clone)]
pub struct NamedQuery {
    pub name: &'static str,
    variants: Vec<(DbBackend, &'static str)>,
}

impl NamedQuery {
    pub fn sql_for(&self, backend: DbBackend) -> Option<&'static str> {
        self.variants
            .iter()
            .find(|(b, _)| *b == backend)
            .map(|(_, sql)| *sql)
    }
}

#[derive(Debug, Clone, Default)]
pub struct QueryCatalog {
    queries: HashMap<&'static str, NamedQuery>,
}

pub const TEACHER_LOAD_BY_WEEK: &str = "teacher_load_by_week";

impl QueryCatalog {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn standard() -> Self {
        let mut c = Self::default();
        c.register(NamedQuery {
            name: TEACHER_LOAD_BY_WEEK,
            variants: vec![
                (
                    DbBackend::Postgres,
                    "SELECT l.teacher_id AS teacher_id, CAST(SUM(l.duration) AS INTEGER) AS slots \
                     FROM placements p JOIN lessons l ON l.id = p.lesson_id \
                     WHERE p.version_id = $1 GROUP BY l.teacher_id ORDER BY l.teacher_id",
                ),
                (
                    DbBackend::Sqlite,
                    "SELECT l.teacher_id AS teacher_id, CAST(SUM(l.duration) AS INTEGER) AS slots \
                     FROM placements p JOIN lessons l ON l.id = p.lesson_id \
                     WHERE p.version_id = ? GROUP BY l.teacher_id ORDER BY l.teacher_id",
                ),
                (
                    DbBackend::MySql,
                    "SELECT l.teacher_id AS teacher_id, CAST(SUM(l.duration) AS SIGNED) AS slots \
                     FROM placements p JOIN lessons l ON l.id = p.lesson_id \
                     WHERE p.version_id = ? GROUP BY l.teacher_id ORDER BY l.teacher_id",
                ),
            ],
        });
        c
    }

    pub fn register(&mut self, q: NamedQuery) {
        self.queries.insert(q.name, q);
    }

    pub fn get(&self, name: &str, backend: DbBackend) -> Option<&'static str> {
        self.queries.get(name)?.sql_for(backend)
    }
}

#[derive(Debug, FromQueryResult)]
struct LoadRow {
    teacher_id: i32,
    slots: i32,
}

impl SqlStore {
    /// Number of teaching slots per teacher in a timetable version.
    /// Uses the catalog's SQL when available, the ORM otherwise.
    pub async fn teacher_load_by_week(
        &self,
        version: VersionId,
    ) -> RepoResult<BTreeMap<TeacherId, u32>> {
        let backend = self.backend();
        let vid = i32::try_from(version.0).unwrap_or(i32::MAX);
        let Some(sql) = self.queries.get(TEACHER_LOAD_BY_WEEK, backend) else {
            return self.teacher_load_by_week_orm(version).await;
        };
        let rows =
            LoadRow::find_by_statement(Statement::from_sql_and_values(backend, sql, [vid.into()]))
                .all(&self.db)
                .await
                .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| {
                (
                    TeacherId(r.teacher_id.unsigned_abs()),
                    r.slots.unsigned_abs(),
                )
            })
            .collect())
    }

    /// ORM version of [`Self::teacher_load_by_week`], used as fallback and as
    /// the reference in tests.
    pub async fn teacher_load_by_week_orm(
        &self,
        version: VersionId,
    ) -> RepoResult<BTreeMap<TeacherId, u32>> {
        let vid = i32::try_from(version.0).unwrap_or(i32::MAX);
        let placements = placement::Entity::find()
            .filter(placement::Column::VersionId.eq(vid))
            .all(&self.db)
            .await
            .map_err(db_err)?;
        let lessons: HashMap<i32, lesson::Model> = lesson::Entity::find()
            .all(&self.db)
            .await
            .map_err(db_err)?
            .into_iter()
            .map(|l| (l.id, l))
            .collect();
        let mut out = BTreeMap::new();
        for p in placements {
            if let Some(l) = lessons.get(&p.lesson_id) {
                *out.entry(TeacherId(l.teacher_id.unsigned_abs()))
                    .or_default() += l.duration.unsigned_abs();
            }
        }
        Ok(out)
    }
}
