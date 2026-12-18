use super::{ArchiveIndex, SearchMemory, TEXT_SEARCH};
use crate::commands::sqlite::open_sqlite;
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
        realmojis INTEGER, bts INTEGER, caption INTEGER, video INTEGER, retakes INTEGER);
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
        json_extract(?2,'$.bts'),json_extract(?2,'$.caption'),json_extract(?2,'$.video'),json_extract(?2,'$.retakes')",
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
    if !filters["minRetakes"].is_null() {
        sql.push_str(" AND retakes >= json_extract(?1,'$.minRetakes')");
    }
    if !filters["maxRetakes"].is_null() {
        sql.push_str(" AND retakes <= json_extract(?1,'$.maxRetakes')");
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
    // A mention in a comment or song can reinforce a visual match, but
    // cannot establish that the subject is present in the photo.
    let mut scores: HashMap<_, _> = visual.into_iter().enumerate()
        .map(|(rank, id)| (id, 1. / (61 + rank) as f64))
        .collect();
    for (rank, id) in exact.into_iter().enumerate() {
        if let Some(score) = scores.get_mut(&id) {
            *score += 1. / (61 + rank) as f64;
        }
    }
    let mut rows: Vec<_> = scores.into_iter().collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    rows.into_iter().map(|x| x.0).collect()
}

// A witness ties each example to a readable post. The frontend can add
// filters from that post using the same parser that handles the accepted text.
#[derive(serde::Serialize)]
pub struct SuggestionSeed {
    id: String,
    topic: Option<String>,
}

pub(super) fn suggestions(index: &ArchiveIndex, dir: &Path) -> Result<Vec<SuggestionSeed>> {
    use super::{rank_filtered, SearchSignal};
    use crate::photo_search::color_query;
    if index.memories.is_empty() {
        return Ok(Vec::new());
    }
    let (_, ids) = select(&index.database, &Value::Null, "")?;
    let candidates: HashSet<_> = ids.into_iter().collect();
    let mut seeds = Vec::new();
    let mut add = |topic: &str, signal: SearchSignal, camera: Option<usize>| {
        let ranked = rank_filtered(index, &signal, Some(&candidates), camera);
        if let Some(id) = ranked.into_iter().next() {
            let suffix = match camera {
                Some(0) => " on back camera",
                Some(1) => " in selfie",
                _ => "",
            };
            seeds.push(SuggestionSeed {
                id,
                topic: Some(format!("{topic}{suffix}")),
            });
        }
    };

    // Rotate one phrase per subject area instead of encoding the whole
    // vocabulary on every setup. Reuse the interactive text encoder cache.
    const THEMES: &[&[&str]] = &[
        &["Dogs", "Cats", "Horses", "Birds", "Puppies", "Wildlife"],
        &[
            "Snow",
            "Rain",
            "Fog",
            "Rainbows",
            "Storm clouds",
            "Sunshine",
        ],
        &[
            "Pizza",
            "Sushi",
            "Breakfast",
            "Ice cream",
            "Pasta",
            "Street food",
        ],
        &[
            "Concerts",
            "Festivals",
            "Live music",
            "Dancing",
            "Guitars",
            "Cinema",
        ],
        &[
            "Beach",
            "Waterfalls",
            "Mountains",
            "Forests",
            "Lakes",
            "Flowers",
        ],
        &[
            "Trains",
            "Airports",
            "Road trips",
            "Bicycles",
            "Boats",
            "Buses",
        ],
        &[
            "Coffee",
            "Bubble tea",
            "Cocktails",
            "Cafes",
            "Picnics",
            "Restaurants",
        ],
        &[
            "Football",
            "Swimming",
            "Hiking",
            "Basketball",
            "Gym",
            "Skiing",
        ],
        &[
            "Sunsets",
            "City lights",
            "Sunrise",
            "Neon signs",
            "Stars",
            "Fireworks",
        ],
        &[
            "Birthdays",
            "Weddings",
            "Parties",
            "Graduation",
            "Halloween",
            "Christmas",
        ],
        &[
            "Books",
            "Video games",
            "Painting",
            "Cooking",
            "Laptops",
            "Board games",
        ],
        &[
            "Skyscrapers",
            "Bridges",
            "Museums",
            "Castles",
            "Gardens",
            "Street art",
        ],
    ];
    let random = uuid::Uuid::new_v4();
    for i in 0..THEMES.len() {
        let themes = THEMES[(i + random.as_bytes()[13] as usize) % THEMES.len()];
        let topic = themes[random.as_bytes()[i] as usize % themes.len()];
        let Ok(mut text) = TEXT_SEARCH.lock() else {
            break;
        };
        let Ok(vector) = text.embed(dir, &topic.to_lowercase()) else {
            break;
        };
        drop(text);
        let camera = match (i + random.as_bytes()[15] as usize) % 4 {
            0 => Some(0),
            1 => Some(1),
            _ => None,
        };
        add(topic, SearchSignal::Text(Box::new(vector)), camera);
    }
    let mut colors = [
        "Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Purple", "Pink", "Brown", "Black",
        "Grey", "White",
    ];
    colors.rotate_left(random.as_bytes()[14] as usize % 12);
    for color in colors {
        if let Some(slot) = color_query(color) {
            add(color, SearchSignal::Color(slot), None);
        }
    }

    // Bound IPC size even on multi-year archives. HashSet iteration gives a
    // fresh sample across the archive instead of taking the newest year.
    let indexed: HashSet<_> = index.memories.iter().map(|m| &m.id).collect();
    seeds.extend(
        candidates
            .into_iter()
            .filter(|id| indexed.contains(id))
            .take(256)
            .map(|id| SuggestionSeed { id, topic: None }),
    );
    Ok(seeds)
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
            metadata: serde_json::json!({"title":"Café","handles":"@friend","music":true,"retakes":0,"hour":9,"year":2025,"month":1}),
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
        let zero = serde_json::json!({"minRetakes":0,"maxRetakes":0});
        assert_eq!(select(&path, &zero, "")?.1, ["a"]);
        let positive = serde_json::json!({"minRetakes":1});
        assert!(select(&path, &positive, "cafe")?.1.is_empty());
        let filters = serde_json::json!({"year":2024,"winter":true,"music":true,"hour":9});
        assert_eq!(select(&path, &filters, "cafe @friend")?.1, ["a"]);
        assert!(select(&path, &serde_json::json!({"hour":10}), "cafe")?
            .1
            .is_empty());
        assert_eq!(
            fuse(vec!["a".into(), "b".into()], vec!["c".into(), "b".into()]),
            ["b", "c"]
        );
        assert!(fuse(vec!["a".into()], vec![]).is_empty());
        std::fs::remove_file(path)?;
        Ok(())
    }
}
