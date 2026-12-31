//! Transferts HTTP bloquants, exécutés uniquement par les travailleurs de fond.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Duration;

const MAX_FILE: u64 = 64 * 1024 * 1024;
const WORKERS: usize = 4;

pub(crate) fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            .https_only(!cfg!(test))
            .timeout_global(Some(Duration::from_secs(30)))
            .timeout_connect(Some(Duration::from_secs(8)))
            .user_agent("FlightGlider")
            .build()
            .into()
    })
}

static TRANSFERS: Mutex<usize> = Mutex::new(0);
static AVAILABLE: Condvar = Condvar::new();

struct Slot;

impl Slot {
    fn acquire(cancel: &AtomicBool) -> io::Result<Self> {
        let mut count = TRANSFERS.lock().unwrap();
        while *count == WORKERS {
            check_cancel(cancel)?;
            count = AVAILABLE
                .wait_timeout(count, Duration::from_millis(100))
                .unwrap()
                .0;
        }
        check_cancel(cancel)?;
        *count += 1;
        Ok(Self)
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        *TRANSFERS.lock().unwrap() -= 1;
        AVAILABLE.notify_one();
    }
}

pub fn check_cancel(cancel: &AtomicBool) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(io::Error::new(
            ErrorKind::Interrupted,
            "Téléchargement annulé",
        ))
    } else {
        Ok(())
    }
}

pub fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    name.into()
}

pub fn lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

pub fn lock_exclusive(file: &File, cancel: &AtomicBool) -> io::Result<()> {
    loop {
        check_cancel(cancel)?;
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(fs::TryLockError::WouldBlock) => {
                std::thread::park_timeout(Duration::from_millis(80))
            }
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
    }
}

pub fn write_atomic(
    path: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);
    let part = sidecar(
        path,
        &format!(
            ".{}.{}.tmp",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ),
    );
    let mut file = File::create_new(&part)?;
    let result = write(&mut file).and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&part, path));
    if result.is_err() {
        let _ = fs::remove_file(part);
    }
    result
}

pub fn fetch(
    url: &str,
    dest: &Path,
    cancel: &AtomicBool,
    valid: impl Fn(&Path) -> bool,
    progress: impl Fn(u64),
) -> io::Result<()> {
    check_cancel(cancel)?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let lock = lock_file(&sidecar(dest, ".lock"))?;
    lock_exclusive(&lock, cancel)?;
    if valid(dest) {
        return Ok(());
    }
    let part = sidecar(dest, ".part");
    let validator = sidecar(dest, ".part.etag");
    let mut last = io::Error::other("Transfert incomplet");
    for delay in [0, 400, 1200] {
        for _ in 0..delay / 100 {
            check_cancel(cancel)?;
            std::thread::park_timeout(Duration::from_millis(100));
        }
        check_cancel(cancel)?;
        match transfer(url, &part, &validator, cancel, &progress) {
            Ok(()) if valid(&part) => {
                check_cancel(cancel)?;
                fs::rename(&part, dest)?;
                let _ = fs::remove_file(&validator);
                return Ok(());
            }
            Ok(()) => {
                fs::remove_file(&part)?;
                last = io::Error::new(ErrorKind::InvalidData, "Contenu reçu invalide");
            }
            Err(e)
                if matches!(
                    e.kind(),
                    ErrorKind::TimedOut
                        | ErrorKind::UnexpectedEof
                        | ErrorKind::ConnectionReset
                        | ErrorKind::ConnectionAborted
                        | ErrorKind::BrokenPipe
                        | ErrorKind::InvalidData
                        | ErrorKind::Other
                ) =>
            {
                last = e
            }
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

fn transfer(
    url: &str,
    part: &Path,
    validator: &Path,
    cancel: &AtomicBool,
    progress: &impl Fn(u64),
) -> io::Result<()> {
    let _slot = Slot::acquire(cancel)?;
    let offset = fs::metadata(part).map_or(0, |m| m.len());
    let saved = fs::read_to_string(validator).unwrap_or_default();
    let prior = saved
        .split_once('\n')
        .filter(|(source, tag)| *source == url && strong_tag(tag));
    let prior = prior.filter(|_| offset > 0 && offset < MAX_FILE);
    let mut request = agent().get(url).header("Accept-Encoding", "identity");
    if let Some((_, tag)) = prior {
        request = request
            .header("Range", format!("bytes={offset}-"))
            .header("If-Range", tag);
    }
    let mut response = request.call().map_err(io::Error::other)?;
    let etag = response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .filter(|v| strong_tag(v));
    let length = response.body().content_length();
    let (start, total) = match response.status().as_u16() {
        200 => {
            // Une réponse 200 remplace le préfixe, y compris si le serveur ignore Range.
            drop(File::create(part)?);
            write_atomic(validator, |file| {
                write!(file, "{url}\n{}", etag.unwrap_or(""))
            })?;
            (0, length)
        }
        206 if prior.is_some_and(|(_, tag)| etag == Some(tag)) => {
            let total = response
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| range_total(v, offset, length));
            let Some(total) = total else {
                fs::remove_file(validator)?;
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "Plage HTTP invalide",
                ));
            };
            (offset, Some(total))
        }
        206 | 416 => {
            if prior.is_some() {
                fs::remove_file(validator)?;
            }
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "Reprise HTTP refusée",
            ));
        }
        status => {
            // 400 compris : la Géoplateforme le répond parfois à une requête juste, qui passe au coup d'après.
            let kind = if matches!(status, 400 | 408 | 429) || status >= 500 {
                ErrorKind::Other
            } else {
                ErrorKind::PermissionDenied
            };
            return Err(io::Error::new(
                kind,
                format!("Serveur de données HTTP {status}"),
            ));
        }
    };
    if total.is_some_and(|total| total > MAX_FILE) {
        return Err(io::Error::new(
            ErrorKind::FileTooLarge,
            "Tuile trop volumineuse",
        ));
    }
    let mut file = OpenOptions::new().append(true).open(part)?;
    let mut input = response.body_mut().as_reader();
    let mut buffer = [0; 32 * 1024];
    let mut bytes = start;
    loop {
        check_cancel(cancel)?;
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        if bytes > MAX_FILE || total.is_some_and(|total| bytes > total) {
            return Err(io::Error::new(
                ErrorKind::FileTooLarge,
                "Corps HTTP trop volumineux",
            ));
        }
        file.write_all(&buffer[..n])?;
        progress(n as u64);
    }
    if total.is_some_and(|total| bytes != total) {
        return Err(io::Error::new(
            ErrorKind::UnexpectedEof,
            "Corps HTTP tronqué",
        ));
    }
    file.sync_all()
}

