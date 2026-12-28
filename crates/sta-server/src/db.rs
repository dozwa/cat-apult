//! Was der Server speichert: Kennungen, Schlüssel, versiegelte Umschläge, Größen und Zeiten. Keine Namen, keine Werte.

use rusqlite::{params, Connection, OptionalExtension};
use sta_core::wire::BATCH;
use sta_core::{sha256_hex, Door, Envelope, PersonId};

const SCHEMA: &str = "
CREATE TABLE server (id TEXT NOT NULL) STRICT;
INSERT INTO server VALUES (lower(hex(randomblob(16))));
CREATE TABLE courses (id TEXT PRIMARY KEY, leader TEXT NOT NULL, delete_at INTEGER NOT NULL,
  bytes INTEGER NOT NULL DEFAULT 0) STRICT;
CREATE TABLE members (person TEXT NOT NULL, course TEXT NOT NULL REFERENCES courses ON DELETE CASCADE,
  PRIMARY KEY (person, course)) STRICT, WITHOUT ROWID;
CREATE TABLE doors (locator TEXT PRIMARY KEY, course TEXT NOT NULL REFERENCES courses ON DELETE CASCADE,
  owner TEXT NOT NULL, gate TEXT NOT NULL, document TEXT NOT NULL, expires INTEGER) STRICT;
CREATE TABLE mail (n INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL, person TEXT NOT NULL,
  course TEXT NOT NULL REFERENCES courses ON DELETE CASCADE, sealed TEXT NOT NULL, at INTEGER NOT NULL,
  UNIQUE (person, id)) STRICT;
CREATE INDEX mail_by_person ON mail (person, n);
CREATE INDEX doors_by_owner ON doors (owner);
CREATE INDEX mail_by_course ON mail (course);
";
const VERSION: i64 = 1;
/// So viel darf ein Kurs belegen. Ein Versuchstag mit fünf Gruppen braucht wenige Megabyte.
const MAX_COURSE_BYTES: i64 = 500 << 20;
/// Ein Kursdokument mit vielen Oberprojekten bleibt unter 20 kB.
const MAX_DOCUMENT: usize = 256 << 10;
const MAX_DOORS: i64 = 50;
const DAY: i64 = 86_400;

