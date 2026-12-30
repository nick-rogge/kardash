//! Everything that touches the database.
use game::world::{Save, from_old};
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool};
use sqlx::{Error, Row};

pub async fn open(path: &str) -> Result<SqlitePool, Error> {
    let options = SqliteConnectOptions::new().filename(path).create_if_missing(true).journal_mode(SqliteJournalMode::Wal);
    let db = SqlitePool::connect_with(options).await?;
    sqlx::raw_sql(include_str!("../schema.sql")).execute(&db).await?;
    // Databases from before creative mode are missing this column.
    let has_mode = sqlx::query("SELECT 1 FROM pragma_table_info('worlds') WHERE name = 'mode'").fetch_optional(&db).await?.is_some();
    if !has_mode { sqlx::raw_sql("ALTER TABLE worlds ADD COLUMN mode TEXT NOT NULL DEFAULT 'story'").execute(&db).await?; }
    Ok(db)
}

pub async fn player(db: &SqlitePool, token: &str) -> Result<i64, Error> {
    sqlx::query("INSERT OR IGNORE INTO players (token) VALUES (?)").bind(token).execute(db).await?;
    Ok(sqlx::query("SELECT id FROM players WHERE token = ?").bind(token).fetch_one(db).await?.get(0))
}

pub async fn worlds(db: &SqlitePool, owner: i64) -> Result<Vec<Value>, Error> {
    let rows = sqlx::query("SELECT code, seed, mode FROM worlds WHERE owner = ? ORDER BY played_at DESC, rowid DESC LIMIT 50").bind(owner).fetch_all(db).await?;
    let text = |r: &sqlx::sqlite::SqliteRow, n: usize| r.get::<String, _>(n);
    Ok(rows.iter().map(|r| json!({ "code": text(r, 0), "seed": text(r, 1), "mode": text(r, 2) })).collect())
}

/// False if the code is already taken.
pub async fn new_world(db: &SqlitePool, code: &str, owner: i64, seed: &str, mode: &str) -> Result<bool, Error> {
    let done = sqlx::query("INSERT OR IGNORE INTO worlds (code, owner, seed, mode, generator) VALUES (?, ?, ?, ?, ?)")
        .bind(code).bind(owner).bind(seed).bind(mode).bind(worldgen::GENERATOR_VERSION).execute(db).await?;
    Ok(done.rows_affected() == 1)
}

pub struct Row1 { pub seed: String, pub mode: String, pub old_map: bool }

/// A world, if it exists and belongs to this player.
pub async fn world(db: &SqlitePool, code: &str, owner: i64) -> Result<Option<Row1>, Error> {
    let row = sqlx::query("SELECT seed, mode, generator FROM worlds WHERE code = ? AND owner = ?").bind(code).bind(owner).fetch_optional(db).await?;
    if row.is_some() { sqlx::query("UPDATE worlds SET played_at = unixepoch() WHERE code = ?").bind(code).execute(db).await?; }
    Ok(row.map(|r| Row1 { seed: r.get(0), mode: r.get(1), old_map: r.get::<i64, _>(2) != worldgen::GENERATOR_VERSION }))
}

pub async fn load(db: &SqlitePool, code: &str, old_map: bool) -> Result<Save, Error> {
    let row = sqlx::query("SELECT data FROM saves WHERE world = ?").bind(code).fetch_optional(db).await?;
    let mut save = match row {
        Some(r) => serde_json::from_str(&r.get::<String, _>(0)).map_err(|e| Error::Decode(e.into()))?,
        None => before_saves(db, code).await?,
    };
    if old_map {
        // The land has moved since, so only storage still makes sense.
        save = Save { storage: save.storage, ..Default::default() };
        self::save(db, code, &save).await?;
        sqlx::query("UPDATE worlds SET generator = ? WHERE code = ?").bind(worldgen::GENERATOR_VERSION).bind(code).execute(db).await?;
    }
    Ok(save)
}

/// Worlds from the first versions kept bags and changes in their own tables.
async fn before_saves(db: &SqlitePool, code: &str) -> Result<Save, Error> {
    let old = sqlx::query("SELECT count(*) FROM sqlite_master WHERE name IN ('bags', 'changes')").fetch_one(db).await?;
    if old.get::<i64, _>(0) < 2 { return Ok(Save::default()); }
    let bags = sqlx::query("SELECT item, sum(amount) FROM bags WHERE world = ? GROUP BY item").bind(code).fetch_all(db).await?;
    let dug = sqlx::query("SELECT x, y, left FROM changes WHERE world = ?").bind(code).fetch_all(db).await?;
    Ok(from_old(
        bags.iter().map(|r| (r.get::<i64, _>(0) as u8, r.get::<i64, _>(1) as u64)).collect(),
        dug.iter().map(|r| (r.get(0), r.get(1), r.get::<i64, _>(2) as u32)).collect(),
    ))
}

pub async fn save(db: &SqlitePool, code: &str, save: &Save) -> Result<(), Error> {
    let data = serde_json::to_string(save).expect("saves are plain data");
    sqlx::query("INSERT INTO saves (world, data) VALUES (?, ?) ON CONFLICT DO UPDATE SET data = excluded.data").bind(code).bind(data).execute(db).await?;
    Ok(())
}
