//! SQLite-Datei eines Geräts. Einträge und Umschläge gehen gemeinsam oder gar nicht in die Datei.

use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::course::CourseDoc;
use crate::error::{Error, Result};
use crate::identity::{now, PersonId, Signed};
use crate::log::{Chain, Entry};
use crate::seal::Envelope;
use crate::state::Chains;

const SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
-- Eigene Kurse und solche, denen das Gerät beigetreten ist. `code` und `key` hat nur, wer den Kurscode kennt.
CREATE TABLE courses (id TEXT PRIMARY KEY, doc TEXT NOT NULL, code TEXT, key BLOB) STRICT;
-- `first` ist die Prüfsumme des ersten Eintrags, wenn das Projekt aus einer Einladung stammt.
CREATE TABLE projects (id TEXT PRIMARY KEY, first TEXT, lead TEXT, course TEXT) STRICT;
CREATE TABLE entries (
  project TEXT NOT NULL, chain TEXT NOT NULL, seq INTEGER NOT NULL, hash TEXT NOT NULL, json TEXT NOT NULL,
  PRIMARY KEY (project, chain, seq)
) STRICT;
CREATE TRIGGER entries_stay BEFORE UPDATE ON entries BEGIN SELECT RAISE(ABORT, 'Einträge ändern sich nicht'); END;
-- Einträge, die noch auf etwas warten oder nicht gelten.
CREATE TABLE strays (
  hash TEXT PRIMARY KEY, project TEXT NOT NULL, chain TEXT NOT NULL, seq INTEGER NOT NULL, json TEXT NOT NULL,
  waiting INTEGER NOT NULL, reason TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE TABLE invites (grp TEXT NOT NULL, project TEXT NOT NULL, key BLOB NOT NULL, expires INTEGER NOT NULL) STRICT;
-- Wie weit eine Person beide Ketten von diesem Gerät bekommen hat.
CREATE TABLE sent (
  project TEXT NOT NULL, person TEXT NOT NULL, lead_seq INTEGER NOT NULL, course_seq INTEGER NOT NULL,
  PRIMARY KEY (project, person)
) STRICT;
CREATE TABLE asked (project TEXT NOT NULL, lead_seq INTEGER NOT NULL, course_seq INTEGER NOT NULL,
  PRIMARY KEY (project, lead_seq, course_seq)) STRICT;
-- Eigene Pakete und Urteile, bis sie im Protokoll stehen. `secret` ist das verdeckte Urteil.
CREATE TABLE mine (
  id TEXT PRIMARY KEY, project TEXT NOT NULL, kind TEXT NOT NULL, json TEXT NOT NULL, secret TEXT,
  sent_to TEXT, done INTEGER NOT NULL DEFAULT 0
) STRICT;
-- Eingang: was andere abgegeben haben.
CREATE TABLE inbox (
  id TEXT PRIMARY KEY, project TEXT NOT NULL, kind TEXT NOT NULL, json TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE outbox (n INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, json TEXT NOT NULL) STRICT;
CREATE TABLE problems (n INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, project TEXT, text TEXT NOT NULL) STRICT;
";
const VERSION: i64 = 1;

pub(crate) struct Store {
    pub conn: Connection,
}

pub(crate) struct Mine {
    pub id: String,
    pub kind: String,
    pub signed: Signed,
    pub secret: Option<String>,
    pub sent_to: Option<String>,
}

pub(crate) struct CourseRow {
    pub signed: Signed,
    pub doc: CourseDoc,
    pub code: Option<String>,
    pub key: Option<Vec<u8>>,
}

fn chain_name(chain: Chain) -> &'static str {
    match chain {
        Chain::Lead => "lead",
        Chain::Course => "course",
    }
}

impl Store {
    pub fn open(conn: Connection) -> Result<Store> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        match version {
            0 => conn.execute_batch(&format!("BEGIN; {SCHEMA} PRAGMA user_version = {VERSION}; COMMIT;"))?,
            VERSION => {}
            _ => return Err(Error::Newer),
        }
        Ok(Store { conn })
    }

    /// Führt alles in einem Schritt aus: Bei einem Fehler bleibt die Datei, wie sie war. Darf verschachtelt sein.
    pub fn atomic<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        self.conn.execute_batch("SAVEPOINT step")?;
        match work() {
            Ok(value) => {
                self.conn.execute_batch("RELEASE step")?;
                Ok(value)
            }
            Err(e) => {
                self.conn.execute_batch("ROLLBACK TO step; RELEASE step")?;
                Err(e)
            }
        }
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO meta VALUES (?1, ?2)", [key, value])?;
        Ok(())
    }

    pub fn problem(&self, project: Option<&Uuid>, text: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO problems (at, project, text) VALUES (?1, ?2, ?3)",
            params![now(), project.map(Uuid::to_string), text],
        )?;
        Ok(())
    }

    fn json_list<T: serde::de::DeserializeOwned>(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<T>> {
        let mut statement = self.conn.prepare_cached(sql)?;
        let rows = statement.query_map(args, |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        rows.iter().map(|t| Ok(serde_json::from_str(t)?)).collect()
    }

    pub fn courses(&self) -> Result<Vec<CourseRow>> {
        let mut statement = self.conn.prepare_cached("SELECT doc, code, key FROM courses ORDER BY rowid")?;
        let rows = statement
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(json, code, key)| {
                let signed: Signed = serde_json::from_str(&json)?;
                Ok(CourseRow { doc: signed.open()?, signed, code, key })
            })
            .collect()
    }

    pub fn course(&self, id: &Uuid) -> Result<Option<CourseRow>> {
        Ok(self.courses()?.into_iter().find(|c| &c.doc.id == id))
    }

    pub fn put_course(&self, id: &Uuid, signed: &Signed, code: Option<&str>, key: Option<&[u8]>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO courses VALUES (?1, ?2, ?3, ?4) ON CONFLICT (id) DO UPDATE SET
               doc = excluded.doc, code = coalesce(excluded.code, code), key = coalesce(excluded.key, key)",
            params![id.to_string(), serde_json::to_string(signed)?, code, key],
        )?;
        Ok(())
    }

    pub fn projects(&self) -> Result<Vec<Uuid>> {
        let mut statement = self.conn.prepare_cached("SELECT id FROM projects ORDER BY rowid")?;
        let rows = statement.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.iter().filter_map(|t| Uuid::parse_str(t).ok()).collect())
    }

    /// Erwartete Prüfsumme des ersten Eintrags und einladende Person, falls das Projekt aus einer Einladung stammt.
    pub fn project(&self, id: &Uuid) -> Result<Option<(Option<String>, Option<String>)>> {
        let sql = "SELECT first, lead FROM projects WHERE id = ?1";
        Ok(self.conn.query_row(sql, [id.to_string()], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    pub fn put_project(&self, id: &Uuid, first: Option<&str>, lead: Option<&str>, course: Option<&Uuid>) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO projects VALUES (?1, ?2, ?3, ?4)",
            params![id.to_string(), first, lead, course.map(Uuid::to_string)],
        )?;
        Ok(())
    }

    pub fn chains(&self, project: &Uuid) -> Result<Chains> {
        let list = |chain| {
            self.json_list(
                "SELECT json FROM entries WHERE project = ?1 AND chain = ?2 ORDER BY seq",
                [project.to_string().as_str(), chain_name(chain)],
            )
        };
        Ok(Chains { lead: list(Chain::Lead)?, course: list(Chain::Course)? })
    }

    pub fn put_entry(&self, e: &Entry) -> Result<()> {
        self.conn.execute(
            "INSERT INTO entries VALUES (?1, ?2, ?3, ?4, ?5)",
            params![e.project.to_string(), chain_name(e.chain), e.seq, e.hash, serde_json::to_string(e)?],
        )?;
        Ok(())
    }

    /// Nimmt Einträge der alten Projektleitung hinter `base` aus der Kette. Sie bleiben als ungültig erhalten.
    pub fn cut_lead(&self, project: &Uuid, cut: &[Entry]) -> Result<()> {
        for e in cut {
            self.put_stray(e, false, crate::device::AFTER_HANDOVER)?;
            self.conn.execute(
                "DELETE FROM entries WHERE project = ?1 AND chain = 'lead' AND seq = ?2",
                params![project.to_string(), e.seq],
            )?;
        }
        Ok(())
    }

    pub fn put_stray(&self, e: &Entry, waiting: bool, reason: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO strays VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (hash) DO UPDATE SET waiting = excluded.waiting, reason = excluded.reason",
            params![
                e.hash,
                e.project.to_string(),
                chain_name(e.chain),
                e.seq,
                serde_json::to_string(e)?,
                waiting,
                reason
            ],
        )?;
        Ok(())
    }

    pub fn drop_stray(&self, hash: &str) -> Result<()> {
        self.conn.execute("DELETE FROM strays WHERE hash = ?1", [hash])?;
        Ok(())
    }

    pub fn strays(&self, project: &Uuid, waiting: bool) -> Result<Vec<Entry>> {
        self.json_list(
            "SELECT json FROM strays WHERE project = ?1 AND waiting = ?2 ORDER BY seq, chain",
            params![project.to_string(), waiting],
        )
    }

    pub fn sent(&self, project: &Uuid, person: &PersonId) -> Result<Option<(u32, u32)>> {
        let sql = "SELECT lead_seq, course_seq FROM sent WHERE project = ?1 AND person = ?2";
        let args = [project.to_string(), person.to_string()];
        Ok(self.conn.query_row(sql, args, |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    pub fn set_sent(&self, project: &Uuid, person: &PersonId, lead: u32, course: u32) -> Result<()> {
        self.conn.execute(
            "INSERT OR REPLACE INTO sent VALUES (?1, ?2, ?3, ?4)",
            params![project.to_string(), person.to_string(), lead, course],
        )?;
        Ok(())
    }

    /// Nach einer Übertragung: Alle bekommen alles neu, und jede eigene Abgabe wird neu geprüft. Was die alte
    /// Projektleitung zuletzt übernommen hatte, kann aus dem Protokoll gefallen sein.
    pub fn restart(&self, project: &Uuid) -> Result<()> {
        self.conn.execute("DELETE FROM sent WHERE project = ?1", [project.to_string()])?;
        self.conn.execute("UPDATE mine SET done = 0, sent_to = NULL WHERE project = ?1", [project.to_string()])?;
        Ok(())
    }

    /// Merkt sich eine Rückfrage. `false`: Danach wurde schon gefragt.
    pub fn ask_once(&self, project: &Uuid, lead: u32, course: u32) -> Result<bool> {
        let sql = "INSERT OR IGNORE INTO asked VALUES (?1, ?2, ?3)";
        Ok(self.conn.execute(sql, params![project.to_string(), lead, course])? == 1)
    }

    pub fn put_mine(&self, id: &str, project: &Uuid, signed: &Signed, secret: Option<&str>) -> Result<bool> {
        Ok(self.conn.execute(
            "INSERT OR IGNORE INTO mine (id, project, kind, json, secret) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, project.to_string(), signed.kind, serde_json::to_string(signed)?, secret],
        )? == 1)
    }

    pub fn mine(&self, project: &Uuid, all: bool) -> Result<Vec<Mine>> {
        let sql =
            "SELECT id, kind, json, secret, sent_to FROM mine WHERE project = ?1 AND (?2 OR done = 0) ORDER BY rowid";
        let mut statement = self.conn.prepare_cached(sql)?;
        let rows = statement
            .query_map(params![project.to_string(), all], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, kind, json, secret, sent_to)| {
                Ok(Mine { id, kind, signed: serde_json::from_str(&json)?, secret, sent_to })
            })
            .collect()
    }

    pub fn mine_done(&self, id: &str) -> Result<()> {
        self.conn.execute("UPDATE mine SET done = 1 WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn mine_sent_to(&self, id: &str, person: &PersonId) -> Result<()> {
        self.conn.execute("UPDATE mine SET sent_to = ?2 WHERE id = ?1", [id, person.as_str()])?;
        Ok(())
    }

    pub fn put_inbox(&self, id: &str, project: &Uuid, signed: &Signed) -> Result<()> {
        self.conn.execute(
            "INSERT INTO inbox (id, project, kind, json) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET done = 0",
            params![id, project.to_string(), signed.kind, serde_json::to_string(signed)?],
        )?;
        Ok(())
    }

    pub fn inbox(&self, project: &Uuid) -> Result<Vec<(String, Signed)>> {
        let sql = "SELECT id, json FROM inbox WHERE project = ?1 AND done = 0 ORDER BY rowid";
        let mut statement = self.conn.prepare_cached(sql)?;
        let rows = statement
            .query_map([project.to_string()], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter().map(|(id, json)| Ok((id, serde_json::from_str(&json)?))).collect()
    }

    pub fn inbox_done(&self, id: &str) -> Result<()> {
        self.conn.execute("UPDATE inbox SET done = 1 WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn put_outbox(&self, envelope: &Envelope) -> Result<()> {
        let sql = "INSERT INTO outbox (id, json) VALUES (?1, ?2)";
        self.conn.execute(sql, params![envelope.id.to_string(), serde_json::to_string(envelope)?])?;
        Ok(())
    }

    pub fn outbox(&self, limit: u32) -> Result<Vec<Envelope>> {
        self.json_list("SELECT json FROM outbox ORDER BY n LIMIT ?1", [limit])
    }

    pub fn sent_off(&self, ids: &[Uuid]) -> Result<()> {
        let mut statement = self.conn.prepare_cached("DELETE FROM outbox WHERE id = ?1")?;
        for id in ids {
            statement.execute([id.to_string()])?;
        }
        Ok(())
    }
}
