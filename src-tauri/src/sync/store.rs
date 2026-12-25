use rusqlite::{Connection, OptionalExtension, params};

use crate::db::{AppError, Db, now_iso};

use super::runtime::PeerRow;

pub fn get_peer(db: &Db) -> Result<Option<PeerRow>, AppError> {
    let conn = db.lock()?;
    get_peer_conn(&conn)
}

pub fn get_peer_conn(conn: &Connection) -> Result<Option<PeerRow>, AppError> {
    Ok(conn
        .query_row(
            "SELECT device_id, device_name, recv_seq, last_addr, paired_at, last_synced_at
             FROM sync_peers LIMIT 1",
            [],
            |row| {
                Ok(PeerRow {
                    device_id: row.get(0)?,
                    device_name: row.get(1)?,
                    recv_seq: row.get(2)?,
                    last_addr: row.get(3)?,
                    paired_at: row.get(4)?,
                    last_synced_at: row.get(5)?,
                })
            },
        )
        .optional()?)
}

pub fn save_peer(
    db: &Db,
    device_id: &str,
    device_name: &str,
    last_addr: &str,
) -> Result<(), AppError> {
    let conn = db.lock()?;
    save_peer_conn(&conn, device_id, device_name, last_addr)
}

pub fn save_peer_conn(
    conn: &Connection,
    device_id: &str,
    device_name: &str,
    last_addr: &str,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO sync_peers (device_id, device_name, recv_seq, last_addr, paired_at)
         VALUES (?1, ?2, 0, ?3, ?4)
         ON CONFLICT(device_id) DO UPDATE SET
           device_name = excluded.device_name,
           last_addr = CASE WHEN excluded.last_addr <> '' THEN excluded.last_addr ELSE sync_peers.last_addr END,
           paired_at = excluded.paired_at",
        params![device_id, device_name, last_addr, now_iso()],
    )?;
    Ok(())
}

pub fn set_peer_addr(db: &Db, device_id: &str, addr: &str) -> Result<(), AppError> {
    let conn = db.lock()?;
    conn.execute(
        "UPDATE sync_peers SET last_addr = ?1 WHERE device_id = ?2",
        params![addr, device_id],
    )?;
    Ok(())
}

/// 只在收到/发出并成功合并一批后调用；recv_seq 单调不减。
pub fn advance_peer_recv_seq(
    conn: &Connection,
    device_id: &str,
    recv_seq: i64,
    synced_at: &str,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_peers
         SET recv_seq = MAX(recv_seq, ?1), last_synced_at = ?2
         WHERE device_id = ?3",
        params![recv_seq, synced_at, device_id],
    )?;
    Ok(())
}

pub fn touch_peer_synced(
    conn: &Connection,
    device_id: &str,
    synced_at: &str,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_peers SET last_synced_at = ?1 WHERE device_id = ?2",
        params![synced_at, device_id],
    )?;
    Ok(())
}
