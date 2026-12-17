use crate::commands::sqlite::open_sqlite;
use super::{ArchiveIndex, SearchMemory, TEXT_SEARCH};
use anyhow::Result;
use rusqlite::{params, Connection};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

static REBUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(super) fn rebuild(path: &Path, rows: &[SearchMemory]) -> Result<Connection> {
    let _guard = REBUILD.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::create_dir_all(path.parent().unwrap())?;
    let mut db = open_sqlite(path, true)?;
    let tx = db.transaction()?;
    tx.execute_batch(
        "DROP TABLE IF EXISTS memories_fts;
        DROP TABLE IF EXISTS memories;
        CREATE TABLE memories(id TEXT PRIMARY KEY, date TEXT, year INTEGER, month INTEGER,
        weekday INTEGER, hour INTEGER, is_main INTEGER, is_late INTEGER, location INTEGER,
        city TEXT, suburb TEXT, country TEXT, music INTEGER, reactions INTEGER, comments INTEGER,
        realmojis INTEGER, bts INTEGER, caption INTEGER, video INTEGER);
        CREATE VIRTUAL TABLE memories_fts USING fts5(caption,comments,handles,music,locations,
        tokenize='unicode61 remove_diacritics 2');",
    )?;
    {
        let mut insert = tx.prepare(
            "INSERT INTO memories SELECT ?1,
        json_extract(?2,'$.date'),json_extract(?2,'$.year'),json_extract(?2,'$.month'),
        json_extract(?2,'$.weekday'),json_extract(?2,'$.hour'),json_extract(?2,'$.main'),
        json_extract(?2,'$.late'),json_extract(?2,'$.location'),json_extract(?2,'$.city'),
        json_extract(?2,'$.suburb'),json_extract(?2,'$.country'),json_extract(?2,'$.music'),
        json_extract(?2,'$.reactions'),json_extract(?2,'$.comments'),json_extract(?2,'$.realmojis'),
        json_extract(?2,'$.bts'),json_extract(?2,'$.caption'),json_extract(?2,'$.video')",
        )?;
        let mut fts = tx.prepare(
            "INSERT INTO memories_fts(rowid,caption,comments,handles,music,locations)
        VALUES(?1,?2,?3,?4,?5,?6)",
        )?;
        for row in rows {
            let m = &row.metadata;
            insert.execute(params![row.id, m.to_string()])?;
            fts.execute(params![
                tx.last_insert_rowid(),
                m["title"].as_str(),
                m["body"].as_str(),
                m["handles"].as_str(),
                m["song"].as_str(),
                m["places"].as_str()
            ])?;
        }
    }
    tx.commit()?;
    Ok(db)
}

