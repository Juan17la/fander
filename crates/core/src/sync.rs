//! Wi-Fi sync between the user's own devices: no cloud, no account. The desktop serves its
//! library on the local network while its Sync screen is open (`serve`); the phone finds it by
//! UDP broadcast and syncs both ways with a 6-digit code (`sync_with`). Book files travel
//! device to device, so nothing is downloaded from the story sites again.
//!
//! Rules per book (same `library::sync_key` on both sides):
//! - the newer file wins (`updated`), the newer reading position wins (`opened`);
//! - a deletion wins over a copy that has not changed since (`removed` table);
//! - stories only one device has follow the `Mode`: merge, or keep one device's library.

use crate::library::{Incoming, Library, Meta, sync_key};
use crate::stats::ReadingLog;
use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// TCP (sync) and UDP (discovery) port.
pub const PORT: u16 = 47823;
const MAX_BODY: u64 = 256 * 1024 * 1024;
/// Wrong codes before the server shuts itself (stops guessing on a shared network).
const MAX_FAILS: u32 = 10;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SyncBook {
    pub key: String,
    pub source_url: Option<String>,
    pub ext: String,
    pub title: String,
    pub author: String,
    pub site: String,
    pub fandoms: Vec<String>,
    pub tags: Vec<String>,
    pub summary: String,
    pub rating: String,
    pub status: String,
    pub chapters: i64,
    pub words: i64,
    pub chapter: i64,
    pub block: i64,
    pub progress: f64,
    /// Unix seconds; 0 = never.
    pub opened: i64,
    pub updated: i64,
    /// Missing from older versions' lists.
    #[serde(default)]
    pub likes: i64,
    #[serde(default)]
    pub reads: i64,
    #[serde(default)]
    pub cover: String,
}

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Manifest {
    pub books: Vec<SyncBook>,
    pub removed: Vec<(String, i64)>,
    /// Reading time for stats and Rewind; merged both ways on every sync.
    #[serde(default)]
    pub log: ReadingLog,
}

/// What to do with stories only one device has. Stories on both always keep the newest file
/// and the newest reading position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Both devices end up with every story (deletions still travel).
    Merge,
    /// The other device's library becomes this one's: its extra stories are deleted.
    KeepThis,
    /// This device's library becomes the other one's: stories only here are deleted.
    KeepOther,
}

/// What happened, for the UI.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Report {
    pub received: usize,
    pub sent: usize,
    pub positions: usize,
    pub removed: usize,
}

/// Where each local book lives, by sync key.
struct Local {
    id: i64,
    opened: i64,
    path: PathBuf,
}

fn snapshot(lib: &Library) -> Result<(Manifest, HashMap<String, Local>)> {
    let times: HashMap<i64, (i64, i64)> = lib.sync_times()?.into_iter().map(|(id, o, u)| (id, (o, u))).collect();
    let mut books = vec![];
    let mut index = HashMap::new();
    for e in lib.list()? {
        // Only imported files are read (to hash them); downloads are keyed by URL.
        let bytes = if e.source_url.is_none() { std::fs::read(&e.path).unwrap_or_default() } else { vec![] };
        let key = sync_key(e.source_url.as_deref(), &bytes);
        let (opened, updated) = times.get(&e.id).copied().unwrap_or_default();
        let m = e.meta;
        books.push(SyncBook {
            key: key.clone(),
            source_url: e.source_url,
            ext: e.path.extension().and_then(|x| x.to_str()).unwrap_or("epub").to_string(),
            title: m.title,
            author: m.author,
            site: m.site,
            fandoms: m.fandoms,
            tags: m.tags,
            summary: m.summary,
            rating: m.rating,
            status: m.status,
            chapters: m.chapters,
            words: m.words,
            likes: m.likes,
            reads: m.reads,
            cover: m.cover,
            chapter: e.chapter,
            block: e.block,
            progress: e.progress,
            opened,
            updated,
        });
        index.insert(key, Local { id: e.id, opened, path: e.path });
    }
    Ok((Manifest { books, removed: lib.removed()?, log: lib.reading_log()? }, index))
}

/// What a sync must do, decided from both manifests (seen from the local side).
#[derive(Debug, Default, PartialEq)]
struct Plan {
    pull: Vec<String>,
    push: Vec<String>,
    pull_pos: Vec<String>,
    push_pos: Vec<String>,
    delete_local: Vec<(String, i64)>,
    delete_remote: Vec<(String, i64)>,
}

