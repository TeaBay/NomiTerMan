use crate::{json, native, problem, Reply};
use bytes::Bytes;
use http_body_util::BodyExt;
use hyper::{
    body::{Body, Incoming},
    header, HeaderMap, Request, StatusCode,
};
use std::{
    fs::{self, File},
    io::{self, ErrorKind, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::task::spawn_blocking;

const MAX_FILE: u64 = 25 << 20;
const MAX_STORAGE: u64 = 512 << 20;
const MAX_FILES: usize = 512;
const RETENTION: Duration = Duration::from_secs(24 * 60 * 60);

pub(crate) async fn receive(req: Request<Incoming>) -> Reply {
    let root = PathBuf::from(format!("/tmp/nomi-uploads-{}", native::uid()));
    match store(req, root).await {
        Ok(path) => json(StatusCode::OK, serde_json::json!({"path": path})),
        Err(e) => match e.kind() {
            ErrorKind::InvalidData => problem(
                StatusCode::BAD_REQUEST,
                "附件格式不正確或上傳中斷。",
                "Invalid or incomplete upload.",
            ),
            ErrorKind::FileTooLarge => problem(
                StatusCode::PAYLOAD_TOO_LARGE,
                "每個附件不能超過 25 MiB。",
                "Each attachment must be 25 MiB or smaller.",
            ),
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => problem(
                StatusCode::INSUFFICIENT_STORAGE,
                "附件暫存空間已滿。",
                "Attachment storage is full.",
            ),
            _ => problem(
                StatusCode::SERVICE_UNAVAILABLE,
                "暫時無法儲存附件。",
                "Cannot save the attachment right now.",
            ),
        },
    }
}

fn valid_ext(ext: &str) -> bool {
    (1..=12).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn extension(headers: &HeaderMap) -> io::Result<Option<&str>> {
    if headers.contains_key(header::CONTENT_DISPOSITION)
        || headers.contains_key(header::CONTENT_ENCODING)
        || headers.contains_key(header::CONTENT_RANGE)
        || headers.contains_key(header::TRAILER)
        || headers
            .keys()
            .any(|k| k.as_str().starts_with("x-nomi-") && k != "x-nomi-ext")
        || headers.get_all(header::CONTENT_LENGTH).iter().count() > 1
        || headers.get_all(header::TRANSFER_ENCODING).iter().count() > 1
        || headers.get(header::TRANSFER_ENCODING).is_some_and(|v| {
            headers.contains_key(header::CONTENT_LENGTH)
                || !v.as_bytes().eq_ignore_ascii_case(b"chunked")
        })
    {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut values = headers.get_all("x-nomi-ext").iter();
    let Some(value) = values.next() else {
        return Ok(None);
    };
    let ext = value.to_str().map_err(|_| ErrorKind::InvalidData)?;
    if values.next().is_some() || !valid_ext(ext) {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(Some(ext))
}

fn managed(name: &str) -> bool {
    let Some(name) = name.strip_prefix("upload-") else {
        return false;
    };
    let id = match name.split_once('.') {
        Some((id, ext)) if valid_ext(ext) => id,
        Some(_) => return false,
        None => name,
    };
    native::valid_id(id)
        && id.as_bytes()[14] == b'4'
        && matches!(id.as_bytes()[19], b'8' | b'9' | b'a' | b'b')
        && !id.bytes().any(|b| b.is_ascii_uppercase())
}

// Called under the directory lock. DirEntry::metadata does not follow symlinks.
fn available(dir: &Path) -> io::Result<u64> {
    let mut files = 0;
    let mut used = 0u64;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_name().to_str().is_some_and(managed) {
            continue;
        }
        let meta = match entry.metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => continue, // cancelled transfer
            result => result?,
        };
        if !meta.is_file() || meta.uid() != native::uid() {
            continue;
        }
        if meta.nlink() == 1
            && meta.mode() & 0o7777 == 0o600
            && meta.modified()?.elapsed().is_ok_and(|age| age >= RETENTION)
        {
            fs::remove_file(entry.path())?;
            continue;
        }
        files += 1;
        used = used.saturating_add(meta.len());
    }
    if files >= MAX_FILES || used > MAX_STORAGE {
        return Err(ErrorKind::StorageFull.into());
    }
    Ok(MAX_STORAGE - used)
}

struct Pending {
    dir: File,
    file: File,
    path: Option<PathBuf>,
    reserved: u64,
}

impl Pending {
    fn create(root: &Path, ext: Option<&str>, size: Option<u64>) -> io::Result<Self> {
        let uuid = fs::read_to_string("/proc/sys/kernel/random/uuid")?;
        let id = uuid.trim();
        let mut name = format!("upload-{id}");
        if let Some(ext) = ext {
            name.push('.');
            name.push_str(ext);
        }
        if !managed(&name) {
            return Err(ErrorKind::InvalidData.into());
        }
        let dir = native::private_dir(root)?;
        let pinned = native::dir_path(&dir);
        // Serialize only admission across listeners. Sparse length accounts for
        // concurrent transfers without a registry or holding a lock over HTTP.
        dir.lock()?;
        let free = available(&pinned)?;
        let reserved = size.unwrap_or(free.min(MAX_FILE));
        if reserved > free {
            return Err(ErrorKind::StorageFull.into());
        }
        let file = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(pinned.join(&name))?;
        let pending = Self {
            dir,
            file,
            path: Some(root.join(name)),
            reserved,
        };
        pending.file.set_len(reserved)?;
        pending.dir.unlock()?;
        Ok(pending)
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(path) = &self.path {
            let pinned = native::dir_path(&self.dir).join(path.file_name().unwrap());
            if let (Ok(ours), Ok(current)) = (self.file.metadata(), fs::symlink_metadata(&pinned)) {
                if ours.dev() == current.dev() && ours.ino() == current.ino() {
                    let _ = fs::remove_file(pinned);
                }
            }
        }
    }
}

async fn store<B: Body<Data = Bytes> + Unpin>(
    req: Request<B>,
    root: PathBuf,
) -> io::Result<PathBuf> {
    let size = req.body().size_hint().exact();
    if size.is_some_and(|n| n > MAX_FILE) {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let ext = extension(req.headers())?.map(str::to_owned);
    let mut body = req.into_body();
    let mut pending =
        spawn_blocking(move || Pending::create(&root, ext.as_deref(), size)).await??;
    let mut written = 0;
    while let Some(frame) = body.frame().await {
        let chunk = frame
            .map_err(|_| ErrorKind::InvalidData)?
            .into_data()
            .map_err(|_| ErrorKind::InvalidData)?;
        written += chunk.len() as u64;
        if written > MAX_FILE {
            return Err(ErrorKind::FileTooLarge.into());
        }
        if written > pending.reserved {
            return Err(ErrorKind::StorageFull.into());
        }
        // Move the cleanup guard with the write: cancellation also drops it
        // when a detached blocking task finishes. Never queue a second frame.
        pending = spawn_blocking(move || {
            pending.file.write_all(&chunk)?;
            Ok::<_, io::Error>(pending)
        })
        .await??;
    }
    if size.is_some_and(|n| written != n) {
        return Err(ErrorKind::InvalidData.into());
    }
    if written < pending.reserved {
        pending = spawn_blocking(move || {
            pending.file.set_len(written)?;
            Ok::<_, io::Error>(pending)
        })
        .await??;
    }
    Ok(pending.path.take().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::Full;
    use std::{os::unix::fs::symlink, time::SystemTime};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let id = fs::read_to_string("/proc/sys/kernel/random/uuid").unwrap();
            let path = PathBuf::from(format!("/tmp/nomi-upload-test-{}", id.trim()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[tokio::test]
    async fn private_binary_upload_and_empty_file_expire_without_touching_neighbors() {
        let scratch = Scratch::new();
        let root = scratch.0.join("uploads");
        let data = Bytes::from_static(b"\x00\xff\n");
        let req = Request::builder()
            .header("x-nomi-ext", "PNG")
            .body(Full::new(data.clone()))
            .unwrap();
        let path = store(req, root.clone()).await.unwrap();
        assert_eq!(fs::read(&path).unwrap(), data.as_ref());
        assert_eq!(path.extension().unwrap(), "PNG");
        assert_eq!(root.metadata().unwrap().mode() & 0o777, 0o700);
        assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
        let other = root.join("notes.txt");
        fs::copy(&path, &other).unwrap();
        let link = root.join("upload-01234567-89ab-4def-8012-3456789abcde.txt");
        symlink(&other, &link).unwrap();
        for file in [&path, &other] {
            File::open(file)
                .unwrap()
                .set_modified(SystemTime::UNIX_EPOCH)
                .unwrap();
        }
        let empty = Request::new(Full::new(Bytes::new()));
        let saved = store(empty, root).await.unwrap();
        assert_eq!(saved.metadata().unwrap().len(), 0);
        assert!(!path.exists());
        assert!(link.is_symlink());
        assert_eq!(fs::read(other).unwrap(), data.as_ref());
    }

    #[test]
    fn cancellation_releases_reserved_space_and_never_removes_replacements() {
        let scratch = Scratch::new();
        let root = scratch.0.join("uploads");
        let pending = Pending::create(&root, None, None).unwrap();
        let path = pending.path.clone().unwrap();
        let full = root.join("upload-01234567-89ab-4def-8012-3456789abcde");
        File::create(&full)
            .unwrap()
            .set_len(MAX_STORAGE - MAX_FILE)
            .unwrap();
        assert!(matches!(
            Pending::create(&root, None, Some(1)),
            Err(e) if e.kind() == ErrorKind::StorageFull
        ));
        drop(pending);
        assert!(!path.exists());
        let second = Pending::create(&root, None, Some(1)).unwrap();
        let path = second.path.clone().unwrap();
        fs::remove_file(&path).unwrap();
        fs::write(&path, b"unrelated").unwrap();
        drop(second);
        assert_eq!(fs::read(path).unwrap(), b"unrelated");
        let link = scratch.0.join("link");
        symlink(&root, &link).unwrap();
        assert!(Pending::create(&link, None, Some(1)).is_err());
    }

    #[tokio::test]
    async fn malformed_or_duplicate_extension_never_creates_a_file() {
        let scratch = Scratch::new();
        let root = scratch.0.join("uploads");
        for ext in ["", "../a", "a.b", "png;sh", "abcdefghijklm", "duplicate"] {
            let mut req = Request::builder().header("x-nomi-ext", ext);
            if ext == "duplicate" {
                req = req.header("x-nomi-ext", "png");
            }
            let err = store(req.body(Full::new(Bytes::new())).unwrap(), root.clone())
                .await
                .unwrap_err();
            assert_eq!(err.kind(), ErrorKind::InvalidData);
        }
        assert!(!root.exists());
    }
}