pub(super) fn select(
    path: &Path,
    filters: &Value,
    query: &str,
) -> Result<(HashSet<String>, Vec<String>)> {
    // Pin the same snapshot for candidate IDs and subsequent FTS lookups.
    let guard = REBUILD.lock().unwrap_or_else(|e| e.into_inner());
    let db = open_sqlite(path, false)?;
    db.execute_batch("BEGIN; SELECT 1 FROM memories LIMIT 1;")?;
    drop(guard);
    let mut sql = String::from(
        "CREATE TEMP TABLE candidates AS SELECT rowid AS rid,id FROM memories WHERE 1",
    );
    for (key, column) in [
        ("weekday", "weekday"),
        ("hour", "hour"),
        ("main", "is_main"),
        ("late", "is_late"),
        ("music", "music"),
        ("location", "location"),
        ("comments", "comments"),
        ("reactions", "reactions"),
        ("realmojis", "realmojis"),
        ("caption", "caption"),
        ("video", "video"),
        ("bts", "bts"),
    ] {
        if !filters[key].is_null() {
            sql.push_str(&format!(" AND {column}=json_extract(?1,'$.{key}')"));
        }
    }
    sql.push_str(" AND (json_extract(?1,'$.year') IS NULL OR
        year - CASE WHEN json_extract(?1,'$.winter') AND month<3 THEN 1 ELSE 0 END=json_extract(?1,'$.year'))
        AND (json_extract(?1,'$.months') IS NULL OR month IN (SELECT value FROM json_each(?1,'$.months')))
        AND (json_extract(?1,'$.from') IS NULL OR date BETWEEN json_extract(?1,'$.from') AND json_extract(?1,'$.to'))
        AND (json_extract(?1,'$.place') IS NULL OR json_extract(?1,'$.place') IN (city,suburb,country))");
    db.execute(&sql, [filters.to_string()])?;
    db.execute_batch("CREATE UNIQUE INDEX candidate_rows ON candidates(rid)")?;
    let ids = db
        .prepare("SELECT id FROM candidates ORDER BY rid")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    if query.is_empty() {
        return Ok((HashSet::new(), ids));
    }
    // Quote user terms so FTS operators and punctuation are always literal.
    let terms = query
        .split_whitespace()
        .map(|word| {
            format!(
                "{}\"{}\"",
                if word.starts_with('@') {
                    "handles:"
                } else {
                    ""
                },
                word.replace('"', "\"\"")
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let hits = db
        .prepare(
            "SELECT id FROM memories_fts JOIN candidates ON rid=memories_fts.rowid
        WHERE memories_fts MATCH ?1 ORDER BY bm25(memories_fts),rid",
        )?
        .query_map([terms], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok((ids.into_iter().collect(), hits))
}

pub(super) fn fuse(exact: Vec<String>, visual: Vec<String>) -> Vec<String> {
    let mut scores = HashMap::new();
    for list in [exact, visual] {
        for (rank, id) in list.into_iter().enumerate() {
            *scores.entry(id).or_insert(0f64) += 1. / (61 + rank) as f64;
        }
    }
    let mut rows: Vec<_> = scores.into_iter().collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    rows.into_iter().map(|x| x.0).collect()
}

pub(super) fn suggestions(
    db: &Connection,
    index: &ArchiveIndex,
    dir: &Path,
) -> Result<Vec<String>> {
    use super::{rank_filtered, SearchSignal};
    use serde_json::json;

    let mut result = Vec::new();
    let indexed: HashSet<_> = index.memories.iter().map(|m| &m.id).collect();
    if indexed.is_empty() {
        return Ok(result);
    }
    // Seed each scene with the capture year of its strongest indexed match.
    let mut capture = db.prepare("SELECT year FROM memories WHERE id=?1")?;
    for (theme, label) in [
        ("dogs", "Dogs"),
        ("beach", "Beach"),
        ("sunset", "Sunset"),
        ("snow", "Snow"),
        ("concert", "Concert"),
        ("coffee", "Coffee"),
    ] {
        let Ok(mut text) = TEXT_SEARCH.lock() else { break };
        let Ok(vector) = text.embed(dir, theme) else { continue };
        drop(text);
        let signal = SearchSignal::Text(Box::new(vector));
        let ranked = rank_filtered(index, &signal, None, None);
        let Some(id) = ranked.first() else { continue };
        let year: i32 = capture.query_row([id], |row| row.get(0))?;
        let (candidates, _) = select(&index.database, &json!({"year": year}), theme)?;
        if candidates.contains(id) {
            result.push(format!("{label} in {year}"));
        }
        if result.len() == 2 {
            break;
        }
    }

    // Build metadata suggestions from real combinations, including winter's
    // cross-year boundary. Skip buckets containing only unreadable photos.
    let mut buckets = db.prepare(
        "SELECT ((month % 12) / 3) AS season, year - (month<3), max(music), max(comments)
         FROM memories GROUP BY 1,2 ORDER BY count(*) DESC,2 DESC,1 LIMIT 24",
    )?;
    let mut rows = buckets.query([])?;
    while let Some(row) = rows.next()? {
        let season: usize = row.get(0)?;
        let year: i32 = row.get(1)?;
        let (name, months) = [
            ("Winter", [12, 1, 2]),
            ("Spring", [3, 4, 5]),
            ("Summer", [6, 7, 8]),
            ("Autumn", [9, 10, 11]),
        ][season];
        for (key, available) in [
            ("music", row.get::<_, Option<bool>>(2)?.unwrap_or_default()),
            ("comments", row.get::<_, Option<bool>>(3)?.unwrap_or_default()),
            ("", true),
        ] {
            if !available {
                continue;
            }
            let mut filters = json!({"months": months, "winter": season == 0, "year": year});
            let mut label = format!("{name} {year}");
            if !key.is_empty() {
                filters[key] = Value::Bool(true);
                label.push_str(&format!(" with {key}"));
            }
            let (_, hits) = select(&index.database, &filters, "")?;
            if hits.iter().any(|id| indexed.contains(id)) {
                result.push(label);
                break;
            }
        }
        if result.len() == 5 {
            break;
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_and_exact_search() -> Result<()> {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let row = SearchMemory {
            id: "a".into(),
            primary_path: None,
            secondary_path: None,
            metadata: serde_json::json!({"title":"Café","handles":"@friend","music":true,"hour":9,"year":2025,"month":1}),
        };
        drop(rebuild(&path, std::slice::from_ref(&row))?);
        std::thread::scope(|scope| -> Result<()> {
            let writer = scope.spawn(|| -> Result<()> {
                for _ in 0..5 {
                    drop(rebuild(&path, std::slice::from_ref(&row))?);
                }
                Ok(())
            });
            for _ in 0..10 {
                assert_eq!(select(&path, &Value::Null, "cafe")?.1, ["a"]);
            }
            writer.join().unwrap()
        })?;
        let filters = serde_json::json!({"year":2024,"winter":true,"music":true,"hour":9});
        assert_eq!(select(&path, &filters, "cafe @friend")?.1, ["a"]);
        assert!(select(&path, &serde_json::json!({"hour":10}), "cafe")?
            .1
            .is_empty());
        assert_eq!(fuse(vec!["a".into(), "b".into()], vec!["b".into()])[0], "b");
        std::fs::remove_file(path)?;
        Ok(())
    }
}