fn plan(local: &Manifest, remote: &Manifest, mode: Mode, now: i64) -> Plan {
    let by_key = |m: &Manifest| m.books.iter().map(|b| (b.key.clone(), b.clone())).collect::<HashMap<_, _>>();
    let (l, r) = (by_key(local), by_key(remote));
    let lt: HashMap<_, _> = local.removed.iter().cloned().collect();
    let rt: HashMap<_, _> = remote.removed.iter().cloned().collect();
    let mut p = Plan::default();
    for (k, rb) in &r {
        match l.get(k) {
            Some(lb) => {
                if rb.updated > lb.updated {
                    p.pull.push(k.clone());
                } else if lb.updated > rb.updated {
                    p.push.push(k.clone());
                }
                if rb.opened > lb.opened {
                    p.pull_pos.push(k.clone());
                } else if lb.opened > rb.opened {
                    p.push_pos.push(k.clone());
                }
            }
            None => match (mode, lt.get(k)) {
                (Mode::KeepThis, _) => p.delete_remote.push((k.clone(), now)),
                (Mode::Merge, Some(&at)) if at >= rb.updated => p.delete_remote.push((k.clone(), at)),
                _ => p.pull.push(k.clone()),
            },
        }
    }
    for (k, lb) in &l {
        if !r.contains_key(k) {
            match (mode, rt.get(k)) {
                (Mode::KeepOther, _) => p.delete_local.push((k.clone(), now)),
                (Mode::Merge, Some(&at)) if at >= lb.updated => p.delete_local.push((k.clone(), at)),
                _ => p.push.push(k.clone()),
            }
        }
    }
    for v in [&mut p.pull, &mut p.push, &mut p.pull_pos, &mut p.push_pos] {
        v.sort();
    }
    p.delete_local.sort();
    p.delete_remote.sort();
    p
}

/// Stores a book file sent by the other device, keeping its timestamps; its reading position
/// only if it is newer than this device's.
fn receive(lib: &Library, b: &SyncBook, bytes: Vec<u8>) -> Result<()> {
    let before = snapshot(lib)?.1.remove(&b.key).map_or(0, |l| l.opened);
    let meta = Meta {
        title: b.title.clone(),
        author: b.author.clone(),
        site: b.site.clone(),
        fandoms: b.fandoms.clone(),
        tags: b.tags.clone(),
        summary: b.summary.clone(),
        rating: b.rating.clone(),
        status: b.status.clone(),
        chapters: b.chapters,
        words: b.words,
        likes: b.likes,
        reads: b.reads,
        cover: b.cover.clone(),
    };
    let id = lib.add(Incoming::from_parts(bytes, &b.ext, b.source_url.clone(), meta))?;
    lib.set_synced(id, Some(b.updated), (b.opened > before).then_some((b.chapter, b.block, b.progress, b.opened)))
}

fn apply_positions(lib: &Library, books: &[SyncBook]) -> Result<usize> {
    let index = snapshot(lib)?.1;
    let mut n = 0;
    for b in books {
        if let Some(l) = index.get(&b.key).filter(|l| b.opened > l.opened) {
            lib.set_synced(l.id, None, Some((b.chapter, b.block, b.progress, b.opened)))?;
            n += 1;
        }
    }
    Ok(n)
}

