// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The public servers of open tiles, and what is kept of their answers.

use std::{
    collections::BTreeSet,
    fs::{self, DirEntry},
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use sim_maplibre::cache_tile_json;
use sim_maplibre::maplibre::io::{
    resource_loader::SharedLoader,
    source_client::{ByteRange, HttpClient, HttpRequest, ResourceKind, SourceFetchError},
};

use super::{
    memory::{self, TilesInMemory},
    shares::Shares,
};
use crate::MapSources;

/// The beginnings of every address that is asked, with their last slash: the heights, and the
/// vector tiles with their description and letters. All of it is open data.
const SERVERS: [&str; 2] = [
    "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/",
    "https://tiles.openfreemap.org/",
];

/// Where the tiles of open maps come from.
///
/// It names no server and takes no loader, so no map of another source can be had through it.
#[derive(Debug, Clone)]
pub struct OpenTiles(Origin);

#[derive(Debug, Clone)]
enum Origin {
    PublicServers(Option<TileCache>),
    Memory(TilesInMemory),
}

impl OpenTiles {
    /// Asks the public servers of open data for heights of the ground, and for the water, roads,
    /// borders, towns and airports of OpenStreetMap. The answers are kept in `cache`; without one
    /// every tile is asked for anew in each run.
    ///
    /// Those servers are asked while flying, and the address of a tile tells them which region is
    /// looked at. A program says so, and has a way to turn it off: [`crate::OpenGround::none`].
    /// This is nothing for tests: they use [`Self::from_memory`].
    #[must_use]
    pub const fn from_public_servers(cache: Option<TileCache>) -> Self {
        Self(Origin::PublicServers(cache))
    }

    /// Takes the tiles in memory. No server is asked for anything.
    #[must_use]
    pub const fn from_memory(tiles: TilesInMemory) -> Self {
        Self(Origin::Memory(tiles))
    }

    /// What the engine draws from.
    pub(super) fn supply(self) -> Supply {
        match self.0 {
            Origin::PublicServers(cache) => {
                let folder = cache.as_ref().map(|cache| cache.folder.clone());
                let sources = MapSources::real_world();
                Supply::of(from_the_network(folder), &SERVERS, sources, cache)
            }
            Origin::Memory(tiles) => {
                let (memory, sources) = tiles.loader();
                Supply::of(memory, &memory::NAMES, sources, None)
            }
        }
    }
}

/// The loader that asks the servers, and keeps their answers in `folder`.
#[cfg(not(test))]
fn from_the_network(folder: Option<PathBuf>) -> impl HttpClient {
    // Without the loader's correction of coasts: it asks for tiles at addresses that a server
    // gave it, past the list above.
    sim_maplibre::HybridTileLoader::new(None, folder)
}

/// A build for tests has no way to the public servers.
#[cfg(test)]
fn from_the_network(_: Option<PathBuf>) -> impl HttpClient {
    tests::NoNetwork
}

/// A folder for the answers of the tile servers, with a limit.
///
/// The folder is best for this alone. When the answers take more than the limit, the oldest go
/// until a quarter of it is free. It is looked at when the maps begin, and again after each eighth
/// of the limit that has come since, so for a moment it can be that much over.
#[derive(Debug, Clone)]
pub struct TileCache {
    folder: PathBuf,
    limit: u64,
}

impl TileCache {
    /// Keeps up to `limit` bytes in `folder`.
    #[must_use]
    pub const fn new(folder: PathBuf, limit: u64) -> Self {
        Self { folder, limit }
    }

    /// Bytes that may come before the folder is looked at again.
    const fn step(&self) -> u64 {
        self.limit / 8
    }

    fn tidy_blocking(&self) {
        let left = self.trim_blocking();
        tracing::debug!(left, limit = self.limit, "tiles on the disk");
    }

    /// Removes the oldest files if there are too many. Returns the bytes that stay.
    fn trim_blocking(&self) -> u64 {
        let mut files = Vec::new();
        for part in within(&self.folder).filter(is_of_the_library) {
            list(&part.path(), &mut files);
        }
        let bytes: u64 = files.iter().map(|file| file.bytes).sum();
        if bytes <= self.limit {
            return bytes;
        }
        self.remove_oldest(files, bytes)
    }

    /// Removes the oldest of `files`, which take `bytes`, until a quarter of the limit is free.
    /// Returns the bytes that stay.
    fn remove_oldest(&self, mut files: Vec<Kept>, mut bytes: u64) -> u64 {
        files.sort_by_key(|file| file.written);
        for file in files {
            if bytes <= self.limit / 4 * 3 {
                break;
            }
            // The library asks again for an answer whose file is gone.
            match fs::remove_file(&file.path) {
                Ok(()) => bytes = bytes.saturating_sub(file.bytes),
                // Another program that uses the folder was first.
                Err(error) if error.kind() == ErrorKind::NotFound => {
                    bytes = bytes.saturating_sub(file.bytes);
                }
                Err(error) => {
                    tracing::warn!(error = %error, "an old tile cannot be removed from the disk");
                }
            }
        }
        bytes
    }
}

/// A file of the folder.
struct Kept {
    path: PathBuf,
    bytes: u64,
    written: SystemTime,
}

fn within(folder: &Path) -> impl Iterator<Item = DirEntry> + use<> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    entries.filter_map(Result::ok)
}