fn strong_tag(tag: &str) -> bool {
    tag.len() >= 2 && tag.starts_with('"') && tag.ends_with('"')
}

fn range_total(value: &str, offset: u64, length: Option<u64>) -> Option<u64> {
    let (range, total) = value.strip_prefix("bytes ")?.split_once('/')?;
    let (first, last) = range.split_once('-')?;
    let first = first.parse::<u64>().ok()?;
    let last = last.parse::<u64>().ok()?;
    let total = total.parse::<u64>().ok()?;
    (first == offset
        && first <= last
        && last.checked_add(1) == Some(total)
        && length.is_none_or(|len| len == total - first))
    .then_some(total)
}

#[cfg(test)]
pub fn test_dir(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::var_os("FG_L7_TEST_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../_agents/lots/l7/tests"),
        PathBuf::from,
    );
    let dir = root.join(format!("{name}-{}-{unique}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};

    fn accept(listener: &TcpListener) -> TcpStream {
        for _ in 0..100 {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    return stream;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    std::thread::park_timeout(Duration::from_millis(50))
                }
                Err(e) => panic!("serveur d’essai : {e}"),
            }
        }
        panic!("le client d’essai ne s’est pas connecté");
    }

    fn headers(stream: &mut TcpStream) -> String {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(stream);
        let mut result = String::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                return result.to_ascii_lowercase();
            }
            result.push_str(&line);
        }
    }

    #[test]
    fn reprend_une_reponse_tronquee_avec_un_validateur_fort() {
        let dest = test_dir("http-reprise").join("tuile");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/tuile", listener.local_addr().unwrap());
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut stream = accept(&listener);
                assert!(!headers(&mut stream).contains("range:"));
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nETag: \"pack1\"\r\nConnection: close\r\n\r\nabcd").unwrap();
                drop(stream);

                let mut stream = accept(&listener);
                let request = headers(&mut stream);
                assert!(request.contains("range: bytes=4-"), "{request}");
                assert!(request.contains("if-range: \"pack1\""), "{request}");
                stream.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 4-7/8\r\nETag: \"pack1\"\r\nConnection: close\r\n\r\nefgh").unwrap();
            });
            let result = fetch(
                &url,
                &dest,
                &AtomicBool::new(false),
                |p| fs::read(p).is_ok_and(|bytes| bytes == b"abcdefgh"),
                |_| {},
            );
            assert!(result.is_ok(), "{result:?}");
        });
        assert_eq!(fs::read(&dest).unwrap(), b"abcdefgh");
        assert!(!sidecar(&dest, ".part").exists());
    }

    #[test]
    fn annulation_et_echec_de_renommage_ne_publient_pas_de_fichier() {
        let dir = test_dir("http-annulation");
        let cancelled = dir.join("annule");
        let result = fetch(
            "http://127.0.0.1:1",
            &cancelled,
            &AtomicBool::new(true),
            |_| false,
            |_| {},
        );
        assert_eq!(result.unwrap_err().kind(), ErrorKind::Interrupted);
        assert!(!cancelled.exists());
        let occupied = dir.join("dossier");
        fs::create_dir(&occupied).unwrap();
        assert!(write_atomic(&occupied, |file| file.write_all(b"donnees")).is_err());
        assert!(occupied.is_dir());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
    }

    #[test]
    fn un_contenu_qui_echoue_a_la_verification_n_est_jamais_publie() {
        let dest = test_dir("http-verification").join("tuile");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/tuile", listener.local_addr().unwrap());
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for _ in 0..3 {
                    let mut stream = accept(&listener);
                    headers(&mut stream);
                    stream
                        .write_all(
                            b"HTTP/1.1 200 OK
Content-Length: 4
Connection: close

zzzz",
                        )
                        .unwrap();
                }
            });
            let result = fetch(
                &url,
                &dest,
                &AtomicBool::new(false),
                |p| fs::read(p).is_ok_and(|bytes| bytes == b"abcd"),
                |_| {},
            );
            assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidData);
        });
        assert!(!dest.exists());
        assert!(!sidecar(&dest, ".part").exists());
    }

    #[test]
    fn l_ecriture_atomique_remplace_et_ne_laisse_pas_de_temporaire() {
        let dir = test_dir("atomique");
        let path = dir.join("f");
        write_atomic(&path, |f| f.write_all(b"un")).unwrap();
        let failed = write_atomic(&path, |f| {
            f.write_all(b"partiel")?;
            Err(io::Error::from(ErrorKind::StorageFull))
        });
        assert_eq!(failed.unwrap_err().kind(), ErrorKind::StorageFull);
        assert_eq!(fs::read(&path).unwrap(), b"un");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }
}
