//! Cliente local. Cada solicitação mantém seu próprio canal e pode ser descartada ao trocar de conversa.
use anyhow::{anyhow, bail, ensure, Context, Result};
use rmcp::{model::CallToolRequestParams, transport::TokioChildProcess, ServiceExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::mpsc,
    time::Duration,
};
use tokio::process::Command;

pub fn base() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
pub fn data() -> PathBuf {
    if base().join("portable.flag").exists() {
        base().join("data")
    } else {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("MuseNexus")
    }
}
pub fn installed() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("Programs/BestMind/bestmind.exe")
}
pub fn bundled() -> PathBuf {
    base().join("BESTMIND-Mini/bestmind.exe")
}
#[derive(Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub exe: String,
    pub config: String,
    pub write: bool,
}
impl Config {
    pub fn identity(&self) -> String {
        format!("{}|{}", self.exe, self.config)
    }
    pub fn mini(&self) -> bool {
        self.exe.is_empty()
    }
    pub fn path(&self) -> PathBuf {
        if self.mini() {
            bundled()
        } else {
            self.exe.clone().into()
        }
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Project {
    #[serde(default)]
    pub provider: String,
    pub id: String,
    pub name: String,
    pub brain: String,
    pub source: String,
    pub notes: Vec<String>,
}
#[derive(Default, Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Hit {
    pub id: i64,
    pub repo_id: String,
    pub title: String,
    pub rel_path: String,
    pub snippet: String,
    pub body: String,
    pub tags: Vec<String>,
    #[serde(skip)]
    pub selected: bool,
}
impl Hit {
    pub fn key(&self) -> String {
        format!("{}|{}", self.id, self.rel_path)
    }
}
#[derive(Default, Debug)]
pub struct Catalog {
    pub brains: Vec<(String, String)>,
    pub sources: Vec<String>,
    pub write: bool,
    pub tools: Vec<String>,
}
pub enum Job {
    Discover,
    Graph,
    GlobeNote(i64),
    Search(String),
    Read(i64),
    Resume,
    Save(String, String),
}
pub enum Reply {
    Graph(crate::globe::Graph),
    GlobeNote(Hit),
    Catalog(Catalog),
    Found(Vec<Hit>),
    Note(Hit),
    Saved(Hit),
}
pub struct Inbox {
    rx: mpsc::Receiver<Result<Reply>>,
    abort: Option<tokio::sync::oneshot::Sender<()>>,
}
impl Inbox {
    pub fn try_recv(&self) -> Result<Result<Reply>, mpsc::TryRecvError> {
        self.rx.try_recv()
    }
}
impl Drop for Inbox {
    fn drop(&mut self) {
        if let Some(abort) = self.abort.take() {
            let _ = abort.send(());
        }
    }
}
static MINI_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
pub trait KnowledgeProvider {
    fn start(&self, project: Project, job: Job) -> Inbox;
}
impl KnowledgeProvider for Config {
    fn start(&self, project: Project, job: Job) -> Inbox {
        let cfg = self.clone();
        let (tx, rx) = mpsc::channel();
        let (abort, cancel) = tokio::sync::oneshot::channel();
        let saving = matches!(job, Job::Save(..));
        std::thread::spawn(move || {
            let result = (|| -> Result<_> {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?;
                rt.block_on(async {
                    tokio::select!{
                        _=cancel,if !saving=>bail!("Consulta cancelada"),
                        result=tokio::time::timeout(Duration::from_secs(65),request(cfg,project,job))=>result.context("Tempo esgotado. Confira o BESTMIND antes de repetir uma gravação.")?
                    }
                })
            })();
            let _ = tx.send(result);
        });
        Inbox {
            rx,
            abort: Some(abort),
        }
    }
}
fn command(path: &Path, config: &str, mode: &str) -> Command {
    let mut c = Command::new(path);
    #[cfg(windows)]
    c.creation_flags(0x08000000);
    c.kill_on_drop(true)
        .env_remove("BESTMIND_URL")
        .stderr(Stdio::null());
    if !config.is_empty() {
        c.arg("--config").arg(config);
    }
    c.arg(mode);
    c
}
async fn mini(cfg: &mut Config, root: &Path, bin: &Path) -> Result<tokio::process::Child> {
    let dir = root.join("mini");
    let notes = root.join("Notas");
    fs::create_dir_all(&dir)?;
    fs::create_dir_all(&notes)?;
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))?
        .local_addr()?
        .port();
    let file = dir.join(format!("muse-{}.toml", std::process::id()));
    let scopes: Vec<&str> = if cfg.write {
        vec!["inbox/*.md"]
    } else {
        vec![]
    };
    let config = json!({"server":{"port":port,"host":"127.0.0.1","db_path":dir.join("bestmind.db"),"token_file":dir.join("token"),"token_env":"MUSE_MINI_SECRET"},
        "embeddings":{"enabled":false},"watcher":{"enabled":false},"mcp":{"write_enabled":cfg.write},
        "repos":[{"id":"notas","name":"Notas","path":notes,"write_scopes":scopes}]});
    fs::write(&file, toml::to_string(&config)?)?;
    cfg.config = file.to_string_lossy().into();
    let db = dir.join("bestmind.db");
    if !db.exists() {
        fs::File::create_new(db)?;
    }
    let mut server = command(bin, &cfg.config, "serve")
        .stdout(Stdio::null())
        .spawn()?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(500))
        .build()?;
    for _ in 0..100 {
        ensure!(
            server.try_wait()?.is_none(),
            "O Mini encerrou. Confira se a pasta data permite escrita."
        );
        if client
            .get(format!("http://127.0.0.1:{port}/api/health"))
            .send()
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return Ok(server);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    bail!("O Mini demorou para iniciar.")
}
type Client = rmcp::service::RunningService<rmcp::RoleClient, ()>;
async fn call(client: &Client, name: &'static str, args: Value) -> Result<Value> {
    let res = client
        .call_tool(
            CallToolRequestParams::new(name).with_arguments(args.as_object().unwrap().clone()),
        )
        .await
        .map_err(|_| anyhow!("Falha em {name}. Confira o cérebro e as permissões no BESTMIND."))?;
    ensure!(
        res.is_error != Some(true),
        "O BESTMIND recusou {name}. Confira as permissões da fonte."
    );
    let s = &res
        .content
        .first()
        .and_then(|r| r.as_text())
        .context("O servidor não devolveu texto.")?
        .text;
    Ok(serde_json::from_str(s)?)
}
async fn request(cfg: Config, p: Project, job: Job) -> Result<Reply> {
    let bin = cfg.path();
    run(cfg, p, job, &data(), bin).await
}
async fn run(mut cfg: Config, p: Project, job: Job, root: &Path, bin: PathBuf) -> Result<Reply> {
    ensure!(
        bin.is_absolute() && bin.is_file(),
        "Escolha bestmind.exe em Configurar ou extraia o pacote portátil inteiro."
    );
    let _guard = if cfg.mini() {
        Some(MINI_LOCK.lock().await)
    } else {
        None
    };
    let mut child = if cfg.mini() {
        Some(mini(&mut cfg, root, &bin).await?)
    } else {
        None
    };
    if !cfg.config.is_empty() {
        let doc = fs::read_to_string(&cfg.config)?.parse::<toml::Value>()?;
        let host = doc
            .get("server")
            .and_then(|v| v.get("host"))
            .and_then(|v| v.as_str())
            .unwrap_or("127.0.0.1");
        ensure!(
            matches!(host, "localhost" | "127.0.0.1"),
            "Selecione uma configuração de servidor local."
        );
    }
    let client =
        ().serve(TokioChildProcess::new(command(&bin, &cfg.config, "mcp"))?)
            .await
            .context("Não foi possível iniciar o MCP local.")?;
    let result = execute(&client, &p, job, &cfg).await;
    drop(client);
    if let Some(server) = child.as_mut() {
        let _ = server.kill().await;
        let _ = fs::remove_file(cfg.config);
    }
    result
}
async fn execute(c: &Client, p: &Project, job: Job, cfg: &Config) -> Result<Reply> {
    let tools: Vec<String> = c
        .list_all_tools()
        .await?
        .into_iter()
        .map(|t| t.name.to_string())
        .collect();
    let write = tools.iter().any(|n| n == "create_note");
    let brains = call(c, "list_brains", json!({})).await?;
    let brains: Vec<_> = brains["brains"]
        .as_array()
        .context("Lista de cérebros inválida")?
        .iter()
        .filter_map(|b| Some((b["id"].as_str()?.to_owned(), b["name"].as_str()?.to_owned())))
        .collect();
    let selected = brains.iter().any(|(id, _)| id == &p.brain);
    if matches!(job, Job::Discover) {
        let mut sources = vec![];
        if selected {
            let s = call(c, "list_sources", json!({"brain_id":p.brain})).await?;
            sources = s
                .as_array()
                .context("Fontes indisponíveis")?
                .iter()
                .filter_map(|v| v["id"].as_str().map(str::to_owned))
                .collect();
        }
        return Ok(Reply::Catalog(Catalog {
            brains,
            sources,
            write,
            tools,
        }));
    }
    ensure!(selected, "Escolha um cérebro disponível em Configurar.");
    let brain = &p.brain;
    if cfg.mini() && !matches!(job, Job::Save(..)) {
        let ticket = call(c, "index_brain", json!({"brain_id":brain})).await?;
        loop {
            let st = call(
                c,
                "index_status",
                json!({"brain_id":brain,"job_id":ticket["job_id"]}),
            )
            .await?;
            match st["job"]["state"].as_str() {
                Some("done") => break,
                Some("failed" | "error") => bail!("Falha ao indexar a pasta Notas."),
                _ => tokio::time::sleep(Duration::from_millis(120)).await,
            }
        }
    }
    let tag = format!("muse-{}", p.id);
    match job {
        Job::Discover => unreachable!(),
        Job::Graph => Ok(Reply::Graph(crate::globe::load(cfg, p).await?)),
        Job::Search(q) => {
            let v = call(
                c,
                "search_brain",
                json!({"brain_id":brain,"query":q,"limit":5}),
            )
            .await?;
            let mut hits: Vec<Hit> = if v["evidence_found"] == false {
                vec![]
            } else {
                serde_json::from_value(v["hits"].clone())?
            };
            hits.retain(|h| !h.tags.iter().any(|s| s.starts_with("muse-") && s != &tag));
            Ok(Reply::Found(hits))
        }
        Job::Read(id) | Job::GlobeNote(id) => {
            let note: Hit = serde_json::from_value(
                call(
                    c,
                    "get_note",
                    json!({"brain_id":brain,"note_id":id.to_string()}),
                )
                .await?,
            )?;
            ensure!(
                !note
                    .tags
                    .iter()
                    .any(|s| s.starts_with("muse-") && s != &tag),
                "Nota de outro projeto."
            );
            if matches!(job, Job::GlobeNote(_)) {
                ensure!(
                    note.repo_id == p.source,
                    "A nota mudou de fonte. Atualize o globo."
                );
                Ok(Reply::GlobeNote(note))
            } else {
                Ok(Reply::Note(note))
            }
        }
        Job::Resume => {
            let mut hits = vec![];
            for key in p.notes.iter().rev().take(20) {
                let Some((id, path)) = key.split_once('|') else {
                    continue;
                };
                for addr in [id, path] {
                    if let Ok(v) =
                        call(c, "get_note", json!({"brain_id":brain,"note_id":addr})).await
                    {
                        let mut h: Hit = serde_json::from_value(v)?;
                        if h.tags.contains(&tag) && h.rel_path == path && h.repo_id == p.source {
                            h.snippet = h.body.chars().take(1600).collect();
                            hits.push(h);
                            break;
                        }
                    }
                }
                if hits.len() == 5 {
                    break;
                }
            }
            Ok(Reply::Found(hits))
        }
        Job::Save(title, content) => {
            ensure!(
                write && !p.source.is_empty(),
                "Habilite a gravação em Configurar e selecione uma fonte com inbox autorizada."
            );
            let v=call(c,"create_note",json!({"brain_id":brain,"source_id":p.source,"title":title,"content":content,"tags":[tag]})).await?;
            Ok(Reply::Saved(serde_json::from_value(v)?))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "Requer o binário portátil via MUSE_TEST_MINI"]
    async fn mini_portable() -> Result<()> {
        let bin = PathBuf::from(std::env::var("MUSE_TEST_MINI")?);
        let root = tempfile::tempdir()?;
        let mut p = Project {
            provider: "|".into(),
            id: "oficina".into(),
            name: "Oficina".into(),
            brain: "legado".into(),
            source: "notas".into(),
            notes: vec![],
        };
        let mut config = Config::default();
        let Reply::Catalog(cat) = run(
            config.clone(),
            p.clone(),
            Job::Discover,
            root.path(),
            bin.clone(),
        )
        .await?
        else {
            panic!()
        };
        assert!(!cat.write && cat.sources.contains(&p.source));
        config.write = true;
        let Reply::Saved(h) = run(
            config.clone(),
            p.clone(),
            Job::Save(
                "Oficina".into(),
                "Calibrar o telescópio com Polaris.".into(),
            ),
            root.path(),
            bin.clone(),
        )
        .await?
        else {
            panic!()
        };
        p.notes.push(h.key());
        let Reply::Found(hits) = run(
            config.clone(),
            p.clone(),
            Job::Search("Polaris".into()),
            root.path(),
            bin.clone(),
        )
        .await?
        else {
            panic!()
        };
        assert_eq!(hits.len(), 1);
        let Reply::Note(n) = run(
            config.clone(),
            p.clone(),
            Job::Read(hits[0].id),
            root.path(),
            bin.clone(),
        )
        .await?
        else {
            panic!()
        };
        assert!(n.body.contains("Polaris"));
        let Reply::Found(notes) = run(
            config.clone(),
            p.clone(),
            Job::Resume,
            root.path(),
            bin.clone(),
        )
        .await?
        else {
            panic!()
        };
        assert_eq!(notes.len(), 1);
        p.id = "outro".into();
        std::fs::write(root.path().join("Notas/Mapa.md"), "# Mapa\n\n[[Estrela]]")?;
        std::fs::write(root.path().join("Notas/Estrela.md"), "# Estrela\n\nLuz")?;
        let Reply::Graph(graph) = run(
            config.clone(),
            p.clone(),
            Job::Graph,
            root.path(),
            bin.clone(),
        )
        .await?
        else {
            panic!()
        };
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges.len(), 1);
        let Reply::GlobeNote(note) = run(
            config.clone(),
            p.clone(),
            Job::GlobeNote(graph.nodes[0].id),
            root.path(),
            bin.clone(),
        )
        .await?
        else {
            panic!()
        };
        assert!(!note.body.is_empty());
        let Reply::Found(notes) = run(config, p, Job::Resume, root.path(), bin).await? else {
            panic!()
        };
        assert!(notes.is_empty());
        Ok(())
    }
}
