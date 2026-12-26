use rusqlite::{params, Connection, Result};
use std::path::Path;

pub fn open(dir: &Path) -> Result<Connection> {
    let db = Connection::open(dir.join("browser.db"))?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS history(url TEXT, ts INTEGER DEFAULT (unixepoch()));
                      CREATE TABLE IF NOT EXISTS bookmarks(url TEXT PRIMARY KEY);")?;
    Ok(db)
}
pub fn visit(db: &Connection, url: &str) -> Result<usize> {
    db.execute("INSERT INTO history(url) VALUES(?1)", params![url])
}
pub fn list(db: &Connection, bookmarks: bool, q: &str) -> Result<Vec<String>> {
    let sql = if bookmarks {
        "SELECT url FROM bookmarks WHERE instr(lower(url), lower(?1)) OR ?1='' ORDER BY rowid DESC"
    } else {
        "SELECT url FROM history WHERE instr(lower(url), lower(?1)) OR ?1='' GROUP BY url ORDER BY max(rowid) DESC LIMIT 200"
    };
    let mut st = db.prepare(sql)?;
    let rows = st.query_map(params![q], |r| r.get(0))?;
    rows.collect()
}
pub fn toggle(db: &Connection, url: &str) -> Result<()> {
    if db.execute("DELETE FROM bookmarks WHERE url=?1", params![url])? == 0 {
        db.execute("INSERT INTO bookmarks VALUES(?1)", params![url])?;
    }
    Ok(())
}
pub fn clear(db: &Connection) -> Result<usize> {
    db.execute("DELETE FROM history", [])
}
