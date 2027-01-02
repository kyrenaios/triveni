//! Getting the whole library: by download from Triveni's releases, or from a
//! file that the reader has. A download that is cut off goes on where it was,
//! also after the app was closed. As in Diptych.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;
use triveni::store::Store;

/// Says what the latest library is: the list that the program goes by as well.
const LATEST: &str = "https://raw.githubusercontent.com/kyrenaios/triveni/main/data/downloads.json";

/// So many failures in a row, without anything new between them.
const TRIES: u32 = 6;

#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum Hitch {
    /// By the reader: what is there stays, to go on with.
    Stopped(String),
    /// To be tried again later.
    Offline(String),
    /// Trying again is of no use.
    Failed(String),
}

impl std::fmt::Display for Hitch {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (Hitch::Stopped(why) | Hitch::Offline(why) | Hitch::Failed(why)) = self;
        f.write_str(why)
    }
}

impl std::error::Error for Hitch {}

fn stopped() -> Hitch {
    Hitch::Stopped("Stopped.".into())
}

/// A library that can be fetched.
#[derive(uniffi::Record, Debug, Clone)]
pub struct Release {
    /// Its name, which the library has in it as well: texts-3.
    pub tag: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

impl Release {
    fn parse(text: &str) -> Option<Release> {
        let v: Value = serde_json::from_str(text).ok()?;
        let release = &v["release"];
        let file = &release["files"]["library.sqlite"];
        let text = |v: &Value| v.as_str().map(String::from);
        let release = Release {
            tag: text(&release["tag"])?,
            url: format!("{}library.sqlite", release["at"].as_str()?),
            size: file["size"].as_u64()?,
            sha256: text(&file["sha256"])?,
        };
        (release.sha256.len() == 64 && release.size > 0).then_some(release)
    }
}

/// Is told how much is there.
#[uniffi::export(with_foreign)]
pub trait Watcher: Send + Sync {
    fn there(&self, bytes: u64);
}

/// The file of the library, and where it is to be.
#[derive(uniffi::Object)]
pub struct Loader {
    to: PathBuf,
    stop: AtomicBool,
}

#[uniffi::export]
impl Loader {
    #[uniffi::constructor]
    pub fn new(to: &str) -> Arc<Self> {
        Arc::new(Loader { to: to.into(), stop: AtomicBool::new(false) })
    }

    /// What the latest file is; from another address for tests.
    pub fn latest(&self, url: Option<String>) -> Result<Release, Hitch> {
        latest(url.as_deref().unwrap_or(LATEST))
    }

    /// How much of it is here already.
    pub fn begun(&self, release: Release) -> u64 {
        begun(&release, &self.to)
    }

