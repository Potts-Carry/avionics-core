// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which servers are asked, and what stays on the disk.

use std::thread;

use sim_maplibre::{
    AWS_TERRARIUM_DEM_URL_TEMPLATE, ESRI_WORLD_IMAGERY_URL_TEMPLATE,
    OPENFREEMAP_PLANET_TILEJSON_URL,
};

use super::*;

/// What a build for tests has in the place of the network.
#[derive(Clone)]
pub(super) struct NoNetwork;

#[async_trait::async_trait]
impl HttpClient for NoNetwork {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceFetchError> {
        panic!("a test asks a public server for {url}");
    }
}

/// A description that can be read.
const PLAN: &[u8] = br#"{"tilejson":"3.0.0","tiles":["https://tiles.openfreemap.org/{z}"]}"#;

/// Answers everything, and writes down what it was asked, and what it was told to forget.
#[derive(Clone, Default)]
struct Everything(Arc<Mutex<Vec<String>>>);

#[async_trait::async_trait]
impl HttpClient for Everything {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceFetchError> {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(url.to_owned());
        drop(asked);
        if url.ends_with("busy") {
            let busy = std::io::Error::other("busy");
            return Err(SourceFetchError::http_response(url, 503, busy));
        }
        Ok(if url.ends_with("planet") {
            PLAN.to_vec()
        } else {
            vec![0; 10]
        })
    }

    async fn forget_response(&self, request: &HttpRequest) {
        let mut asked = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push(format!("forget {}", request.url));
    }
}

fn gate() -> (Gate<Everything>, Everything) {
    let beyond = Everything::default();
    let gate = Gate {
        servers: &SERVERS,
        description: Some("https://tiles.openfreemap.org/busy".to_owned()),
        news: Arc::default(),
        beyond: beyond.clone(),
    };
    (gate, beyond)
}

#[test]
fn only_the_servers_of_open_tiles_are_asked() {
    let (gate, beyond) = gate();
    for url in [
        "https://tile.googleapis.com/v1/3dtiles/root.json",
        "https://tile.googleapis.com/v1/3dtiles/datasets/a/files/b.glb?session=c",
        ESRI_WORLD_IMAGERY_URL_TEMPLATE,
        "http://tiles.openfreemap.org/planet",
        "https://tiles.openfreemap.org.example.com/planet",
        "https://tiles.openfreemap.org@example.com/planet",
        "https://s3.amazonaws.com/another-bucket/1/2/3.png",
        "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/../../another-bucket/3.png",
        "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/%2E%2e/%2e%2e/bucket/3.png",
        "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/..\\..\\bucket\\3.png",
        "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/.\t./.\t./bucket/3.png",
        "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/.\n./.\r./bucket/3.png",
    ] {
        let answer = pollster::block_on(gate.fetch(url));
        let error = answer.expect_err(url);
        // The map lacks it, and nothing hurries to ask for it again.
        assert!(!error.is_not_found() && !error.is_retryable(), "{url}");
        let part = pollster::block_on(gate.fetch_range(
            url,
            ByteRange {
                offset: 0,
                length: 1,
            },
        ));
        assert!(part.is_err(), "a part of {url}");
        let request = HttpRequest::new(url, ResourceKind::Tile);
        pollster::block_on(gate.forget_response(&request));
    }
    assert_eq!(*beyond.0.lock().expect("no panic"), Vec::<String>::new());
    // Each server is told of once, however often it is refused.
    let refused = gate.news.refused.lock().expect("no panic");
    assert_eq!(refused.len(), 6, "{refused:?}");
}

#[test]
fn every_address_of_the_public_sources_is_let_through() {
    let supply = OpenTiles::from_public_servers(None).supply();
    let sources = &supply.sources;
    assert_eq!(sources.endpoints.dem_tiles, AWS_TERRARIUM_DEM_URL_TEMPLATE);
    let vectors = sources.endpoints.vector_tilejson.as_deref();
    assert_eq!(vectors, Some(OPENFREEMAP_PLANET_TILEJSON_URL));
    let letters = sources.glyphs.as_deref().expect("names are lettered");
    let (gate, _) = gate();
    for url in [
        AWS_TERRARIUM_DEM_URL_TEMPLATE,
        OPENFREEMAP_PLANET_TILEJSON_URL,
        letters,
        "https://tiles.openfreemap.org/planet/20261216_001001_pt/9/148/194.pbf",
        "https://tiles.openfreemap.org/fonts/Noto%20Sans%20Regular/0-255.pbf",
    ] {
        assert!(gate.is_open(url), "{url}");
    }
}

/// What the tests and the measurements are built with cannot ask the public servers.
#[test]
#[should_panic(expected = "a test asks a public server")]
fn a_build_for_tests_has_no_way_to_the_public_servers() {
    let supply = OpenTiles::from_public_servers(None).supply();
    let answer = supply.loader.fetch(OPENFREEMAP_PLANET_TILEJSON_URL);
    drop(pollster::block_on(answer));
}