fn apply_removals(lib: &Library, removed: &[(String, i64)]) -> Result<usize> {
    let index = snapshot(lib)?.1;
    let mut n = 0;
    for (key, at) in removed {
        if let Some(l) = index.get(key) {
            lib.remove(l.id)?;
            n += 1;
        }
        lib.set_removed_at(key, *at)?;
    }
    Ok(n)
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<String> {
    let bytes: Option<Vec<u8>> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect();
    String::from_utf8(bytes?).ok()
}

// ---------- desktop side: serve ----------

/// A running sync server; stops when dropped.
pub struct Server {
    pub code: String,
    /// This computer's address on the local network, for typing it in when discovery fails.
    pub address: String,
    pub port: u16,
    /// Bumped after each finished sync, so the UI can reload the library.
    pub syncs: Arc<AtomicU32>,
    /// Set when the server stopped by itself (too many wrong codes).
    pub stopped: Arc<AtomicBool>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

/// Serves `lib` on the local network until the returned `Server` is dropped.
pub fn serve(lib: Arc<Mutex<Library>>) -> Result<Server> {
    serve_on(lib, PORT)
}

fn serve_on(lib: Arc<Mutex<Library>>, port: u16) -> Result<Server> {
    use std::hash::{BuildHasher, Hasher};
    let listener = TcpListener::bind(("0.0.0.0", port)).with_context(|| format!("port {port} is in use: is Fander's sync open in another window?"))?;
    let port = listener.local_addr()?.port();
    listener.set_nonblocking(true)?;
    // RandomState is seeded from the OS, so this is unguessable enough for a code that lives minutes.
    let code = format!("{:06}", std::collections::hash_map::RandomState::new().build_hasher().finish() % 1_000_000);
    let address = UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("8.8.8.8:80").and_then(|_| s.local_addr()))
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "this computer".into());
    let server = Server { code: code.clone(), address, port, syncs: Arc::default(), stopped: Arc::default() };

    // Discovery: answer "FANDER?" broadcasts. Optional: typing the address still works without it.
    if let Ok(udp) = UdpSocket::bind(("0.0.0.0", port)) {
        let stop = server.stopped.clone();
        udp.set_read_timeout(Some(Duration::from_millis(500)))?;
        std::thread::spawn(move || {
            let mut buf = [0u8; 64];
            while !stop.load(Ordering::Relaxed) {
                if let Ok((n, from)) = udp.recv_from(&mut buf)
                    && &buf[..n] == b"FANDER?"
                {
                    let _ = udp.send_to(format!("FANDER {port}").as_bytes(), from);
                }
            }
        });
    }

    let (stop, syncs) = (server.stopped.clone(), server.syncs.clone());
    std::thread::spawn(move || {
        let mut fails = 0;
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
                    match handle(&lib, &code, stream) {
                        Ok(Handled::Done) => {
                            syncs.fetch_add(1, Ordering::Relaxed);
                        }
                        Ok(Handled::WrongCode) => {
                            fails += 1;
                            if fails >= MAX_FAILS {
                                stop.store(true, Ordering::Relaxed);
                            }
                        }
                        _ => {}
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
                Err(_) => {}
            }
        }
    });
    Ok(server)
}

enum Handled {
    Ok,
    Done,
    WrongCode,
}

fn handle(lib: &Mutex<Library>, code: &str, stream: TcpStream) -> Result<Handled> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let (mut len, mut given) = (0u64, String::new());
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => len = v.trim().parse().unwrap_or(0),
                "x-fander-code" => given = v.trim().to_string(),
                _ => {}
            }
        }
    }
    let mut out = stream;
    if given != code {
        respond(&mut out, 403, b"wrong code")?;
        return Ok(Handled::WrongCode);
    }
    if len > MAX_BODY {
        respond(&mut out, 413, b"too large")?;
        return Ok(Handled::Ok);
    }
    let mut body = vec![0; len as usize];
    reader.read_exact(&mut body)?;

    let result: Result<Vec<u8>> = (|| {
        let lib = lib.lock().unwrap();
        Ok(match (method.as_str(), path.as_str()) {
            ("GET", "/manifest") => serde_json::to_vec(&snapshot(&lib)?.0)?,
            ("GET", p) if p.starts_with("/book/") => {
                let key = unhex(&p[6..]).ok_or_else(|| anyhow!("bad key"))?;
                let index = snapshot(&lib)?.1;
                std::fs::read(&index.get(&key).ok_or_else(|| anyhow!("no such book"))?.path)?
            }
            ("POST", "/book") => {
                let split = body.iter().position(|&b| b == b'\n').ok_or_else(|| anyhow!("bad upload"))?;
                let book: SyncBook = serde_json::from_slice(&body[..split])?;
                receive(&lib, &book, body[split + 1..].to_vec())?;
                vec![]
            }
            ("POST", "/positions") => {
                apply_positions(&lib, &serde_json::from_slice::<Vec<SyncBook>>(&body)?)?;
                vec![]
            }
            ("POST", "/removed") => {
                apply_removals(&lib, &serde_json::from_slice::<Vec<(String, i64)>>(&body)?)?;
                vec![]
            }
            ("POST", "/log") => {
                lib.merge_reading_log(&serde_json::from_slice(&body)?)?;
                vec![]
            }
            ("POST", "/done") => vec![],
            _ => bail!("not found"),
        })
    })();
    match result {
        Ok(bytes) => {
            respond(&mut out, 200, &bytes)?;
            Ok(if path == "/done" { Handled::Done } else { Handled::Ok })
        }
        Err(e) => {
            respond(&mut out, 500, format!("{e:#}").as_bytes())?;
            Ok(Handled::Ok)
        }
    }
}

fn respond(out: &mut TcpStream, status: u16, body: &[u8]) -> Result<()> {
    write!(out, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())?;
    out.write_all(body)?;
    Ok(out.flush()?)
}

// ---------- phone side: find and sync ----------