    /// Fetch what is missing, and put the file in its place once it is checked.
    pub fn download(&self, release: Release, watcher: Arc<dyn Watcher>) -> Result<(), Hitch> {
        self.stop.store(false, Ordering::Relaxed);
        download(&release, &self.to, &|bytes| watcher.there(bytes), &self.stop)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Forget a download that was begun.
    pub fn discard(&self) {
        discard(&self.to);
    }

    /// Check a copy of the reader's file, and put it in its place. It has to be
    /// in the same folder; if it is not what it should be, it is left there.
    pub fn settle(&self, copy: &str) -> Result<(), Hitch> {
        settle(Path::new(copy), &self.to)
    }
}

/// Whether this is a library, and all of it.
fn check(file: &Path) -> Result<(), String> {
    let not_ours = |_| "This is not a library of Triveṇī.".to_string();
    // Its translations are in a file apart, which is not there to be checked
    let store = Store::open_with(file, &file.with_extension("none")).map_err(not_ours)?;
    if store.works().map_err(not_ours)?.is_empty() {
        return Err("There are no texts in this library.".into());
    }
    let pages: i64 = store.db.query_row("SELECT page_count * page_size FROM pragma_page_count, pragma_page_size", [], |r| r.get(0)).map_err(not_ours)?;
    let size = std::fs::metadata(file).map_err(|e| e.to_string())?.len();
    if size < pages as u64 { Err("The file is damaged: it was not copied whole.".into()) } else { Ok(()) }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .user_agent(concat!("triveni/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// What the latest file is.
fn latest(url: &str) -> Result<Release, Hitch> {
    let mut answer = agent().get(url).call().map_err(|e| Hitch::Offline(e.to_string()))?;
    match answer.status().as_u16() {
        200 => {}
        404 => return Err(Hitch::Failed("There is nothing to download yet.".into())),
        code => return Err(Hitch::Offline(format!("The server answered with HTTP {code}."))),
    }
    let text = answer.body_mut().with_config().limit(1 << 16).read_to_string().map_err(|e| Hitch::Offline(e.to_string()))?;
    let release = Release::parse(&text).ok_or_else(|| Hitch::Failed("What the server says about the file cannot be read.".into()))?;
    Ok(release)
}

/// Where a file is kept until it is whole.
fn part(to: &Path) -> PathBuf {
    to.with_extension("part")
}

/// Says which file the part is of.
fn label(to: &Path) -> PathBuf {
    to.with_extension("part-of")
}

/// How much of a release is here already.
fn begun(release: &Release, to: &Path) -> u64 {
    if std::fs::read_to_string(label(to)).is_ok_and(|l| l == release.sha256) {
        std::fs::metadata(part(to)).map_or(0, |m| m.len())
    } else {
        0
    }
}

/// Forget a download that was begun.
fn discard(to: &Path) {
    let _ = std::fs::remove_file(part(to));
    let _ = std::fs::remove_file(label(to));
}

/// Fetch a release, and put it at `to` once it is whole and checked. `say` is
/// told how much is there.
fn download(release: &Release, to: &Path, say: &dyn Fn(u64), stop: &AtomicBool) -> Result<(), Hitch> {
    let failed = |e: std::io::Error| Hitch::Failed(format!("The file could not be kept: {e}"));
    if begun(release, to) == 0 {
        discard(to);
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder).map_err(failed)?;
        }
        std::fs::write(label(to), &release.sha256).map_err(failed)?;
    }
    let mut out = OpenOptions::new().create(true).append(true).open(part(to)).map_err(failed)?;
    let mut there = out.metadata().map_err(failed)?.len();
    let (agent, mut tries) = (agent(), 0);
    while there < release.size {
        say(there);
        let before = there;
        match piece(&agent, release, &mut out, &mut there, say, stop) {
            Ok(()) => {}
            Err(Hitch::Offline(why)) => {
                tries = if there > before { 1 } else { tries + 1 };
                if tries >= TRIES {
                    return Err(Hitch::Offline(why));
                }
                // 1, 2, 4… seconds, and the reader can stop it meanwhile
                for _ in 0..(10 << (tries - 1)) {
                    if stop.load(Ordering::Relaxed) {
                        return Err(stopped());
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
            Err(e) => return Err(e),
        }
    }
    out.sync_all().map_err(failed)?;
    drop(out);
    say(release.size);
    let sum = sum(&part(to), stop)?;
    if sum != release.sha256 {
        discard(to);
        return Err(Hitch::Failed("The file came with mistakes in it. Please download it again.".into()));
    }
    settle(&part(to), to)?;
    let _ = std::fs::remove_file(label(to));
    Ok(())
}

fn piece(agent: &ureq::Agent, release: &Release, out: &mut File, there: &mut u64, say: &dyn Fn(u64), stop: &AtomicBool) -> Result<(), Hitch> {
    let offline = |e: &dyn std::fmt::Display| Hitch::Offline(e.to_string());
    let mut ask = agent.get(&release.url);
    if *there > 0 {
        ask = ask.header("Range", format!("bytes={there}-"));
    }
    let mut answer = ask.call().map_err(|e| offline(&e))?;
    match answer.status().as_u16() {
        206 => {}
        // All of it, whatever was asked
        200 => {
            out.set_len(0).map_err(|e| Hitch::Failed(e.to_string()))?;
            *there = 0;
        }
        404 | 410 => return Err(Hitch::Failed("This file is no longer there. Please try again.".into())),
        code => return Err(Hitch::Offline(format!("The server answered with HTTP {code}."))),
    }
    let mut body = answer.body_mut().with_config().limit(release.size - *there + 1).reader();
    let mut chunk = vec![0; 1 << 16];
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(stopped());
        }
        let n = body.read(&mut chunk).map_err(|e| offline(&e))?;
        if n == 0 {
            break;
        }
        out.write_all(&chunk[..n]).map_err(|e| Hitch::Failed(format!("The file could not be kept: {e}")))?;
        *there += n as u64;
        say(*there);
    }
    if *there < release.size { Err(Hitch::Offline("The connection was lost.".into())) } else { Ok(()) }
}

/// The SHA-256 of a file.
fn sum(file: &Path, stop: &AtomicBool) -> Result<String, Hitch> {
    let failed = |e: std::io::Error| Hitch::Failed(e.to_string());
    let mut file = File::open(file).map_err(failed)?;
    let (mut hash, mut chunk) = (Sha256::new(), vec![0; 1 << 20]);
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(stopped());
        }
        let n = file.read(&mut chunk).map_err(failed)?;
        if n == 0 {
            break;
        }
        hash.update(&chunk[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Put a file that is whole in its place, if it is what it should be.
fn settle(from: &Path, to: &Path) -> Result<(), Hitch> {
    check(from).map_err(Hitch::Failed)?;
    std::fs::rename(from, to).map_err(|e| Hitch::Failed(format!("The file could not be kept: {e}")))
}