#[test]
fn what_two_displays_need_is_asked_once() {
    let asked = Everything::default();
    let sources = MapSources::real_world();
    let supply = Supply::of(asked.clone(), &SERVERS, sources, None);
    for _ in 0..2 {
        let answer = supply.loader.fetch(OPENFREEMAP_PLANET_TILEJSON_URL);
        assert_eq!(pollster::block_on(answer).expect("an answer"), PLAN);
    }
    assert_eq!(asked.0.lock().expect("no panic").len(), 1);
}

#[test]
fn a_description_that_does_not_come_is_told() {
    let (gate, _) = gate();
    let description = "https://tiles.openfreemap.org/busy";
    let another = "https://tiles.openfreemap.org/planet";
    pollster::block_on(gate.fetch(another)).expect("an answer");
    assert!(!gate.news.description_failed());
    pollster::block_on(gate.fetch(description)).expect_err("it is busy");
    assert!(gate.news.description_failed());
    pollster::block_on(gate.fetch(another)).expect("an answer");
    assert!(
        gate.news.description_failed(),
        "another address says nothing of it"
    );
    assert_eq!(gate.heard(description, &Ok(PLAN.to_vec())), None);
    assert!(!gate.news.description_failed());
    let came = 3 * PLAN.len() as u64;
    assert_eq!(gate.news.came.load(Ordering::Relaxed), came);
}

#[test]
fn a_description_that_cannot_be_read_is_told_and_not_kept() {
    let (mut gate, beyond) = gate();
    let description = "https://tiles.openfreemap.org/torn";
    gate.description = Some(description.to_owned());
    let answer = pollster::block_on(gate.fetch(description));
    assert!(answer.is_err_and(|error| error.is_retryable()));
    assert!(gate.news.description_failed());
    let asked = beyond.0.lock().expect("no panic");
    assert_eq!(*asked, [description, &format!("forget {description}")]);
}

/// The engine cannot read an answer, and says so before it asks again.
#[test]
fn an_answer_of_no_use_is_forgotten_all_the_way_down() {
    let asked = Everything::default();
    let supply = Supply::of(asked.clone(), &SERVERS, MapSources::real_world(), None);
    let url = "https://tiles.openfreemap.org/planet/1/2/3.pbf";
    let request = HttpRequest::new(url, ResourceKind::Tile);
    pollster::block_on(async {
        supply.loader.fetch(url).await.expect("an answer");
        supply.loader.forget_response(&request).await;
        supply.loader.fetch(url).await.expect("an answer");
    });
    let asked = asked.0.lock().expect("no panic");
    assert_eq!(*asked, [url, &format!("forget {url}"), url]);
}

/// An answer kept as the engine keeps it, which does not tell the library its length.
fn keep(at: &Path, n: u8) {
    let answer = vec![n; 10_000];
    cacache::write_sync(at, format!("tile {n}"), answer).expect("it is kept");
    // The times of files may be no finer than some milliseconds.
    thread::sleep(Duration::from_millis(20));
}

/// The tiles of `0..12` that are kept in the folder.
fn kept(at: &Path) -> Vec<u8> {
    let there = |n: &u8| cacache::read_sync(at, format!("tile {n}")).is_ok();
    (0..12).filter(there).collect()
}

#[test]
fn the_oldest_answers_leave_a_full_folder() {
    let folder = tempfile::tempdir().expect("a folder");
    let at = folder.path().join("tiles");
    // Each answer takes a few hundred bytes more than its length.
    let cache = TileCache::new(at.clone(), 105_000);
    assert_eq!(cache.trim_blocking(), 0, "there is no folder yet");
    (0..10).for_each(|n| keep(&at, n));
    let mine = at.join("mine").join("letter.txt");
    fs::create_dir(at.join("mine")).expect("a folder of somebody else");
    fs::write(&mine, [0; 200_000]).expect("a file in it");
    let bytes = cache.trim_blocking();
    assert!((100_000..=105_000).contains(&bytes), "{bytes}");
    assert_eq!(kept(&at).len(), 10, "at the limit all of it stays");
    keep(&at, 10);
    let bytes = cache.trim_blocking();
    assert!((60_000..=78_750).contains(&bytes), "{bytes}");
    assert_eq!(kept(&at), [4, 5, 6, 7, 8, 9, 10]);
    assert!(mine.exists(), "it is not ours");
    // What has gone can come again.
    keep(&at, 0);
    assert_eq!(kept(&at), [0, 4, 5, 6, 7, 8, 9, 10]);
}

#[test]
fn the_folder_is_looked_at_again_when_enough_has_come() {
    let folder = tempfile::tempdir().expect("a folder");
    let at = folder.path();
    let cache = TileCache::new(at.to_path_buf(), 80_000);
    let sources = MapSources::real_world();
    let mut supply = Supply::of(Everything::default(), &SERVERS, sources, Some(cache));
    (0..9).for_each(|n| keep(at, n));
    supply.tidy_blocking();
    let left = kept(at).len();
    assert!(left < 9, "at the start");
    (0..9).for_each(|n| keep(at, n));
    supply.news.came.fetch_add(9_999, Ordering::Relaxed);
    supply.tidy_blocking();
    assert_eq!(kept(at).len(), 9, "too early");
    supply.news.came.fetch_add(1, Ordering::Relaxed);
    supply.tidy_blocking();
    assert!(kept(at).len() < 9, "an eighth of the limit has come");
}