pub enum Refused {
    Forbidden(&'static str),
    Conflict(&'static str),
    Full,
    Db(rusqlite::Error),
}

impl From<rusqlite::Error> for Refused {
    fn from(e: rusqlite::Error) -> Refused {
        Refused::Db(e)
    }
}

type Result<T> = std::result::Result<T, Refused>;

pub struct Db {
    conn: Connection,
    /// Kennung dieser Datei.
    pub id: String,
}

impl Db {
    pub fn open(conn: Connection) -> rusqlite::Result<Db> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        // Gelöschtes wird überschrieben, nicht nur freigegeben.
        conn.pragma_update(None, "secure_delete", true)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version == 0 {
            conn.execute_batch(&format!("BEGIN; {SCHEMA} PRAGMA user_version = {VERSION}; COMMIT;"))?;
        }
        let id = conn.query_row("SELECT id FROM server", [], |r| r.get(0))?;
        Ok(Db { conn, id })
    }

    pub fn create_course(&mut self, leader: &PersonId, ends: i64, door: &Door, now: i64) -> Result<()> {
        // Sechs Monate nach dem Ende ist Schluss, und das Ende liegt höchstens ein gutes Jahr voraus.
        let delete_at = ends.clamp(now, now + 400 * DAY) + 183 * DAY;
        let tx = self.conn.transaction()?;
        let id = door.course.to_string();
        let owner: Option<String> =
            tx.query_row("SELECT leader FROM courses WHERE id = ?1", [&id], |r| r.get(0)).optional()?;
        if owner.as_ref().is_some_and(|o| o != leader.as_str()) {
            return Err(Refused::Conflict("Diesen Kurs gibt es schon."));
        }
        tx.execute(
            "INSERT OR IGNORE INTO courses (id, leader, delete_at) VALUES (?1, ?2, ?3)",
            params![id, leader.as_str(), delete_at],
        )?;
        tx.execute("INSERT OR IGNORE INTO members VALUES (?1, ?2)", [leader.as_str(), &id])?;
        tx.commit()?;
        self.put_door(leader, door, now)
    }

    pub fn delete_course(&mut self, leader: &PersonId, course: &str) -> Result<()> {
        let sql = "DELETE FROM courses WHERE id = ?1 AND leader = ?2";
        match self.conn.execute(sql, [course, leader.as_str()])? {
            0 => Err(Refused::Forbidden("Einen Kurs löscht nur seine Kursleitung.")),
            _ => Ok(()),
        }
    }

    pub fn put_door(&mut self, owner: &PersonId, door: &Door, now: i64) -> Result<()> {
        let course = door.course.to_string();
        let sql = "SELECT c.leader FROM courses c JOIN members m ON m.course = c.id WHERE c.id = ?1 AND m.person = ?2";
        let leader: Option<String> = self.conn.query_row(sql, [&course, owner.as_str()], |r| r.get(0)).optional()?;
        let leader = leader.ok_or(Refused::Forbidden("Dieses Gerät ist nicht im Kurs angemeldet."))?;
        if door.hours.is_none() && leader != owner.as_str() {
            return Err(Refused::Forbidden("Einen dauerhaften Code legt nur die Kursleitung an."));
        }
        if door.locator.len() != 4 || door.document.len() > MAX_DOCUMENT {
            return Err(Refused::Forbidden("Dieser Code ist nicht erlaubt."));
        }
        let expires = door.hours.map(|h| now + i64::from(h.min(72)) * 3600);
        self.conn.execute("DELETE FROM doors WHERE expires < ?1", [now])?;
        let own: i64 =
            self.conn.query_row("SELECT count(*) FROM doors WHERE owner = ?1", [owner.as_str()], |r| r.get(0))?;
        if own >= MAX_DOORS {
            return Err(Refused::Conflict("Dieses Gerät hat zu viele gültige Codes."));
        }
        let changed = self.conn.execute(
            "INSERT INTO doors VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (locator) DO UPDATE SET
               gate = excluded.gate, document = excluded.document, expires = excluded.expires
             WHERE owner = excluded.owner AND course = excluded.course",
            params![door.locator, course, owner.as_str(), sha256_hex(door.gate.as_bytes()), door.document, expires],
        )?;
        match changed {
            0 => Err(Refused::Conflict("Dieser Code ist schon vergeben. Bitte einen neuen erzeugen.")),
            _ => Ok(()),
        }
    }

    /// Meldet eine Person im Kurs an und liefert das Dokument, wenn das Kennwort stimmt.
    pub fn knock(&mut self, person: &PersonId, locator: &str, gate: &str, now: i64) -> Result<Option<String>> {
        let sql = "SELECT course, document FROM doors WHERE locator = ?1 AND gate = ?2 AND coalesce(expires, ?3) >= ?3";
        let found: Option<(String, String)> = self
            .conn
            .query_row(sql, params![locator, sha256_hex(gate.as_bytes()), now], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((course, document)) = found else { return Ok(None) };
        self.conn.execute("INSERT OR IGNORE INTO members VALUES (?1, ?2)", [person.as_str(), &course])?;
        Ok(Some(document))
    }

    /// Nimmt Umschläge an. Liefert die Empfänger neuer Umschläge und die Kennungen der abgewiesenen.
    pub fn post(&mut self, from: &PersonId, envelopes: &[Envelope], now: i64) -> Result<(Vec<PersonId>, Vec<String>)> {
        let tx = self.conn.transaction()?;
        let (mut people, mut refused) = (Vec::new(), Vec::new());
        for e in envelopes {
            let shared: Option<String> = tx
                .prepare_cached(
                    "SELECT a.course FROM members a JOIN members b ON a.course = b.course
                     WHERE a.person = ?1 AND b.person = ?2 LIMIT 1",
                )?
                .query_row([from.as_str(), e.to.as_str()], |r| r.get(0))
                .optional()?;
            let Some(course) = shared else {
                refused.push(e.id.to_string());
                continue;
            };
            let new = tx
                .prepare_cached(
                    "INSERT OR IGNORE INTO mail (id, person, course, sealed, at) VALUES (?1, ?2, ?3, ?4, ?5)",
                )?
                .execute(params![e.id.to_string(), e.to.as_str(), course, e.sealed, now])?;
            if new == 0 {
                continue;
            }
            let used: i64 = tx
                .prepare_cached("UPDATE courses SET bytes = bytes + ?2 WHERE id = ?1 RETURNING bytes")?
                .query_row(params![course, e.sealed.len() as i64], |r| r.get(0))?;
            if used > MAX_COURSE_BYTES {
                return Err(Refused::Full);
            }
            if !people.contains(&e.to) {
                people.push(e.to.clone());
            }
        }
        tx.commit()?;
        Ok((people, refused))
    }

    /// Kurse, in denen diese Person angemeldet ist.
    pub fn courses_of(&self, person: &PersonId) -> rusqlite::Result<Vec<String>> {
        let mut statement = self.conn.prepare_cached("SELECT course FROM members WHERE person = ?1 ORDER BY course")?;
        let courses = statement.query_map([person.as_str()], |r| r.get(0))?.collect();
        courses
    }

    pub fn fetch(
        &self,
        person: &PersonId,
        after: i64,
        max_bytes: usize,
    ) -> rusqlite::Result<Vec<(i64, String, String)>> {
        let sql = "SELECT n, id, sealed FROM mail WHERE person = ?1 AND n > ?2 ORDER BY n LIMIT ?3";
        let mut statement = self.conn.prepare_cached(sql)?;
        let mut rows = statement.query(params![person.as_str(), after, BATCH])?;
        let (mut mail, mut size) = (Vec::new(), 0);
        while let Some(row) = rows.next()? {
            let sealed: String = row.get(2)?;
            size += sealed.len();
            if size > max_bytes && !mail.is_empty() {
                break;
            }
            mail.push((row.get(0)?, row.get(1)?, sealed));
        }
        Ok(mail)
    }

    /// Löscht abgelaufene Codes und Kurse. Liefert die Zahl der Kurse.
    pub fn clean(&mut self, now: i64) -> rusqlite::Result<usize> {
        self.conn.execute("DELETE FROM doors WHERE expires < ?1", [now])?;
        self.conn.execute("DELETE FROM courses WHERE delete_at < ?1", [now])
    }
}