/// Whether a part of the folder was made by the library that keeps the answers. Whatever else
/// may be there is nobody's to remove.
fn is_of_the_library(part: &DirEntry) -> bool {
    let name = part.file_name();
    let name = name.to_string_lossy();
    name == "tmp" || name.starts_with("content-v") || name.starts_with("index-v")
}

/// Adds the files below `folder` to `files`. A link is not followed.
fn list(folder: &Path, files: &mut Vec<Kept>) {
    for entry in within(folder) {
        let Ok(about) = entry.metadata() else {
            continue;
        };
        if about.is_dir() {
            list(&entry.path(), files);
        } else if about.is_file() {
            files.push(Kept {
                path: entry.path(),
                bytes: about.len(),
                written: about.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            });
        }
    }
}

/// The most servers that a refusal is noted of. A hostile answer could name any number.
const MANY: usize = 16;

/// What the servers did with the requests.
#[derive(Debug, Default)]
pub(super) struct News {
    /// Whether the last request for the description of the vector tiles got no answer that can be
    /// read. The engine says so of a tile, but not of this.
    description_failed: AtomicBool,
    /// Bytes that came.
    came: AtomicU64,
    /// The servers that were refused.
    refused: Mutex<BTreeSet<String>>,
}

impl News {
    /// Notes that the server of `url` was refused, and says so if it is the first time.
    fn refuse(&self, url: &str) {
        let server = url.split('/').nth(2).unwrap_or(url);
        let mut refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
        if refused.len() < MANY && refused.insert(server.to_owned()) {
            tracing::warn!(server, "not a server of open tiles, so it is not asked");
        }
    }

    /// Whether the last request for the description of the vector tiles failed.
    pub(super) fn description_failed(&self) -> bool {
        self.description_failed.load(Ordering::Relaxed)
    }
}

/// Lets requests through to the servers it knows, and to no other.
///
/// The address of the vector tiles is in a document that a server sends, so that a list of the
/// addresses we write ourselves would not do.
#[derive(Clone)]
struct Gate<C> {
    servers: &'static [&'static str],
    /// The address of the description of the vector tiles.
    description: Option<String>,
    news: Arc<News>,
    beyond: C,
}

impl<C> Gate<C> {
    /// Notes what became of the request for `url`. Returns why its answer is of no use, if it is a
    /// description that cannot be read.
    fn heard(&self, url: &str, answer: &Result<Vec<u8>, SourceFetchError>) -> Option<String> {
        self.weigh(answer);
        if self.description.as_deref() != Some(url) {
            return None;
        }
        let read = answer.as_ref().map(|bytes| cache_tile_json(url, bytes));
        let failed = &self.news.description_failed;
        failed.store(!matches!(read, Ok(Ok(()))), Ordering::Relaxed);
        read.ok()?.err().map(|error| error.to_string())
    }

