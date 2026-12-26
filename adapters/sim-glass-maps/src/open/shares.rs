// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One request for each address, whoever asks.
//!
//! Each map of the engine keeps its own tiles and asks for them by itself. The maps of two
//! displays show the same region, and would have the servers answer everything twice.

use std::{
    collections::BTreeMap,
    future::poll_fn,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    task::{Context, Poll, Waker},
    time::Duration,
};

use sim_maplibre::maplibre::io::source_client::{
    ByteRange, HttpClient, HttpRequest, SourceFetchError,
};

/// How long an answer serves whoever asks for the same.
const RECENTLY: Duration = Duration::from_secs(60);
/// How long a failure does. It is shorter than the first pause of the engine, so that nobody who
/// asks again after a pause gets the old one.
const JUST_NOW: Duration = Duration::from_millis(500);
/// The most that answers take in memory, bytes.
const MOST: usize = 32 << 20;

/// Why a server did not answer, as far as the engine goes by it. Its own error is not to be
/// copied.
#[derive(Debug, Clone)]
struct Failure {
    is_not_found: bool,
    is_offline: bool,
    status: Option<u16>,
    is_retryable: bool,
    retry_after: Option<Duration>,
    words: String,
}

impl Failure {
    fn of(error: &SourceFetchError) -> Self {
        Self {
            is_not_found: error.is_not_found(),
            is_offline: error.is_offline(),
            status: error.http_status(),
            is_retryable: error.is_retryable(),
            retry_after: error.retry_after(),
            words: error.describe(),
        }
    }

    fn error(&self, url: &str) -> SourceFetchError {
        if self.is_not_found {
            return SourceFetchError::not_found(url);
        }
        if self.is_offline {
            return SourceFetchError::offline(url);
        }
        let words = std::io::Error::other(self.words.clone());
        let error = match self.status {
            Some(status) => SourceFetchError::http_response(url, status, words),
            None if self.is_retryable => SourceFetchError::temporary(words),
            None => SourceFetchError(Box::new(words)),
        };
        error.with_retry_after(self.retry_after)
    }
}

/// How far the request for an address is.
#[derive(Debug)]
enum Request {
    /// It is under way, and these wait for it.
    UnderWay(Vec<Waker>),
    /// It was answered then.
    Over(Duration, Result<Arc<Vec<u8>>, Failure>),
}

impl Request {
    fn is_of_use(&self, now: Duration) -> bool {
        match self {
            Self::UnderWay(_) => true,
            Self::Over(at, Ok(_)) => now.saturating_sub(*at) < RECENTLY,
            Self::Over(at, Err(_)) => now.saturating_sub(*at) < JUST_NOW,
        }
    }

    fn bytes(&self) -> usize {
        match self {
            Self::Over(_, Ok(answer)) => answer.len(),
            Self::Over(_, Err(_)) | Self::UnderWay(_) => 0,
        }
    }
}

type Requests = Mutex<BTreeMap<String, Request>>;

fn lock(requests: &Requests) -> MutexGuard<'_, BTreeMap<String, Request>> {
    // Nothing is left half done in it.
    requests.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Forgets what is old, and the oldest answers when they are too many.
fn tidy(requests: &mut BTreeMap<String, Request>, now: Duration) {
    requests.retain(|_, request| request.is_of_use(now));
    let mut bytes: usize = requests.values().map(Request::bytes).sum();
    while bytes > MOST {
        let answers = requests.iter().filter_map(|(url, request)| match request {
            Request::Over(at, Ok(answer)) => Some((*at, answer.len(), url)),
            Request::Over(_, Err(_)) | Request::UnderWay(_) => None,
        });
        let Some((_, size, url)) = answers.min() else {
            return;
        };
        let url = url.clone();
        requests.remove(&url);
        bytes = bytes.saturating_sub(size);
    }
}

/// Asks `beyond` once for an address that several ask for at about the same time.
#[derive(Clone)]
pub(crate) struct Shares<C> {
    beyond: C,
    requests: Arc<Requests>,
    clock: fn() -> Duration,
}

/// Whose turn it is to ask. If it is given up, another of those who wait does.
struct Asking<'a> {
    requests: &'a Requests,
    url: &'a str,
    over: Option<Request>,
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        let mut requests = lock(self.requests);
        let was = match self.over.take() {
            Some(over) => requests.insert(self.url.to_owned(), over),
            None => requests.remove(self.url),
        };
        drop(requests);
        if let Some(Request::UnderWay(waiting)) = was {
            waiting.into_iter().for_each(Waker::wake);
        }
    }
}

impl<C> Shares<C> {
    /// Shares the answers of `beyond`, by the time that `clock` tells.
    pub(crate) fn new(beyond: C, clock: fn() -> Duration) -> Self {
        Self {
            beyond,
            requests: Arc::default(),
            clock,
        }
    }

    /// Forgets an answer. A request that is under way brings another one.
    fn forget(&self, url: &str) {
        let mut requests = lock(&self.requests);
        if let Some(Request::Over(..)) = requests.get(url) {
            requests.remove(url);
        }
    }

    /// The answer that there is. `None` when the caller is to ask, and waits while another does.
    fn known(
        &self,
        url: &str,
        context: &Context<'_>,
    ) -> Poll<Option<Result<Arc<Vec<u8>>, Failure>>> {
        let mut requests = lock(&self.requests);
        tidy(&mut requests, (self.clock)());
        match requests.get_mut(url) {
            None => {
                requests.insert(url.to_owned(), Request::UnderWay(Vec::new()));
                Poll::Ready(None)
            }
            Some(Request::UnderWay(waiting)) => {
                if !waiting.iter().any(|one| one.will_wake(context.waker())) {
                    waiting.push(context.waker().clone());
                }
                Poll::Pending
            }
            Some(Request::Over(_, answer)) => Poll::Ready(Some(answer.clone())),
        }
    }
}

#[async_trait::async_trait]
impl<C: HttpClient> HttpClient for Shares<C> {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceFetchError> {
        if let Some(known) = poll_fn(|context| self.known(url, context)).await {
            return match known {
                Ok(answer) => Ok(answer.to_vec()),
                Err(failure) => Err(failure.error(url)),
            };
        }
        let mut asking = Asking {
            requests: &self.requests,
            url,
            over: None,
        };
        let answer = self.beyond.fetch(url).await;
        let shared = match &answer {
            Ok(bytes) => Ok(Arc::new(bytes.clone())),
            Err(error) => Err(Failure::of(error)),
        };
        asking.over = Some(Request::Over((self.clock)(), shared));
        drop(asking);
        answer
    }

    async fn fetch_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, SourceFetchError> {
        self.beyond.fetch_range(url, range).await
    }

    async fn forget_response(&self, request: &HttpRequest) {
        self.forget(&request.url);
        self.beyond.forget_response(request).await;
    }
}

#[cfg(test)]
mod tests;
