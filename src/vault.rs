//! Preferências e arquivo local. O backup portátil contém apenas o que foi capturado pelo app.
use crate::{bestmind::*, domain::*};
use anyhow::{anyhow, ensure, Result};
use ring::{
    aead, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, num::NonZeroU32, path::Path};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Archive {
    pub soul: String,
    pub memory: String,
    pub agent: String,
    pub threads: BTreeMap<String, ChatThread>,
    pub drafts: BTreeMap<String, String>,
    pub projects: Vec<Project>,
    pub links: BTreeMap<String, String>,
    pub tasks: Vec<ScheduledTask>,
    pub goals: Vec<AgentGoal>,
    pub connectors: Vec<String>,
    pub saved_at: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub config: Config,
    pub size: f32,
    pub pin: bool,
    pub reduce: bool,
    pub archive: bool,
    pub enabled: BTreeMap<String, bool>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            config: Config::default(),
            size: 160.,
            pin: true,
            reduce: false,
            archive: false,
            enabled: BTreeMap::new(),
        }
    }
}
#[derive(Default)]
pub struct Vault {
    pub prefs: Prefs,
    pub archive: Archive,
    pub db: Option<rusqlite::Connection>,
    pub dirty: bool,
}
impl Vault {
    pub fn open() -> Result<Self> {
        fs::create_dir_all(data())?;
        let db = rusqlite::Connection::open(data().join("muse.sqlite"))?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS store(k TEXT PRIMARY KEY,body BLOB NOT NULL);
        CREATE TABLE IF NOT EXISTS versions(id INTEGER PRIMARY KEY,created TEXT NOT NULL,body BLOB NOT NULL);")?;
        let mut out = Self::default();
        {
            let mut st = db.prepare("SELECT k,body FROM store")?;
            let mut rows = st.query([])?;
            while let Some(row) = rows.next()? {
                let b: Vec<u8> = row.get(1)?;
                match row.get::<_, String>(0)?.as_str() {
                    "prefs" => out.prefs = serde_json::from_slice(&b)?,
                    "archive" => out.archive = serde_json::from_slice(&b)?,
                    _ => {}
                }
            }
        }
        out.db = Some(db);
        Ok(out)
    }
    pub fn flush(&mut self) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        if let Some(db) = &mut self.db {
            let tx = db.transaction()?;
            let bytes = serde_json::to_vec(&self.archive)?;
            tx.execute(
                "INSERT OR REPLACE INTO store VALUES('prefs',?1)",
                [serde_json::to_vec(&self.prefs)?],
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO store VALUES('archive',?1)",
                [&bytes],
            )?;
            let day = chrono::Local::now().format("%Y-%m-%d").to_string();
            if self.prefs.archive {
                tx.execute("INSERT INTO versions(created,body) SELECT ?1,?2 WHERE NOT EXISTS(SELECT 1 FROM versions WHERE created=?1)",rusqlite::params![day,bytes])?;
            }
            tx.commit()?;
        }
        self.dirty = false;
        Ok(())
    }
    pub fn snapshot(&mut self) -> Result<()> {
        if let Some(db) = &self.db {
            db.execute(
                "INSERT INTO versions(created,body) VALUES(?1,?2)",
                rusqlite::params![
                    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                    serde_json::to_vec(&self.archive)?
                ],
            )?;
        }
        Ok(())
    }
    pub fn versions(&self) -> Result<Vec<(i64, String)>> {
        let Some(db) = &self.db else {
            return Ok(vec![]);
        };
        let mut st = db.prepare("SELECT id,created FROM versions ORDER BY id DESC")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
    pub fn version(&self, id: i64) -> Result<Archive> {
        let b: Vec<u8> = self
            .db
            .as_ref()
            .ok_or_else(|| anyhow!("Arquivo indisponível"))?
            .query_row("SELECT body FROM versions WHERE id=?1", [id], |r| r.get(0))?;
        Ok(serde_json::from_slice(&b)?)
    }
    pub fn capture(&mut self, s: &MuseWorkspaceState) {
        if !self.prefs.archive || !s.bridge_state.is_live() {
            return;
        }
        self.archive.agent = s.identity.name.clone();
        if let Some(t) = s.threads.first().filter(|t| !t.kind.is_empty()) {
            let hist = self
                .archive
                .threads
                .entry(t.kind.clone())
                .or_insert_with(|| t.clone());
            hist.title = t.title.clone();
            for msg in &t.messages {
                if let Some(old) = hist.messages.iter_mut().find(|m| m.id == msg.id) {
                    old.content.clone_from(&msg.content)
                } else {
                    hist.messages.push(msg.clone());
                }
            }
        }
        if let Some(r) = &s.scheduled_tasks {
            self.archive.tasks = r.value.visible.clone();
        }
        if let Some(r) = &s.goals {
            self.archive.goals = r.value.clone();
        }
        if let Some(r) = &s.connectors {
            self.archive.connectors = r.value.iter().map(|v| v.name.clone()).collect();
        }
        self.archive.saved_at = chrono::Local::now().to_rfc3339();
        self.dirty = true;
    }
}
impl Drop for Vault {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}
impl Archive {
    pub fn markdown(&self) -> String {
        let mut s = format!(
            "# {}\n\n## SOUL\n{}\n\n## Memória\n{}\n",
            self.agent, self.soul, self.memory
        );
        for t in self.threads.values() {
            s += &format!("\n## {} ({})\n", t.title, t.kind);
            for m in &t.messages {
                s += &format!("\n**{}**\n\n{}\n", m.author, m.content);
            }
        }
        for p in &self.projects {
            s += &format!(
                "\n## Projeto {} · {}\n{}\n",
                p.name,
                p.brain,
                p.notes.join("\n")
            );
        }
        for t in &self.tasks {
            s += &format!("\n- {} ({})", t.title, t.schedule);
        }
        for g in &self.goals {
            s += &format!("\n- {} · {}", g.title, g.detail);
        }
        for (k, v) in &self.drafts {
            s += &format!("\n## Rascunho {k}\n{v}\n");
        }
        s
    }
}
fn key(pass: &str, salt: &[u8]) -> Result<aead::LessSafeKey> {
    ensure!(pass.chars().count() >= 8, "Use pelo menos 8 caracteres.");
    let mut b = [0; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(600_000).unwrap(),
        salt,
        pass.as_bytes(),
        &mut b,
    );
    Ok(aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, &b).map_err(|_| anyhow!("Falha na chave"))?,
    ))
}
pub fn export(a: &Archive, path: &Path, fmt: &str, pass: &str) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(a)?;
    if fmt == "md" {
        bytes = a.markdown().into_bytes();
    }
    if fmt == "musebackup" {
        let mut head = [0u8; 32];
        head[..4].copy_from_slice(b"MUS1");
        SystemRandom::new()
            .fill(&mut head[4..])
            .map_err(|_| anyhow!("Falha ao gerar chave"))?;
        key(pass, &head[4..20])?
            .seal_in_place_append_tag(
                aead::Nonce::try_assume_unique_for_key(&head[20..]).unwrap(),
                aead::Aad::from(head),
                &mut bytes,
            )
            .map_err(|_| anyhow!("Erro ao proteger os dados"))?;
        bytes.splice(0..0, head);
    }
    fs::write(path, bytes)?;
    Ok(())
}
pub fn import(path: &Path, pass: &str) -> Result<Archive> {
    let mut buf = fs::read(path)?;
    ensure!(
        buf.len() > 48 && buf.starts_with(b"MUS1"),
        "Formato de backup desconhecido."
    );
    let (head, body) = buf.split_at_mut(32);
    let raw = key(pass, &head[4..20])?
        .open_in_place(
            aead::Nonce::try_assume_unique_for_key(&head[20..]).unwrap(),
            aead::Aad::from(&*head),
            body,
        )
        .map_err(|_| anyhow!("Senha incorreta ou arquivo danificado."))?;
    Ok(serde_json::from_slice(raw)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn backup_preserves_context_and_rejects_changes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("oficina.musebackup");
        let a = Archive {
            memory: "Revisar as decisões".into(),
            ..Default::default()
        };
        export(&a, &path, "musebackup", "exemplo-teste")?;
        assert_eq!(import(&path, "exemplo-teste")?.memory, a.memory);
        assert!(import(&path, "outra-senha").is_err());
        let mut raw = fs::read(&path)?;
        raw[35] ^= 1;
        fs::write(&path, raw)?;
        assert!(import(&path, "exemplo-teste").is_err());
        Ok(())
    }
}