/// Finds a computer with sync open on this network (UDP broadcast).
fn discover() -> Result<SocketAddr> {
    let udp = UdpSocket::bind("0.0.0.0:0")?;
    udp.set_broadcast(true)?;
    udp.set_read_timeout(Some(Duration::from_millis(700)))?;
    let mut buf = [0u8; 64];
    for _ in 0..4 {
        udp.send_to(b"FANDER?", ("255.255.255.255", PORT))?;
        if let Ok((n, from)) = udp.recv_from(&mut buf)
            && let Some(port) = std::str::from_utf8(&buf[..n]).ok().and_then(|s| s.strip_prefix("FANDER ")?.trim().parse::<u16>().ok())
        {
            return Ok(SocketAddr::new(from.ip(), port));
        }
    }
    bail!("Couldn't find your computer. Check both are on the same Wi-Fi and Sync is open on the computer, or type its address.")
}

/// Syncs `lib` both ways with the computer showing `code`. `address` ("192.168.1.5" or
/// "192.168.1.5:47823") skips discovery. `mode` is seen from this device (`KeepThis` = keep the phone's).
pub fn sync_with(lib: &Mutex<Library>, code: &str, address: Option<&str>, mode: Mode) -> Result<Report> {
    let addr = match address.map(str::trim).filter(|a| !a.is_empty()) {
        Some(a) if a.contains(':') => a.to_string(),
        Some(a) => format!("{a}:{PORT}"),
        None => discover()?.to_string(),
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(8)))
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into();
    let code = code.trim().replace(' ', "");
    let call = |method: &str, path: &str, body: Option<Vec<u8>>| -> Result<Vec<u8>> {
        let url = format!("http://{addr}{path}");
        let mut resp = match body {
            Some(b) => agent.post(&url).header("x-fander-code", &code).send(&b[..]),
            None if method == "GET" => agent.get(&url).header("x-fander-code", &code).call(),
            None => agent.post(&url).header("x-fander-code", &code).send(&[][..]),
        }
        .map_err(|e| anyhow!("Couldn't reach your computer at {addr}: {e}"))?;
        let status = resp.status().as_u16();
        let bytes = resp.body_mut().with_config().limit(MAX_BODY).read_to_vec()?;
        match status {
            200 => Ok(bytes),
            403 => bail!("Wrong code. Check the code shown on your computer."),
            _ => bail!("Computer said: {}", String::from_utf8_lossy(&bytes)),
        }
    };

    let remote: Manifest = serde_json::from_slice(&call("GET", "/manifest", None)?).context("unexpected reply from computer")?;
    let (local, index) = snapshot(&lib.lock().unwrap())?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs() as i64;
    let p = plan(&local, &remote, mode, now);
    let find = |m: &Manifest, k: &str| m.books.iter().find(|b| b.key == k).cloned();
    let mut report = Report::default();

    // Network happens with the library unlocked; each store takes the lock briefly.
    for k in &p.pull {
        let book = find(&remote, k).unwrap();
        let bytes = call("GET", &format!("/book/{}", hex(k)), None)?;
        receive(&lib.lock().unwrap(), &book, bytes)?;
        report.received += 1;
    }
    let pos: Vec<SyncBook> = p.pull_pos.iter().filter_map(|k| find(&remote, k)).collect();
    report.positions += apply_positions(&lib.lock().unwrap(), &pos)?;
    report.removed += apply_removals(&lib.lock().unwrap(), &p.delete_local)?;

    for k in &p.push {
        let book = find(&local, k).unwrap();
        let mut body = serde_json::to_vec(&book)?;
        body.push(b'\n');
        body.extend(std::fs::read(&index[k].path)?);
        call("POST", "/book", Some(body))?;
        report.sent += 1;
    }
    let pos: Vec<SyncBook> = p.push_pos.iter().filter_map(|k| find(&local, k)).collect();
    if !pos.is_empty() {
        call("POST", "/positions", Some(serde_json::to_vec(&pos)?))?;
        report.positions += pos.len();
    }
    if !p.delete_remote.is_empty() {
        call("POST", "/removed", Some(serde_json::to_vec(&p.delete_remote)?))?;
        report.removed += p.delete_remote.len();
    }
    // shortcut: the whole log goes both ways each sync; send only new rows if it ever gets large.
    lib.lock().unwrap().merge_reading_log(&remote.log)?;
    call("POST", "/log", Some(serde_json::to_vec(&local.log)?))?;
    call("POST", "/done", None)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(key: &str, opened: i64, updated: i64) -> SyncBook {
        SyncBook { key: key.into(), opened, updated, ..Default::default() }
    }

    #[test]
    fn plans_newest_wins_and_deletions() {
        let local = Manifest {
            books: vec![b("same", 5, 5), b("newer-here", 9, 9), b("only-here", 1, 1), b("deleted-there", 1, 3)],
            removed: vec![("deleted-here".into(), 10), ("readded-there".into(), 2)],
            ..Default::default()
        };
        let remote = Manifest {
            books: vec![b("same", 5, 5), b("newer-here", 3, 3), b("only-there", 1, 1), b("deleted-here", 4, 4), b("readded-there", 1, 7)],
            removed: vec![("deleted-there".into(), 6)],
            ..Default::default()
        };
        let p = plan(&local, &remote, Mode::Merge, 100);
        assert_eq!(p.pull, ["only-there", "readded-there"]);
        assert_eq!(p.push, ["newer-here", "only-here"]);
        assert_eq!(p.push_pos, ["newer-here"]);
        assert!(p.pull_pos.is_empty());
        assert_eq!(p.delete_remote, [("deleted-here".to_string(), 10)]);
        assert_eq!(p.delete_local, [("deleted-there".to_string(), 6)]);
        // Synced devices have nothing left to do.
        assert_eq!(plan(&local, &local, Mode::Merge, 100), Plan::default());

        // Keeping one side: the other side's extra stories go, tombstones are ignored, shared ones stay newest-wins.
        let p = plan(&local, &remote, Mode::KeepThis, 100);
        assert!(p.pull.is_empty() && p.delete_local.is_empty());
        assert_eq!(p.push, ["deleted-there", "newer-here", "only-here"]);
        assert_eq!(p.delete_remote, [("deleted-here".to_string(), 100), ("only-there".to_string(), 100), ("readded-there".to_string(), 100)]);
        let p = plan(&local, &remote, Mode::KeepOther, 100);
        assert_eq!(p.pull, ["deleted-here", "only-there", "readded-there"]);
        assert_eq!(p.push, ["newer-here"]);
        assert_eq!(p.delete_local, [("deleted-there".to_string(), 100), ("only-here".to_string(), 100)]);
        assert!(p.delete_remote.is_empty());
        assert_eq!(unhex(&hex("https://x/é")).as_deref(), Some("https://x/é"));
    }

    #[test]
    fn syncs_two_libraries_over_loopback() {
        let dir = std::env::temp_dir().join(format!("fander-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let open = |name: &str| Library::open(&dir.join(format!("{name}.db")), dir.join(name)).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        let (desk, phone) = (open("desk"), open("phone"));
        let add = |lib: &Library, url: &str, t: &str| lib.add(Incoming::from_parts(t.as_bytes().to_vec(), "txt", Some(url.into()), Meta { title: t.into(), ..Default::default() })).unwrap();
        let a = add(&desk, "https://x/a", "A");
        desk.set_progress(a, 4, 2, 0.5).unwrap();
        desk.log_reading(a, 30).unwrap();
        add(&phone, "https://x/b", "B");

        let server = serve_on(Arc::new(Mutex::new(desk)), 0).unwrap();
        let phone = Mutex::new(phone);
        let addr = format!("127.0.0.1:{}", server.port);
        assert!(sync_with(&phone, "000000x", Some(&addr), Mode::Merge).unwrap_err().to_string().contains("Wrong code"));
        let r = sync_with(&phone, &server.code, Some(&addr), Mode::Merge).unwrap();
        assert_eq!((r.received, r.sent), (1, 1));
        let books = phone.lock().unwrap().list().unwrap();
        let got = books.iter().find(|e| e.meta.title == "A").unwrap();
        assert_eq!((got.chapter, got.block, got.progress), (4, 2, 0.5));
        assert_eq!(std::fs::read(&got.path).unwrap(), b"A");
        // Reading time came along, and went back to the computer unchanged.
        let year = phone.lock().unwrap().reading_years().unwrap()[0];
        assert_eq!(phone.lock().unwrap().year_stats(year).unwrap().seconds, 30);

        // Delete on the phone: the next sync deletes it on the computer too, and then nothing is left to do.
        phone.lock().unwrap().remove(got.id).unwrap();
        let r = sync_with(&phone, &server.code, Some(&addr), Mode::Merge).unwrap();
        assert_eq!(r.removed, 1);
        assert_eq!(sync_with(&phone, &server.code, Some(&addr), Mode::Merge).unwrap(), Report::default());
        assert_eq!(server.syncs.load(Ordering::Relaxed), 3);
        drop(server);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