/// A display must not stand still while a folder is looked through.
#[test]
fn a_folder_is_tidied_beside_the_display() {
    let folder = tempfile::tempdir().expect("a folder");
    let at = folder.path();
    let cache = TileCache::new(at.to_path_buf(), 80_000);
    let sources = MapSources::real_world();
    let mut supply = Supply::of(Everything::default(), &SERVERS, sources, Some(cache));
    (0..9).for_each(|n| keep(at, n));
    supply.tidy_beside();
    let begun = Instant::now();
    while kept(at).len() == 9 {
        assert!(begun.elapsed() < Duration::from_secs(60), "nobody tidies");
        thread::sleep(Duration::from_millis(5));
    }
}

/// Another program was first: what it has removed is gone all the same, and no newer answer has to
/// go for it.
#[test]
fn what_another_program_has_removed_counts_as_gone() {
    let folder = tempfile::tempdir().expect("a folder");
    let at = folder.path();
    let cache = TileCache::new(at.to_path_buf(), 100);
    let file = |n: u64| Kept {
        path: at.join(n.to_string()),
        bytes: 20,
        written: SystemTime::UNIX_EPOCH + Duration::from_secs(n),
    };
    // Of six files the three oldest have to go, and two of them have gone already.
    (2..6).for_each(|n| fs::write(at.join(n.to_string()), [0; 20]).expect("a file"));
    assert_eq!(cache.remove_oldest((0..6).map(file).collect(), 120), 60);
    let there = |n: &u32| at.join(n.to_string()).exists();
    assert_eq!((0..6).filter(there).collect::<Vec<u32>>(), [3, 4, 5]);
}

/// The name of the folder for a program that this test has started.
const SHARED: &str = "OPEN_TILES_SHARED_FOLDER";

/// Writes the same answers as everybody else, reads them, and now and then removes the oldest.
fn uses(at: &Path, who: u8) {
    const ANSWERS: usize = 12;
    let cache = TileCache::new(at.to_path_buf(), 600_000);
    for round in 0..15 {
        for n in 0..ANSWERS {
            let name = format!("tile {}", (n + usize::from(who)) % ANSWERS);
            // Each answer is of one value only and says its length, so half of one would show.
            let length = 20_000 + 1_000 * usize::from(who) + round;
            let written = cacache::write_sync(at, &name, vec![who; length]);
            drop(written);
            if let Ok(read) = cacache::read_sync(at, &name) {
                let by = read.first().copied().expect("an answer is not empty");
                assert!(read.iter().all(|value| *value == by), "two answers in one");
                let its_length = 20_000 + 1_000 * usize::from(by);
                let is_whole = (its_length..its_length + 15).contains(&read.len());
                assert!(is_whole, "{} bytes of {by}", read.len());
            }
        }
        if round % 5 == 4 {
            cache.trim_blocking();
        }
    }
}

/// The library that keeps the answers for the engine's client, used by three programs with two
/// displays each at the same time.
#[test]
fn several_programs_and_displays_can_share_a_folder() {
    let displays = |at: &Path, who: u8| {
        thread::scope(|scope| {
            let display = scope.spawn(|| uses(at, who));
            uses(at, who + 1);
            display.join().expect("the other display is content");
        });
    };
    if let Some(shared) = std::env::var_os(SHARED) {
        let who = std::env::var("OPEN_TILES_WHO").expect("a number");
        let shared = Path::new(&shared);
        displays(&shared.join("tiles"), who.parse().expect("a number"));
        fs::write(shared.join(who), "was here").expect("a file");
        return;
    }
    let folder = tempfile::tempdir().expect("a folder");
    let at = &folder.path().join("tiles");
    let this = std::env::current_exe().expect("this program");
    let (_, module) = module_path!()
        .split_once("::")
        .expect("a module of a crate");
    let name = format!("{module}::several_programs_and_displays_can_share_a_folder");
    let others = ["3", "5"].map(|who| {
        let mut other = std::process::Command::new(&this);
        other.args(["--exact", &name]);
        other.env(SHARED, folder.path()).env("OPEN_TILES_WHO", who);
        (who, other.spawn().expect("another program"))
    });
    displays(at, 1);
    for (who, mut other) in others {
        let ended = other.wait().expect("it ends");
        assert!(ended.success(), "program {who}");
        assert!(
            folder.path().join(who).exists(),
            "program {who} did nothing"
        );
    }
    // Whatever they did to each other, the folder still takes answers and gives them back.
    (0..12).for_each(|n| keep(at, n));
    let whole =
        |n: &u8| cacache::read_sync(at, format!("tile {n}")).is_ok_and(|a| a == vec![*n; 10_000]);
    assert_eq!((0..12).filter(whole).count(), 12);
}