    fn weigh(&self, answer: &Result<Vec<u8>, SourceFetchError>) {
        if let Ok(bytes) = answer {
            let came = bytes.len() as u64;
            self.news.came.fetch_add(came, Ordering::Relaxed);
        }
    }

    fn is_open(&self, url: &str) -> bool {
        let known = self.servers.iter().any(|server| url.starts_with(server));
        // A step up would lead out of the folder that the list names.
        let steps_up = url.contains("..") || url.contains('\\');
        // Whoever reads an address leaves out its tabs and line breaks, and `.<tab>.` steps up.
        let is_plain = !url.contains(char::is_control);
        known && is_plain && !steps_up && !url.to_ascii_lowercase().contains("%2e")
    }

    fn refused(&self, url: &str) -> Option<SourceFetchError> {
        (!self.is_open(url)).then(|| {
            self.news.refuse(url);
            // Not "there is no such tile": the map would be whole without it.
            let words = format!("{url} is not on the list of open tiles");
            SourceFetchError(Box::new(std::io::Error::other(words)))
        })
    }
}

#[async_trait::async_trait]
impl<C: HttpClient> HttpClient for Gate<C> {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceFetchError> {
        if let Some(refused) = self.refused(url) {
            return Err(refused);
        }
        let why = {
            let answer = self.beyond.fetch(url).await;
            match self.heard(url, &answer) {
                Some(why) => why,
                None => return answer,
            }
        };
        // If it were kept, the next request would get the same again.
        let request = HttpRequest::new(url, ResourceKind::Source);
        self.beyond.forget_response(&request).await;
        Err(SourceFetchError::temporary(std::io::Error::other(why)))
    }

    async fn fetch_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, SourceFetchError> {
        if let Some(refused) = self.refused(url) {
            return Err(refused);
        }
        let answer = self.beyond.fetch_range(url, range).await;
        self.weigh(&answer);
        answer
    }

    async fn forget_response(&self, request: &HttpRequest) {
        if self.is_open(&request.url) {
            self.beyond.forget_response(request).await;
        }
    }
}

/// The time since the program first asked for it.
fn since_start() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

/// What the engine draws from: open tiles, through the gate, each asked for once.
#[derive(Clone)]
pub(crate) struct Supply {
    pub(super) loader: SharedLoader,
    pub(super) sources: MapSources,
    pub(super) news: Arc<News>,
    cache: Option<TileCache>,
    /// The bytes that had come when the folder was last looked at.
    trimmed_at: Option<u64>,
}

impl Supply {
    /// What `beyond` answers for `servers`. Only the tests give others than the public ones.
    pub(crate) fn of(
        beyond: impl HttpClient,
        servers: &'static [&'static str],
        sources: MapSources,
        cache: Option<TileCache>,
    ) -> Self {
        let news = Arc::new(News::default());
        let gate = Gate {
            servers,
            description: sources.endpoints.vector_tilejson.clone(),
            news: Arc::clone(&news),
            beyond,
        };
        Self {
            loader: SharedLoader::new(Shares::new(gate, since_start)),
            sources,
            news,
            cache,
            trimmed_at: None,
        }
    }

    /// Holds the folder to its limit, if enough has come since the last time.
    pub(super) fn tidy_blocking(&mut self) {
        if let Some(cache) = self.untidy() {
            cache.tidy_blocking();
        }
    }

    /// The same on a thread of its own, for a thread that draws a display.
    pub(super) fn tidy_beside(&mut self) {
        let Some(cache) = self.untidy() else { return };
        let began = thread::Builder::new()
            .name("open-tiles".to_owned())
            .spawn(move || cache.tidy_blocking());
        if let Err(error) = began {
            tracing::warn!(error = %error, "no thread to look after the tiles on the disk");
        }
    }

    /// The folder, if enough has come since it was last looked at.
    fn untidy(&mut self) -> Option<TileCache> {
        let cache = self.cache.as_ref()?;
        let came = self.news.came.load(Ordering::Relaxed);
        let due = self
            .trimmed_at
            .is_none_or(|at| came.saturating_sub(at) >= cache.step().max(1));
        due.then(|| {
            self.trimmed_at = Some(came);
            cache.clone()
        })
    }
}

#[cfg(test)]
mod tests;
