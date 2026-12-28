use std::fmt::Write;
use std::fs;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

use hf_hub::progress::{DownloadEvent, ProgressEvent, ProgressHandler};
use hf_hub::{HFClient, HFClientBuilder, HFError, HFRepository, RepoTypeModel};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::sync::watch;

use crate::i18n::session as text;

const FILE_NAME: &str = "SenseVoiceSmall-Q8_0.gguf";
const REVISION: &str = "4a08b8e900b38a977e32eb08d5d0697d6e72ba04";
const SHA256: &str = "6c759ee4c9748c9b3f7a5a60ca74f0f7e685fb9d45d1378fce7cfd62f59adf29";
const MODEL_BYTES: u64 = 252_684_608;
const BUFFER_BYTES: usize = 256 * 1024;

#[derive(Debug, Error)]
pub enum ModelError {
    #[error("{}", text::model_access_failed(path.display(), source))]
    Io { path: PathBuf, source: io::Error },
    #[error("{}", text::model_download_failed(source))]
    Hub { source: Box<HFError> },
    #[error("{}", text::model_integrity_failed())]
    Integrity,
    #[error("{}", text::model_check_failed(.0))]
    Worker(tokio::task::JoinError),
}

impl ModelError {
    fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io { path: path.into(), source }
    }

    fn hub(source: HFError) -> Self {
        Self::Hub { source: Box::new(source) }
    }
}

pub async fn installed(root_dir: impl AsRef<Path>) -> Result<Option<PathBuf>, ModelError> {
    let root_dir = root_dir.as_ref();
    verified(model_dir(root_dir).join(FILE_NAME)).await
}

fn model_dir(root_dir: impl AsRef<Path>) -> PathBuf {
    let root_dir = root_dir.as_ref();
    root_dir.join("sensevoice")
}

fn repository() -> Result<HFRepository<RepoTypeModel>, ModelError> {
    let client = match std::env::var_os("HF_ENDPOINT") {
        Some(endpoint) => HFClientBuilder::new().endpoint(endpoint.to_string_lossy()).build(),
        None => HFClient::new(),
    }
    .map_err(ModelError::hub)?;
    Ok(client.model("handy-computer", "SenseVoiceSmall-gguf"))
}

async fn cached(repo: &HFRepository<RepoTypeModel>) -> Result<Option<PathBuf>, ModelError> {
    match repo
        .download_file()
        .filename(FILE_NAME)
        .revision(REVISION)
        .local_files_only(true)
        .send()
        .await
    {
        Ok(path) => verified(path).await,
        Err(HFError::LocalEntryNotFound { .. } | HFError::EntryNotFound { .. }) => Ok(None),
        Err(error) => Err(ModelError::hub(error)),
    }
}

async fn verified(path: impl Into<PathBuf>) -> Result<Option<PathBuf>, ModelError> {
    let path = path.into();
    tokio::task::spawn_blocking(move || match check_local(&path) {
        Ok(valid) => Ok(valid.then_some(path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ModelError::io(path, error)),
    })
    .await
    .map_err(ModelError::Worker)?
}

fn check_local(path: impl AsRef<Path>) -> io::Result<bool> {
    let path = path.as_ref();
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() || metadata.len() != MODEL_BYTES {
        return Ok(false);
    }

    let file = fs::File::open(path)?;
    let mut reader = BufReader::with_capacity(BUFFER_BYTES, file.take(MODEL_BYTES + 1));
    let mut digest = Sha256::new();
    let mut bytes = 0;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            break;
        }
        let len = chunk.len();
        digest.update(chunk);
        bytes += len as u64;
        reader.consume(len);
    }
    Ok(bytes == MODEL_BYTES && hex_digest(digest) == SHA256)
}

fn hex_digest(digest: Sha256) -> String {
    let mut hex = String::with_capacity(SHA256.len());
    for byte in digest.finalize() {
        write!(hex, "{byte:02x}").expect("writing a digest to a String cannot fail");
    }
    hex
}

struct DownloadProgress(watch::Sender<u8>);

impl ProgressHandler for DownloadProgress {
    fn on_progress(&self, event: &ProgressEvent) {
        let bytes = match event {
            ProgressEvent::Download(DownloadEvent::AggregateProgress {
                bytes_completed, ..
            }) => *bytes_completed,
            ProgressEvent::Download(DownloadEvent::Progress { files }) => {
                let Some(file) = files.iter().find(|file| file.filename == FILE_NAME) else {
                    return;
                };
                file.bytes_completed
            },
            _ => return,
        };
        let percent = (100 * bytes.min(MODEL_BYTES) / MODEL_BYTES).min(99) as u8;
        self.0.send_if_modified(|old| {
            if percent <= *old {
                return false;
            }
            *old = percent;
            true
        });
    }
}

pub async fn download(
    root_dir: impl AsRef<Path>,
    progress: watch::Sender<u8>,
) -> Result<PathBuf, ModelError> {
    let root_dir = root_dir.as_ref();
    if let Some(path) = installed(root_dir).await? {
        return Ok(path);
    }
    let dir = model_dir(root_dir);
    if let Err(error) = tokio::fs::create_dir_all(&dir).await {
        return Err(ModelError::io(dir, error));
    }
    let repo = repository()?;
    let path = if let Some(source) = cached(&repo).await? {
        let path = dir.join(FILE_NAME);
        if let Err(error) = tokio::fs::copy(source, &path).await {
            return Err(ModelError::io(path, error));
        }
        path
    } else {
        repo.download_file()
            .filename(FILE_NAME)
            .revision(REVISION)
            .local_dir(dir)
            .progress(DownloadProgress(progress))
            .send()
            .await
            .map_err(ModelError::hub)?
    };
    verified(path).await?.ok_or(ModelError::Integrity)
}
