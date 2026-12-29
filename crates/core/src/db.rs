//! SQLite storage. One writer connection behind a mutex; WAL for readers.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::model::*;
use crate::util;

const SCHEMA: &str = include_str!("schema.sql");

pub struct Db {
    conn: Mutex<Connection>,
    path: PathBuf,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        Self::init(conn, path.to_path_buf())
    }

    pub fn in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn, PathBuf::from(":memory:"))
    }

    fn init(conn: Connection, path: PathBuf) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(SCHEMA)?;
        migrate_columns(&conn)?;
        let db = Self {
            conn: Mutex::new(conn),
            path,
        };
        db.seed_categories()?;
        Ok(db)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn seed_categories(&self) -> Result<()> {
        let defaults = [
            (
                "work",
                "Work",
                "#B984FF",
                "Работа и учёба: строить, писать, анализировать",
                0,
            ),
            (
                "personal",
                "Personal",
                "#6AADFF",
                "Личные дела, админ, сообщения вне работы",
                0,
            ),
            (
                "distraction",
                "Distraction",
                "#FF5950",
                "Ленты, видео и прочие незапланированные отвлечения",
                0,
            ),
            (
                "idle",
                "Idle",
                "#A0AEC0",
                "Экран включён, но ничего не происходило",
                1,
            ),
            (
                "system",
                "System",
                "#78786F",
                "Отрезок не удалось интерпретировать",
                0,
            ),
        ];
        let conn = self.lock();
        for (i, (id, name, color, desc, idle)) in defaults.iter().enumerate() {
            conn.execute(
                "INSERT INTO categories(id,name,color,description,is_idle,is_system,sort_order)
                 VALUES (?1,?2,?3,?4,?5,1,?6)
                 ON CONFLICT(id) DO NOTHING",
                params![id, name, color, desc, idle, i as i64],
            )?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------- frames

    pub fn insert_frame(&self, frame: &Frame, events: &[UiEventBucket]) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO frames(id,captured_at,app,window,url,document,focused,device,text,text_source,
                                snapshot_path,content_hash,simhash,idle,elements_json,trigger,visual_hash)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
             ON CONFLICT(id) DO NOTHING",
            params![
                frame.id,
                util::ts(frame.captured_at),
                frame.app,
                frame.window,
                frame.url,
                frame.document,
                frame.focused as i32,
                frame.device,
                frame.text,
                frame.text_source.as_str(),
                frame.snapshot_path,
                frame.content_hash,
                frame.simhash as i64,
                frame.idle as i32,
                serde_json::to_string(&frame.elements)?,
                frame.trigger.as_str(),
                frame.visual_hash as i64,
            ],
        )?;
        tx.execute(
            "INSERT INTO frames_fts(id,text,app,window) VALUES (?1,?2,?3,?4)",
            params![
                frame.id,
                frame.text.as_deref().unwrap_or(""),
                frame.app.as_deref().unwrap_or(""),
                frame.window.as_deref().unwrap_or(""),
            ],
        )?;
        for e in events {
            tx.execute(
                "INSERT INTO ui_events(at,clicks,keys,scroll,since_input_secs) VALUES (?1,?2,?3,?4,?5)",
                params![util::ts(e.at), e.clicks, e.keys, e.scroll,e.since_input_secs],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn frames_between(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<Frame>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,captured_at,app,window,url,document,focused,device,text,text_source,
                    snapshot_path,content_hash,simhash,idle,elements_json,trigger,visual_hash
             FROM frames WHERE captured_at >= ?1 AND captured_at < ?2
             ORDER BY captured_at ASC",
        )?;
        let rows = stmt.query_map(params![util::ts(from), util::ts(to)], row_to_frame)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Newest stored screenshot for an identical observation. Games and video
    /// change pixels without changing app/window/text; reusing the image the
    /// activity started with keeps one screenshot per stretch instead of one
    /// per animation frame.
    pub fn snapshot_for_hash(
        &self,
        hash: &str,
        since: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Option<String>> {
        let conn = self.lock();
        let path = conn
            .query_row(
                "SELECT snapshot_path FROM frames
                 WHERE content_hash = ?1 AND captured_at >= ?2 AND captured_at <= ?3
                   AND snapshot_path IS NOT NULL
                 ORDER BY captured_at DESC LIMIT 1",
                params![hash, util::ts(since), util::ts(until)],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        Ok(path)
    }

    pub fn frames_page(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        limit: u32,
    ) -> Result<Vec<Frame>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,captured_at,app,window,url,document,focused,device,text,text_source,
                    snapshot_path,content_hash,simhash,idle,elements_json,trigger,visual_hash
             FROM frames WHERE captured_at >= ?1 AND captured_at < ?2
             ORDER BY captured_at DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(
            params![util::ts(from), util::ts(to), limit.min(500)],
            row_to_frame,
        )?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_frame(&self, id: &str) -> Result<Option<Frame>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,captured_at,app,window,url,document,focused,device,text,text_source,
                    snapshot_path,content_hash,simhash,idle,elements_json,trigger,visual_hash
             FROM frames WHERE id = ?1",
        )?;
        Ok(stmt.query_row(params![id], row_to_frame).optional()?)
    }

    pub fn last_frame_at(&self) -> Result<Option<DateTime<Utc>>> {
        let conn = self.lock();
        let raw: Option<String> =
            conn.query_row("SELECT MAX(captured_at) FROM frames", [], |r| r.get(0))?;
        Ok(raw.and_then(|s| util::parse_ts(&s)))
    }

    // ------------------------------------------------------- capture events

    /// A focus change is kept even when the frame behind it was deduplicated,
    /// so a short switch still shows up in the day.
    pub fn insert_focus_event(&self, event: &FocusEvent) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO ui_events(at,kind,app,window) VALUES (?1,?2,?3,?4)",
            params![util::ts(event.at), event.kind, event.app, event.window],
        )?;
        Ok(())
    }

    pub fn insert_capture_event(&self, event: &CaptureEvent) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO capture_events(at,kind,detail) VALUES (?1,?2,?3)",
            params![util::ts(event.at), event.kind, event.detail],
        )?;
        Ok(())
    }

    pub fn capture_events_between(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<CaptureEvent>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT at,kind,detail FROM capture_events
             WHERE at >= ?1 AND at < ?2 ORDER BY at ASC",
        )?;
        let rows = stmt.query_map(params![util::ts(from), util::ts(to)], |r| {
            let raw: String = r.get(0)?;
            Ok(CaptureEvent {
                at: util::parse_ts(&raw).unwrap_or(from),
                kind: r.get(1)?,
                detail: r.get(2)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn frame_count(&self) -> Result<i64> {
        let conn = self.lock();
        Ok(conn.query_row("SELECT COUNT(*) FROM frames", [], |r| r.get(0))?)
    }

    pub fn input_between(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<UiEventBucket>> {
        let conn = self.lock();
        let mut stmt=conn.prepare("SELECT at,clicks,keys,scroll,since_input_secs FROM ui_events WHERE at>=?1 AND at<?2 AND kind='input' ORDER BY at")?;
        Ok(stmt
            .query_map(params![util::ts(from), util::ts(to)], |r| {
                Ok(UiEventBucket {
                    at: util::parse_ts(&r.get::<_, String>(0)?).unwrap_or(from),
                    clicks: r.get(1)?,
                    keys: r.get(2)?,
                    scroll: r.get(3)?,
                    since_input_secs: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn next_frame(&self, from: DateTime<Utc>) -> Result<Option<DateTime<Utc>>> {
        let raw: Option<String> = self.lock().query_row(
            "SELECT min(captured_at) FROM frames WHERE captured_at>=?1",
            [util::ts(from)],
            |r| r.get(0),
        )?;
        Ok(raw.and_then(|s| util::parse_ts(&s)))
    }

    pub fn history(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<ActivityCard>> {
        let conn = self.lock();
        let mut stmt=conn.prepare("SELECT id,day,start_at,end_at,active_minutes,title,summary,detailed_summary,category,subcategory,
                    facts_json,conversations_json,distractions_json,apps_primary,apps_secondary,relation,state,
                    producer,prompt_version,user_title,user_category,user_locked,created_at,updated_at
             FROM card_history WHERE start_at<?2 AND end_at>?1 ORDER BY rowid DESC")?;
        Ok(stmt
            .query_map(params![util::ts(from), util::ts(to)], row_to_card)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn search_frames(&self, q: &str, limit: u32) -> Result<Vec<Frame>> {
        let conn = self.lock();
        let fts = fts_query(q);
        if fts.is_empty() {
            return Ok(vec![]);
        }
        let mut stmt = conn.prepare(
            "SELECT f.id,f.captured_at,f.app,f.window,f.url,f.document,f.focused,f.device,f.text,
                    f.text_source,f.snapshot_path,f.content_hash,f.simhash,f.idle,f.elements_json,
                    f.trigger,f.visual_hash
             FROM frames_fts x JOIN frames f ON f.id = x.id
             WHERE frames_fts MATCH ?1 ORDER BY f.captured_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![fts, limit.min(100)], row_to_frame)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn search_frames_filtered(
        &self,
        q: &str,
        from: Option<DateTime<Utc>>,
        to: Option<DateTime<Utc>>,
        app: Option<&str>,
        limit: u32,
    ) -> Result<Vec<Frame>> {
        let conn = self.lock();
        let fts = fts_query(q);
        let from = from.map(util::ts);
        let to = to.map(util::ts);
        let app = app
            .filter(|a| !a.trim().is_empty())
            .map(|a| a.to_lowercase());
        let limit = limit.min(100);
        let mut out = Vec::new();
        if fts.is_empty() {
            let mut stmt = conn.prepare(
                "SELECT id,captured_at,app,window,url,document,focused,device,text,text_source,
                        snapshot_path,content_hash,simhash,idle,elements_json,trigger,visual_hash
                 FROM frames
                 WHERE (?1 IS NULL OR captured_at >= ?1)
                   AND (?2 IS NULL OR captured_at < ?2)
                   AND (?3 IS NULL OR lower(app) LIKE '%' || ?3 || '%')
                 ORDER BY captured_at DESC LIMIT ?4",
            )?;
            let rows = stmt.query_map(params![from, to, app, limit], row_to_frame)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT f.id,f.captured_at,f.app,f.window,f.url,f.document,f.focused,f.device,f.text,
                        f.text_source,f.snapshot_path,f.content_hash,f.simhash,f.idle,f.elements_json,
                        f.trigger,f.visual_hash
                 FROM frames_fts x JOIN frames f ON f.id = x.id
                 WHERE frames_fts MATCH ?1
                   AND (?2 IS NULL OR f.captured_at >= ?2)
                   AND (?3 IS NULL OR f.captured_at < ?3)
                   AND (?4 IS NULL OR lower(f.app) LIKE '%' || ?4 || '%')
                 ORDER BY f.captured_at DESC LIMIT ?5",
            )?;
            let rows = stmt.query_map(params![fts, from, to, app, limit], row_to_frame)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn delete_frames_before(&self, cutoff: DateTime<Utc>) -> Result<usize> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM activity_signals WHERE at < ?1",
            [util::ts(cutoff)],
        )?;
        let ids: Vec<String> = {
            let mut stmt = tx.prepare("SELECT id FROM frames WHERE captured_at < ?1")?;
            let rows = stmt.query_map(params![util::ts(cutoff)], |r| r.get::<_, String>(0))?;
            rows.collect::<std::result::Result<_, _>>()?
        };
        for id in &ids {
            tx.execute("DELETE FROM frames_fts WHERE id = ?1", params![id])?;
        }
        tx.execute(
            "DELETE FROM frames WHERE captured_at < ?1",
            params![util::ts(cutoff)],
        )?;
        tx.commit()?;
        Ok(ids.len())
    }

    // --------------------------------------------------------------- windows

    pub fn upsert_window(&self, w: &JournalWindow) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO journal_windows(id,start_at,end_at,status,attempt,evidence_hash,prompt_version,model,error,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10)
             ON CONFLICT(id) DO UPDATE SET
               status=excluded.status, attempt=excluded.attempt, evidence_hash=excluded.evidence_hash,
               prompt_version=excluded.prompt_version, model=excluded.model, error=excluded.error,
               updated_at=excluded.updated_at",
            params![
                w.id,
                util::ts(w.start_at),
                util::ts(w.end_at),
                w.status.as_str(),
                w.attempt,
                w.evidence_hash,
                w.prompt_version,
                w.model,
                w.error,
                util::ts(Utc::now()),
            ],
        )?;
        Ok(())
    }

    pub fn window_by_span(
        &self,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Option<JournalWindow>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,start_at,end_at,status,attempt,evidence_hash,prompt_version,model,error
             FROM journal_windows WHERE start_at=?1 AND end_at=?2",
        )?;
        Ok(stmt
            .query_row(params![util::ts(start), util::ts(end)], row_to_window)
            .optional()?)
    }

    pub fn recent_windows(&self, limit: u32) -> Result<Vec<JournalWindow>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,start_at,end_at,status,attempt,evidence_hash,prompt_version,model,error
             FROM journal_windows ORDER BY end_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], row_to_window)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn next_unfinished_window(&self, max_attempts: u32) -> Result<Option<JournalWindow>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,start_at,end_at,status,attempt,evidence_hash,prompt_version,model,error
             FROM journal_windows
             WHERE (status IN ('pending','processing') OR
                 (status='failed' AND (attempt < ?1 OR (model='mock' AND prompt_version != ?3))))
               AND end_at <= ?2
             ORDER BY status='pending' DESC,start_at ASC LIMIT 1",
        )?;
        Ok(stmt
            .query_row(
                params![
                    max_attempts,
                    util::ts(Utc::now()),
                    crate::journal::schema::CARDS_PROMPT_VERSION
                ],
                row_to_window,
            )
            .optional()?)
    }

    pub fn window_counts(&self) -> Result<(i64, i64)> {
        let conn = self.lock();
        let pending: i64 = conn.query_row(
            "SELECT COUNT(*) FROM journal_windows WHERE status IN ('pending','processing')",
            [],
            |r| r.get(0),
        )?;
        let failed: i64 = conn.query_row(
            "SELECT COUNT(*) FROM journal_windows WHERE status='failed'",
            [],
            |r| r.get(0),
        )?;
        Ok((pending, failed))
    }

    // ----------------------------------------------------------------- cards

    pub fn insert_card(&self, card: &ActivityCard) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO journal_cards(id,day,start_at,end_at,active_minutes,title,summary,detailed_summary,
                    category,subcategory,facts_json,conversations_json,distractions_json,apps_primary,apps_secondary,
                    relation,state,producer,prompt_version,user_title,user_category,user_locked,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24)",
            params![
                card.id,
                card.day.to_string(),
                util::ts(card.start),
                util::ts(card.end),
                card.active_minutes,
                card.title,
                card.summary,
                card.detailed_summary,
                card.category,
                card.subcategory,
                serde_json::to_string(&card.facts)?,
                serde_json::to_string(&card.conversations)?,
                serde_json::to_string(&card.distractions)?,
                card.apps.primary,
                card.apps.secondary,
                card.relation.as_str(),
                card.state.as_str(),
                card.producer,
                card.prompt_version,
                card.user_title,
                card.user_category,
                card.user_locked as i32,
                util::ts(card.created_at),
                util::ts(card.updated_at),
            ],
        )?;
        Ok(())
    }

    pub fn replace_window_cards(&self, window_id: &str, cards: &[ActivityCard]) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let span = tx
            .query_row(
                "SELECT start_at,end_at FROM journal_windows WHERE id=?1",
                [window_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?;
        let Some((from, to)) = span else {
            return Ok(());
        };
        // Read edits inside the write transaction: an edit made during inference wins.
        let mut stmt=tx.prepare("SELECT id,day,start_at,end_at,active_minutes,title,summary,detailed_summary,category,subcategory,
                    facts_json,conversations_json,distractions_json,apps_primary,apps_secondary,relation,state,
                    producer,prompt_version,user_title,user_category,user_locked,created_at,updated_at
             FROM journal_cards WHERE start_at<?2 AND end_at>?1 ORDER BY start_at")?;
        let old = stmt
            .query_map(params![from, to], row_to_card)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);
        let mut new = cards.to_vec();
        let mut tails = vec![];
        for c in old {
            if c.user_locked || c.user_category.is_some() || c.user_title.is_some() {
                new = new
                    .iter()
                    .flat_map(|x| subtract(x, c.start, c.end))
                    .collect();
            } else {
                tx.execute("DELETE FROM journal_cards WHERE id=?1", [&c.id])?;
                tails.extend(subtract(
                    &c,
                    util::parse_ts(&from).unwrap(),
                    util::parse_ts(&to).unwrap(),
                ));
            }
        }
        for (card, window_id) in new
            .iter()
            .map(|c| (c, Some(window_id)))
            .chain(tails.iter().map(|c| (c, None)))
        {
            tx.execute(
                "DELETE FROM journal_recaps WHERE day=?1",
                [card.day.to_string()],
            )?;
            tx.execute(
                "INSERT INTO journal_cards(id,day,start_at,end_at,active_minutes,title,summary,detailed_summary,
                        category,subcategory,facts_json,conversations_json,distractions_json,apps_primary,apps_secondary,
                        relation,state,producer,prompt_version,user_title,user_category,user_locked,created_at,updated_at,window_id)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25)",
                params![
                    card.id,
                    card.day.to_string(),
                    util::ts(card.start),
                    util::ts(card.end),
                    card.active_minutes,
                    card.title,
                    card.summary,
                    card.detailed_summary,
                    card.category,
                    card.subcategory,
                    serde_json::to_string(&card.facts)?,
                    serde_json::to_string(&card.conversations)?,
                    serde_json::to_string(&card.distractions)?,
                    card.apps.primary,
                    card.apps.secondary,
                    card.relation.as_str(),
                    card.state.as_str(),
                    card.producer,
                    card.prompt_version,
                    card.user_title,
                    card.user_category,
                    card.user_locked as i32,
                    util::ts(card.created_at),
                    util::ts(card.updated_at),
                    window_id,
                ],
            )?;
        }
        tx.execute(
            "UPDATE journal_windows SET status='done',error=NULL WHERE id=?1",
            [window_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn cards_for_day(&self, day: NaiveDate) -> Result<Vec<ActivityCard>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,day,start_at,end_at,active_minutes,title,summary,detailed_summary,category,subcategory,
                    facts_json,conversations_json,distractions_json,apps_primary,apps_secondary,relation,state,
                    producer,prompt_version,user_title,user_category,user_locked,created_at,updated_at
             FROM journal_cards WHERE day = ?1 ORDER BY start_at ASC",
        )?;
        let rows = stmt.query_map(params![day.to_string()], row_to_card)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn cards_between(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<ActivityCard>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,day,start_at,end_at,active_minutes,title,summary,detailed_summary,category,subcategory,
                    facts_json,conversations_json,distractions_json,apps_primary,apps_secondary,relation,state,
                    producer,prompt_version,user_title,user_category,user_locked,created_at,updated_at
             FROM journal_cards WHERE start_at < ?2 AND end_at > ?1 ORDER BY start_at ASC",
        )?;
        let rows = stmt.query_map(params![util::ts(from), util::ts(to)], row_to_card)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn get_card(&self, id: &str) -> Result<Option<ActivityCard>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,day,start_at,end_at,active_minutes,title,summary,detailed_summary,category,subcategory,
                    facts_json,conversations_json,distractions_json,apps_primary,apps_secondary,relation,state,
                    producer,prompt_version,user_title,user_category,user_locked,created_at,updated_at
             FROM journal_cards WHERE id=?1",
        )?;
        Ok(stmt.query_row(params![id], row_to_card).optional()?)
    }

    pub fn update_card_user(
        &self,
        id: &str,
        title: Option<String>,
        category: Option<String>,
        locked: Option<bool>,
    ) -> Result<Option<ActivityCard>> {
        {
            let conn = self.lock();
            let exists: Option<String> = conn
                .query_row(
                    "SELECT id FROM journal_cards WHERE id=?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Ok(None);
            }
            conn.execute(
                "UPDATE journal_cards SET
                    user_title = COALESCE(?2, user_title),
                    user_category = COALESCE(?3, user_category),
                    user_locked = COALESCE(?4, user_locked),
                    updated_at = ?5
                 WHERE id = ?1",
                params![
                    id,
                    title,
                    category,
                    locked.map(|b| b as i32),
                    util::ts(Utc::now())
                ],
            )?;
        }
        self.get_card(id)
    }

    pub fn card_count(&self) -> Result<i64> {
        let conn = self.lock();
        Ok(conn.query_row("SELECT COUNT(*) FROM journal_cards", [], |r| r.get(0))?)
    }

    // ------------------------------------------------------------ categories

    pub fn categories(&self) -> Result<Vec<Category>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,name,color,description,is_idle,is_system,sort_order FROM categories ORDER BY sort_order,id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Category {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                description: r.get(3)?,
                is_idle: r.get::<_, i64>(4)? != 0,
                is_system: r.get::<_, i64>(5)? != 0,
                sort_order: r.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_category(&self, c: &Category) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO categories(id,name,color,description,is_idle,is_system,sort_order)
             VALUES (?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name,color=excluded.color,
               description=excluded.description,is_idle=excluded.is_idle,sort_order=excluded.sort_order",
            params![c.id, c.name, c.color, c.description, c.is_idle as i32, c.is_system as i32, c.sort_order],
        )?;
        Ok(())
    }

    // ---------------------------------------------------------------- recaps

    pub fn recap(&self, day: NaiveDate) -> Result<Option<Recap>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT day,summary,done_json,next_json,focus_note,card_lines_json,cards_hash,status,model,
                    prompt_version,error,generated_at FROM journal_recaps WHERE day=?1",
        )?;
        Ok(stmt
            .query_row(params![day.to_string()], |r| {
                let done: String = r.get(2)?;
                let next: String = r.get(3)?;
                let lines: String = r.get(5)?;
                let generated: String = r.get(11)?;
                Ok(Recap {
                    day: parse_day(&r.get::<_, String>(0)?),
                    summary: r.get(1)?,
                    done: serde_json::from_str(&done).unwrap_or_default(),
                    next: serde_json::from_str(&next).unwrap_or_default(),
                    focus_note: r.get(4)?,
                    card_lines: serde_json::from_str(&lines).unwrap_or_default(),
                    cards_hash: r.get(6)?,
                    status: r.get(7)?,
                    model: r.get(8)?,
                    prompt_version: r.get(9)?,
                    error: r.get(10)?,
                    generated_at: util::parse_ts(&generated).unwrap_or_else(Utc::now),
                })
            })
            .optional()?)
    }

    pub fn save_recap(&self, recap: &Recap) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO journal_recaps(day,summary,done_json,next_json,focus_note,card_lines_json,cards_hash,
                    status,model,prompt_version,error,generated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
             ON CONFLICT(day) DO UPDATE SET summary=excluded.summary,done_json=excluded.done_json,
               next_json=excluded.next_json,focus_note=excluded.focus_note,card_lines_json=excluded.card_lines_json,
               cards_hash=excluded.cards_hash,status=excluded.status,model=excluded.model,
               prompt_version=excluded.prompt_version,error=excluded.error,generated_at=excluded.generated_at",
            params![
                recap.day.to_string(),
                recap.summary,
                serde_json::to_string(&recap.done)?,
                serde_json::to_string(&recap.next)?,
                recap.focus_note,
                serde_json::to_string(&recap.card_lines)?,
                recap.cards_hash,
                recap.status,
                recap.model,
                recap.prompt_version,
                recap.error,
                util::ts(recap.generated_at),
            ],
        )?;
        Ok(())
    }

    // --------------------------------------------------------------- focus

    pub fn active_intention(&self) -> Result<Option<FocusIntention>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,title,project,started_at,ended_at FROM focus_intentions
             WHERE ended_at IS NULL ORDER BY started_at DESC LIMIT 1",
        )?;
        Ok(stmt
            .query_row([], |r| {
                Ok(FocusIntention {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    project: r.get(2)?,
                    started_at: util::parse_ts(&r.get::<_, String>(3)?).unwrap_or_else(Utc::now),
                    ended_at: r
                        .get::<_, Option<String>>(4)?
                        .and_then(|s| util::parse_ts(&s)),
                    active: true,
                })
            })
            .optional()?)
    }

    pub fn start_intention(&self, title: &str, project: Option<&str>) -> Result<FocusIntention> {
        let now = Utc::now();
        let id = uuid::Uuid::now_v7().to_string();
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE focus_intentions SET ended_at=?1 WHERE ended_at IS NULL",
            params![util::ts(now)],
        )?;
        tx.execute(
            "INSERT INTO focus_intentions(id,title,project,started_at) VALUES (?1,?2,?3,?4)",
            params![id, title, project, util::ts(now)],
        )?;
        tx.commit()?;
        Ok(FocusIntention {
            id,
            title: title.to_string(),
            project: project.map(str::to_string),
            started_at: now,
            ended_at: None,
            active: true,
        })
    }

    pub fn end_intention(&self, id: &str) -> Result<bool> {
        let conn = self.lock();
        let changed = conn.execute(
            "UPDATE focus_intentions SET ended_at=?2 WHERE id=?1 AND ended_at IS NULL",
            params![id, util::ts(Utc::now())],
        )?;
        Ok(changed > 0)
    }

    pub fn record_focus_state(
        &self,
        intention_id: Option<&str>,
        relation: Relation,
        confidence: f32,
        reason: &str,
    ) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO focus_state(intention_id,relation,confidence,reason,observed_at)
             VALUES (?1,?2,?3,?4,?5)",
            params![
                intention_id,
                relation.as_str(),
                confidence as f64,
                reason,
                util::ts(Utc::now())
            ],
        )?;
        Ok(())
    }

    // ------------------------------------------------------------- meetings

    pub fn upsert_meeting(&self, m: &Meeting) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO meetings(id,day,start_at,end_at,title,app,participants,note,summary,
                    detected,created_at,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11)
             ON CONFLICT(id) DO UPDATE SET end_at=excluded.end_at, title=excluded.title,
               participants=excluded.participants, summary=excluded.summary,
               detected=excluded.detected, updated_at=excluded.updated_at",
            params![
                m.id,
                m.day.to_string(),
                util::ts(m.start),
                util::ts(m.end),
                m.title,
                m.app,
                serde_json::to_string(&m.participants)?,
                m.note,
                m.summary,
                m.detected as i32,
                util::ts(m.updated_at),
            ],
        )?;
        Ok(())
    }

    pub fn meetings_for_day(&self, day: NaiveDate) -> Result<Vec<Meeting>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,day,start_at,end_at,title,app,participants,note,summary,detected,updated_at
             FROM meetings WHERE day=?1 ORDER BY start_at ASC",
        )?;
        let rows = stmt.query_map(params![day.to_string()], row_to_meeting)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn update_meeting_note(&self, id: &str, note: &str) -> Result<Option<Meeting>> {
        {
            let conn = self.lock();
            conn.execute(
                "UPDATE meetings SET note=?2, updated_at=?3 WHERE id=?1",
                params![id, note, util::ts(Utc::now())],
            )?;
        }
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,day,start_at,end_at,title,app,participants,note,summary,detected,updated_at
             FROM meetings WHERE id=?1",
        )?;
        Ok(stmt.query_row(params![id], row_to_meeting).optional()?)
    }

    // ------------------------------------------------------------ rebuild

    pub fn window_id_for_card(&self, id: &str) -> Result<Option<String>> {
        let conn = self.lock();
        Ok(conn
            .query_row(
                "SELECT window_id FROM journal_cards WHERE id=?1",
                params![id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten())
    }

    pub fn window_span_for_card(&self, id: &str) -> Result<Option<(DateTime<Utc>, DateTime<Utc>)>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT w.start_at,w.end_at FROM journal_cards c
             JOIN journal_windows w ON w.id = c.window_id WHERE c.id=?1",
        )?;
        Ok(stmt
            .query_row(params![id], |r| {
                let start = util::parse_ts(&r.get::<_, String>(0)?).unwrap_or_else(Utc::now);
                let end = util::parse_ts(&r.get::<_, String>(1)?).unwrap_or_else(Utc::now);
                Ok((start, end))
            })
            .optional()?)
    }

    pub fn clear_window(&self, window_id: &str) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM journal_cards WHERE window_id=?1 AND user_locked=0",
            params![window_id],
        )?;
        tx.execute(
            "DELETE FROM journal_windows WHERE id=?1",
            params![window_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn clear_day(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM journal_cards WHERE start_at >= ?1 AND start_at < ?2 AND user_locked=0",
            params![util::ts(from), util::ts(to)],
        )?;
        tx.execute(
            "DELETE FROM journal_windows WHERE start_at >= ?1 AND start_at < ?2",
            params![util::ts(from), util::ts(to)],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn all_apps(&self) -> Result<Vec<String>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT app, COUNT(*) c FROM frames WHERE app IS NOT NULL AND app != ''
             GROUP BY app ORDER BY c DESC LIMIT 30",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    // ----------------------------------------------------------- state/runs

    pub fn finalize_before(&self, cutoff: DateTime<Utc>) -> Result<()> {
        self.lock().execute(
            "UPDATE journal_cards SET state='final' WHERE state='provisional' AND end_at<=?1",
            [util::ts(cutoff)],
        )?;
        Ok(())
    }

    pub fn state_get(&self, key: &str) -> Result<Option<String>> {
        let conn = self.lock();
        Ok(conn
            .query_row(
                "SELECT value FROM journal_state WHERE key=?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn state_set(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO journal_state(key,value) VALUES (?1,?2)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn insert_run(&self, run: &RunRecord) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO journal_runs(id,kind,model,prompt_version,window_id,input_chars,output_chars,
                    latency_ms,ok,error,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                run.id,
                run.kind,
                run.model,
                run.prompt_version,
                run.window_id,
                run.input_chars as i64,
                run.output_chars as i64,
                run.latency_ms as i64,
                run.ok as i32,
                run.error,
                util::ts(run.created_at),
            ],
        )?;
        Ok(())
    }

    pub fn recent_runs(&self, limit: u32) -> Result<Vec<RunRecord>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id,kind,model,prompt_version,window_id,input_chars,output_chars,latency_ms,ok,error,created_at
             FROM journal_runs ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok(RunRecord {
                id: r.get(0)?,
                kind: r.get(1)?,
                model: r.get(2)?,
                prompt_version: r.get(3)?,
                window_id: r.get(4)?,
                input_chars: r.get::<_, i64>(5)? as usize,
                output_chars: r.get::<_, i64>(6)? as usize,
                latency_ms: r.get::<_, i64>(7)? as u64,
                ok: r.get::<_, i64>(8)? != 0,
                error: r.get(9)?,
                created_at: util::parse_ts(&r.get::<_, String>(10)?).unwrap_or_else(Utc::now),
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn last_journal_at(&self) -> Result<Option<DateTime<Utc>>> {
        let conn = self.lock();
        let raw: Option<String> = conn.query_row(
            "SELECT MAX(created_at) FROM journal_runs WHERE kind='cards'",
            [],
            |r| r.get(0),
        )?;
        Ok(raw.and_then(|s| util::parse_ts(&s)))
    }
}

fn subtract(c: &ActivityCard, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<ActivityCard> {
    if c.end <= from || c.start >= to {
        return vec![c.clone()];
    }
    [(c.start, from), (to, c.end)]
        .into_iter()
        .filter(|(s, e)| e > s)
        .map(|(start, end)| {
            let mut part = c.clone();
            part.id = uuid::Uuid::now_v7().to_string();
            part.start = start;
            part.end = end;
            part.active_minutes = ((end - start).num_seconds() as f64
                / (c.end - c.start).num_seconds().max(1) as f64
                * c.active_minutes as f64)
                .round() as u32;
            part
        })
        .collect()
}

fn parse_day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .unwrap_or_else(|_| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap())
}

fn row_to_meeting(r: &rusqlite::Row<'_>) -> rusqlite::Result<Meeting> {
    let participants: String = r.get(6)?;
    Ok(Meeting {
        id: r.get(0)?,
        day: parse_day(&r.get::<_, String>(1)?),
        start: util::parse_ts(&r.get::<_, String>(2)?).unwrap_or_else(Utc::now),
        end: util::parse_ts(&r.get::<_, String>(3)?).unwrap_or_else(Utc::now),
        title: r.get(4)?,
        app: r.get(5)?,
        participants: serde_json::from_str(&participants).unwrap_or_default(),
        note: r.get(7)?,
        summary: r.get(8)?,
        detected: r.get::<_, i64>(9)? != 0,
        updated_at: util::parse_ts(&r.get::<_, String>(10)?).unwrap_or_else(Utc::now),
    })
}

fn row_to_frame(r: &rusqlite::Row<'_>) -> rusqlite::Result<Frame> {
    let elements_json: String = r.get(14)?;
    Ok(Frame {
        id: r.get(0)?,
        captured_at: util::parse_ts(&r.get::<_, String>(1)?).unwrap_or_else(Utc::now),
        app: r.get(2)?,
        window: r.get(3)?,
        url: r.get(4)?,
        document: r.get(5)?,
        focused: r.get::<_, i64>(6)? != 0,
        device: r.get(7)?,
        text: r.get(8)?,
        text_source: TextSource::from_str(&r.get::<_, String>(9)?),
        snapshot_path: r.get(10)?,
        content_hash: r.get(11)?,
        simhash: r.get::<_, i64>(12)? as u64,
        idle: r.get::<_, i64>(13)? != 0,
        trigger: CaptureTrigger::from_str(&r.get::<_, String>(15)?),
        visual_hash: r.get::<_, i64>(16)? as u64,
        elements: serde_json::from_str(&elements_json).unwrap_or_default(),
    })
}

/// Adds columns introduced after a database was created. `CREATE TABLE IF NOT
/// EXISTS` leaves existing tables alone, so every additive schema change needs
/// an explicit ALTER here. Defaults keep old rows readable.
fn migrate_columns(conn: &Connection) -> Result<()> {
    fn add(conn: &Connection, table: &str, column: &str, ddl: &str) -> Result<()> {
        let exists = {
            let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
            let mut names = stmt.query_map([], |row| row.get::<_, String>(1))?;
            names.by_ref().flatten().any(|name| name == column)
        };
        if !exists {
            conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {ddl}"))?;
        }
        Ok(())
    }
    add(conn, "frames", "trigger", "TEXT NOT NULL DEFAULT 'timer'")?;
    add(conn, "frames", "visual_hash", "INTEGER NOT NULL DEFAULT 0")?;
    add(conn, "ui_events", "kind", "TEXT NOT NULL DEFAULT 'input'")?;
    add(conn, "ui_events", "app", "TEXT")?;
    add(conn, "ui_events", "window", "TEXT")?;
    add(conn, "ui_events", "since_input_secs", "INTEGER")?;
    Ok(())
}

fn row_to_window(r: &rusqlite::Row<'_>) -> rusqlite::Result<JournalWindow> {
    Ok(JournalWindow {
        id: r.get(0)?,
        start_at: util::parse_ts(&r.get::<_, String>(1)?).unwrap_or_else(Utc::now),
        end_at: util::parse_ts(&r.get::<_, String>(2)?).unwrap_or_else(Utc::now),
        status: WindowStatus::from_str(&r.get::<_, String>(3)?),
        attempt: r.get::<_, i64>(4)? as u32,
        evidence_hash: r.get(5)?,
        prompt_version: r.get(6)?,
        model: r.get(7)?,
        error: r.get(8)?,
    })
}

fn row_to_card(r: &rusqlite::Row<'_>) -> rusqlite::Result<ActivityCard> {
    let facts: String = r.get(10)?;
    let convs: String = r.get(11)?;
    let distractions: String = r.get(12)?;
    Ok(ActivityCard {
        id: r.get(0)?,
        day: parse_day(&r.get::<_, String>(1)?),
        start: util::parse_ts(&r.get::<_, String>(2)?).unwrap_or_else(Utc::now),
        end: util::parse_ts(&r.get::<_, String>(3)?).unwrap_or_else(Utc::now),
        active_minutes: r.get::<_, i64>(4)? as u32,
        title: r.get(5)?,
        summary: r.get(6)?,
        detailed_summary: r.get(7)?,
        category: r.get(8)?,
        subcategory: r.get(9)?,
        facts: serde_json::from_str(&facts).unwrap_or_default(),
        conversations: serde_json::from_str(&convs).unwrap_or_default(),
        distractions: serde_json::from_str(&distractions).unwrap_or_default(),
        apps: Apps {
            primary: r.get(13)?,
            secondary: r.get(14)?,
        },
        relation: Relation::from_str(&r.get::<_, String>(15)?),
        state: CardState::from_str(&r.get::<_, String>(16)?),
        producer: r.get(17)?,
        prompt_version: r.get(18)?,
        user_title: r.get(19)?,
        user_category: r.get(20)?,
        user_locked: r.get::<_, i64>(21)? != 0,
        created_at: util::parse_ts(&r.get::<_, String>(22)?).unwrap_or_else(Utc::now),
        updated_at: util::parse_ts(&r.get::<_, String>(23)?).unwrap_or_else(Utc::now),
    })
}

/// Turns free text into a forgiving FTS5 query: every token is quoted, the last
/// token is a prefix. Quoting makes user punctuation harmless.
pub fn fts_query(q: &str) -> String {
    let tokens: Vec<String> = q
        .split_whitespace()
        .filter(|t| t.chars().any(|c| c.is_alphanumeric()))
        .map(|t| t.replace('"', " "))
        .collect();
    if tokens.is_empty() {
        return String::new();
    }
    let mut parts = Vec::new();
    for (i, t) in tokens.iter().enumerate() {
        if i + 1 == tokens.len() {
            parts.push(format!("\"{t}\"*"));
        } else {
            parts.push(format!("\"{t}\""));
        }
    }
    parts.join(" AND ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn frame(at: DateTime<Utc>, app: &str, text: &str) -> Frame {
        Frame {
            id: uuid::Uuid::now_v7().to_string(),
            captured_at: at,
            app: Some(app.into()),
            window: Some(format!("{app} window")),
            url: None,
            document: None,
            focused: true,
            device: None,
            text: Some(text.into()),
            text_source: TextSource::Accessibility,
            snapshot_path: None,
            content_hash: util::hash_hex(text.as_bytes()),
            simhash: util::simhash(text),
            idle: false,
            trigger: CaptureTrigger::Timer,
            visual_hash: 0,
            elements: vec![],
        }
    }

    #[test]
    fn identical_observation_reuses_recent_snapshot() {
        let db = Db::in_memory().unwrap();
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let mut first = frame(at, "Fortnite", "Fortnite");
        first.snapshot_path = Some("aa/bb/first.webp".into());
        db.insert_frame(&first, &[]).unwrap();
        let mut second = frame(at + chrono::Duration::minutes(3), "Fortnite", "Fortnite");
        second.snapshot_path = Some("cc/dd/second.webp".into());
        db.insert_frame(&second, &[]).unwrap();

        let found = db
            .snapshot_for_hash(
                &first.content_hash,
                at - chrono::Duration::minutes(15),
                at + chrono::Duration::minutes(5),
            )
            .unwrap();
        assert_eq!(found.as_deref(), Some("cc/dd/second.webp"));

        let stale = db
            .snapshot_for_hash(
                &first.content_hash,
                at + chrono::Duration::minutes(4),
                at + chrono::Duration::minutes(5),
            )
            .unwrap();
        assert_eq!(stale, None);
    }

    #[test]
    fn frames_roundtrip_and_search() {
        let db = Db::in_memory().unwrap();
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        db.insert_frame(&frame(at, "Code", "refactoring the journal worker"), &[])
            .unwrap();
        let got = db
            .frames_between(
                at - chrono::Duration::hours(1),
                at + chrono::Duration::hours(1),
            )
            .unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].app.as_deref(), Some("Code"));
        let found = db.search_frames("journal", 10).unwrap();
        assert_eq!(found.len(), 1);
        assert!(db.search_frames("!!!", 10).unwrap().is_empty());
    }

    #[test]
    fn old_databases_get_the_new_capture_columns() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.sqlite");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE frames (
                    id TEXT PRIMARY KEY, captured_at TEXT NOT NULL, app TEXT, window TEXT,
                    url TEXT, document TEXT, focused INTEGER NOT NULL DEFAULT 1, device TEXT,
                    text TEXT, text_source TEXT NOT NULL DEFAULT 'none', snapshot_path TEXT,
                    content_hash TEXT NOT NULL DEFAULT '', simhash INTEGER NOT NULL DEFAULT 0,
                    idle INTEGER NOT NULL DEFAULT 0, elements_json TEXT NOT NULL DEFAULT '[]'
                );
                CREATE TABLE ui_events (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL,
                    clicks INTEGER NOT NULL DEFAULT 0, keys INTEGER NOT NULL DEFAULT 0,
                    scroll INTEGER NOT NULL DEFAULT 0
                );",
            )
            .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let mut f = frame(at, "Code", "migrated frame");
        f.trigger = CaptureTrigger::WindowChange;
        f.visual_hash = 42;
        db.insert_frame(&f, &[]).unwrap();
        let got = db.get_frame(&f.id).unwrap().unwrap();
        assert_eq!(got.trigger, CaptureTrigger::WindowChange);
        assert_eq!(got.visual_hash, 42);
    }

    #[test]
    fn capture_events_roundtrip_in_time_order() {
        let db = Db::in_memory().unwrap();
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        for (offset, kind) in [(2, "screen_unlocked"), (0, "screen_locked")] {
            db.insert_capture_event(&CaptureEvent {
                at: at + chrono::Duration::minutes(offset),
                kind: kind.into(),
                detail: String::new(),
            })
            .unwrap();
        }
        let got = db
            .capture_events_between(
                at - chrono::Duration::hours(1),
                at + chrono::Duration::hours(1),
            )
            .unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].kind, "screen_locked");
        assert_eq!(got[1].kind, "screen_unlocked");
    }

    #[test]
    fn user_edit_wins_over_regeneration() {
        let db = Db::in_memory().unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        let at = Utc.with_ymd_and_hms(2026, 3, 1, 10, 0, 0).unwrap();
        let card = ActivityCard {
            id: "c1".into(),
            day,
            start: at,
            end: at + chrono::Duration::minutes(30),
            active_minutes: 30,
            title: "Writing".into(),
            summary: String::new(),
            detailed_summary: String::new(),
            category: "work".into(),
            subcategory: None,
            facts: vec![],
            conversations: vec![],
            distractions: vec![],
            apps: Apps::default(),
            relation: Relation::OtherWork,
            state: CardState::Final,
            producer: "mock".into(),
            prompt_version: "v1".into(),
            user_title: None,
            user_category: None,
            user_locked: false,
            created_at: at,
            updated_at: at,
        };
        db.insert_card(&card).unwrap();
        let edited = db
            .update_card_user("c1", Some("My title".into()), None, Some(true))
            .unwrap()
            .unwrap();
        assert_eq!(edited.display_title(), "My title");
        assert!(edited.user_locked);
        db.replace_window_cards("w1", &[]).unwrap();
        assert!(db.get_card("c1").unwrap().is_some());
        let _ = day;
    }

    #[test]
    fn categories_are_seeded() {
        let db = Db::in_memory().unwrap();
        let cats = db.categories().unwrap();
        assert!(cats.iter().any(|c| c.id == "work"));
        assert!(cats.iter().any(|c| c.id == "idle" && c.is_idle));
    }
}
