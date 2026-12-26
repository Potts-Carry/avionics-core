// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is asked once, and what twice.

use std::{
    pin::Pin,
    sync::atomic::{AtomicU64, AtomicUsize, Ordering},
    task::Wake,
};

use super::*;

/// Answers when it is told to.
#[derive(Clone, Default)]
struct Slow {
    asked: Arc<AtomicUsize>,
    /// The status it answers with, once it does.
    status: Arc<Mutex<Option<u16>>>,
}

impl Slow {
    fn answer(&self, status: Option<u16>) {
        *self.status.lock().expect("no panic") = status;
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

#[async_trait::async_trait]
impl HttpClient for Slow {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceFetchError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let status = poll_fn(|_| {
            let status = *self.status.lock().expect("no panic");
            status.map_or(Poll::Pending, Poll::Ready)
        });
        match status.await {
            200 => Ok(url.as_bytes().to_vec()),
            404 => Err(SourceFetchError::not_found(url)),
            0 => Err(SourceFetchError::temporary(std::io::Error::other("cut"))),
            status => {
                let busy = SourceFetchError::http_response(url, status, std::fmt::Error);
                Err(busy.with_retry_after(Some(Duration::from_secs(70))))
            }
        }
    }

    async fn fetch_range(&self, url: &str, _: ByteRange) -> Result<Vec<u8>, SourceFetchError> {
        Err(SourceFetchError::not_found(url))
    }
}

type Answer<'a> = Pin<Box<dyn Future<Output = Result<Vec<u8>, SourceFetchError>> + Send + 'a>>;

fn poll(answer: &mut Answer<'_>) -> Poll<Result<Vec<u8>, SourceFetchError>> {
    answer
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
}

fn stands() -> Duration {
    Duration::ZERO
}

const A: &str = "https://a.test/1";

#[test]
fn an_address_is_asked_once_while_it_is_under_way() {
    let slow = Slow::default();
    let shares = Shares::new(slow.clone(), stands);
    let mut both = [shares.fetch(A), shares.fetch(A)];
    let mut other = shares.fetch("https://a.test/2");
    assert!(both.iter_mut().all(|one| poll(one).is_pending()));
    assert!(poll(&mut other).is_pending());
    assert_eq!(slow.asked(), 2, "one for each address");
    slow.answer(Some(200));
    for one in &mut both {
        let Poll::Ready(Ok(answer)) = poll(one) else {
            panic!("an answer");
        };
        assert_eq!(answer, A.as_bytes());
    }
    assert_eq!(slow.asked(), 2);
}

/// Counts how often it is woken.
#[derive(Default)]
struct Bell(AtomicUsize);

impl Wake for Bell {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn who_waits_is_woken_by_the_answer() {
    let slow = Slow::default();
    let shares = Shares::new(slow.clone(), stands);
    let (mut first, mut second) = (shares.fetch(A), shares.fetch(A));
    assert!(poll(&mut first).is_pending());
    let bell = Arc::new(Bell::default());
    let waker = Waker::from(Arc::clone(&bell));
    let waits = second.as_mut().poll(&mut Context::from_waker(&waker));
    assert!(waits.is_pending());
    assert_eq!(bell.0.load(Ordering::SeqCst), 0);
    slow.answer(Some(200));
    assert!(poll(&mut first).is_ready());
    assert_eq!(bell.0.load(Ordering::SeqCst), 1);
}

#[test]
fn who_waits_asks_when_the_other_gives_up() {
    let slow = Slow::default();
    let shares = Shares::new(slow.clone(), stands);
    let (mut first, mut second) = (shares.fetch(A), shares.fetch(A));
    assert!(poll(&mut first).is_pending());
    assert!(poll(&mut second).is_pending());
    drop(first);
    slow.answer(Some(200));
    assert!(matches!(poll(&mut second), Poll::Ready(Ok(_))));
    assert_eq!(slow.asked(), 2);
}

/// Milliseconds since the start of the test below. No other one looks at it.
static CLOCK: AtomicU64 = AtomicU64::new(0);

fn clock() -> Duration {
    Duration::from_millis(CLOCK.load(Ordering::SeqCst))
}

#[test]
fn an_answer_serves_for_a_minute_and_a_failure_for_a_moment() {
    let slow = Slow::default();
    let shares = Shares::new(slow.clone(), clock);
    let ask = |at: u64| {
        CLOCK.store(at, Ordering::SeqCst);
        pollster::block_on(shares.fetch(A))
    };
    slow.answer(Some(503));
    assert!(ask(0).is_err());
    assert!(ask(499).is_err());
    assert_eq!(slow.asked(), 1, "a moment");
    slow.answer(Some(200));
    // The engine asks again after a second at the earliest.
    assert!(ask(500).is_ok());
    assert!(ask(60_499).is_ok());
    assert_eq!(slow.asked(), 2, "a minute");
    assert!(ask(60_500).is_ok());
    assert_eq!(slow.asked(), 3);
}

#[test]
fn a_shared_failure_says_what_the_first_said() {
    for status in [404, 503, 429, 403, 0] {
        let slow = Slow::default();
        slow.answer(Some(status));
        let shares = Shares::new(slow.clone(), stands);
        let [first, second] = [(); 2].map(|()| {
            let error = pollster::block_on(shares.fetch(A)).expect_err("it fails");
            (
                error.is_not_found(),
                error.http_status(),
                error.is_retryable(),
                error.retry_after(),
                error.is_offline(),
            )
        });
        assert_eq!(first, second, "{status}");
        assert_eq!(slow.asked(), 1, "{status}");
    }
}

#[test]
fn the_oldest_answers_leave_a_full_memory() {
    let answer = |at: u64, bytes| {
        let kept = Ok(Arc::new(vec![0; bytes]));
        Request::Over(Duration::from_millis(at), kept)
    };
    let mut requests = BTreeMap::from([
        ("a".to_owned(), answer(2, MOST / 2)),
        ("b".to_owned(), answer(1, MOST / 2)),
        ("c".to_owned(), Request::UnderWay(Vec::new())),
    ]);
    tidy(&mut requests, Duration::from_millis(3));
    assert_eq!(requests.len(), 3);
    requests.insert("d".to_owned(), answer(3, 1));
    tidy(&mut requests, Duration::from_millis(3));
    assert_eq!(requests.keys().collect::<Vec<_>>(), ["a", "c", "d"]);
}
