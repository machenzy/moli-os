//! Shyrka : les photos du diaporama d'un affichage (`slideshow.source:
//! "moli"`), servies par Moli depuis un dossier monté en lecture seule
//! (`/photos` dans le conteneur, ou `MOLI_AFFICHAGE_PHOTOS`).
//!
//! - `GET /api/affichage/photos.json` : `{ "photos": ["photos/<id>.jpg", …] }`,
//!   la liste relue toutes les dix minutes ;
//! - `GET /api/affichage/photos/<id>.jpg` : la photo tournée selon son EXIF et
//!   réduite à 1920 × 1080 au plus, en JPEG, gardée dans
//!   `<données>/cache/affichage/` pour les fois suivantes.
//!
//! Pour la maison seulement (pas un invité). Une photo à la fois est
//! réduite, pour ne pas prendre la mémoire d'une petite machine. L'id d'une
//! photo est une empreinte de son chemin : aucun chemin ne sort, et on ne
//! peut demander que ce que la liste a donné.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::extract::Path as UrlPath;
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use serde_json::json;
use tokio::sync::Semaphore;

use crate::caller::Caller;

const DEFAULT_DIR: &str = "/photos";
const RESCAN: Duration = Duration::from_secs(600);
const MAX_PHOTOS: usize = 50_000;
const MAX_DEPTH: usize = 8;
const MAX_WIDTH: u32 = 1920;
const MAX_HEIGHT: u32 = 1080;
const QUALITY: u8 = 82;
/// A photo larger than this (bytes) is not decoded: a scan, a panorama.
const MAX_FILE: u64 = 40 * 1024 * 1024;
/// Nor one of more pixels than this: decoding takes three bytes a pixel (more
/// for a progressive JPEG), in the container's memory limit.
const MAX_PIXELS: u64 = 52_000_000;
/// Reduced copies kept (about half a gigabyte): beyond, the oldest go, so a
/// large collection cannot fill the disk.
const MAX_KEPT: usize = 1500;
const EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

/// The photos folder, its list and the reduced copies.
#[derive(Clone)]
pub(crate) struct Photos(Arc<Inner>);

struct Inner {
    root: Option<PathBuf>,
    cache: Option<PathBuf>,
    list: Mutex<Option<(Instant, Listing)>>,
    one_at_a_time: Semaphore,
}

#[derive(Clone, Default)]
struct Listing {
    order: Vec<String>,
    paths: HashMap<String, PathBuf>,
}

impl Photos {
    /// The folder from `MOLI_AFFICHAGE_PHOTOS`, else `/photos` when it exists.
    pub(crate) fn open(data_dir: Option<&Path>) -> Self {
        let root = std::env::var_os("MOLI_AFFICHAGE_PHOTOS")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(DEFAULT_DIR)))
            .filter(|dir| dir.is_dir());
        Self::with(root, data_dir.map(|d| d.join("cache").join("affichage")))
    }

    fn with(root: Option<PathBuf>, cache: Option<PathBuf>) -> Self {
        Self(Arc::new(Inner {
            root,
            cache,
            list: Mutex::new(None),
            one_at_a_time: Semaphore::new(1),
        }))
    }

    /// The list, read again after ten minutes (photos added or removed).
    async fn listing(&self) -> Listing {
        {
            let held = lock(&self.0.list);
            if let Some((at, listing)) = held.as_ref()
                && at.elapsed() < RESCAN
            {
                return listing.clone();
            }
        }
        let Some(root) = self.0.root.clone() else {
            return Listing::default();
        };
        let listing = tokio::task::spawn_blocking(move || scan(&root))
            .await
            .unwrap_or_default();
        *lock(&self.0.list) = Some((Instant::now(), listing.clone()));
        listing
    }

    /// The reduced photo, from the cache or made now.
    async fn photo(&self, id: &str) -> Option<Vec<u8>> {
        let source = self.listing().await.paths.get(id)?.clone();
        let stamp = std::fs::metadata(&source)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let kept = self
            .0
            .cache
            .as_ref()
            .map(|dir| dir.join(format!("{id}-{stamp}.jpg")));
        if let Some(bytes) = kept.as_ref().and_then(|p| std::fs::read(p).ok()) {
            return Some(bytes);
        }
        let _turn = self.0.one_at_a_time.acquire().await.ok()?;
        let bytes = tokio::task::spawn_blocking(move || reduce(&source))
            .await
            .ok()
            .flatten()?;
        if let (Some(path), Some(dir)) = (kept, self.0.cache.as_ref()) {
            // A cache that cannot be written only costs the next reduction.
            let _ = std::fs::create_dir_all(dir).and_then(|()| write_atomically(&path, &bytes));
            prune(dir, MAX_KEPT);
        }
        Some(bytes)
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let tmp = path.with_extension(format!("tmp{nanos}"));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

/// Keeps the `keep` most recent copies.
fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut copies: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if copies.len() <= keep {
        return;
    }
    copies.sort();
    let extra = copies.len() - keep;
    for (_, path) in copies.into_iter().take(extra) {
        let _ = std::fs::remove_file(path);
    }
}

/// A photo's id: the start of the SHA-256 of its path under the folder.
fn id_of(relative: &Path) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, relative.to_string_lossy().as_bytes());
    digest.as_ref()[..12]
        .iter()
        .fold(String::with_capacity(24), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// Hidden folders, a NAS's thumbnails (`@eaDir`) and its bin (`#recycle`)
/// are not photos.
fn skipped(name: &str) -> bool {
    name.starts_with('.') || name.starts_with('@') || name.starts_with('#')
}

fn scan(root: &Path) -> Listing {
    let mut listing = Listing::default();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            if skipped(&name) {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                if depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            let photo = Path::new(&name)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
            if !kind.is_file() || !photo {
                continue;
            }
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let id = id_of(relative);
            if listing.paths.insert(id.clone(), path.clone()).is_none() {
                listing.order.push(id);
            }
            if listing.order.len() >= MAX_PHOTOS {
                return listing;
            }
        }
    }
    listing
}

/// Turned the right way (EXIF), at most 1920 × 1080, as JPEG. Reduced before it
/// is turned, and with `thumbnail` (whole numbers) rather than `resize` (a
/// floating-point copy): half the memory for a phone's photo.
fn reduce(source: &Path) -> Option<Vec<u8>> {
    use image::metadata::Orientation;
    use image::{DynamicImage, ImageDecoder, ImageReader};
    if std::fs::metadata(source).ok()?.len() > MAX_FILE {
        return None;
    }
    let mut decoder = ImageReader::open(source)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let (max_width, max_height) = match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => (MAX_HEIGHT, MAX_WIDTH),
        _ => (MAX_WIDTH, MAX_HEIGHT),
    };
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if width > max_width || height > max_height {
        picture = picture.thumbnail(max_width, max_height);
    }
    picture.apply_orientation(orientation);
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, QUALITY)
        .encode_image(&picture.to_rgb8())
        .ok()?;
    Some(bytes)
}

fn refused(caller: &Caller) -> Option<Response> {
    let guest = caller
        .person
        .as_ref()
        .is_some_and(crate::people::PersonRef::is_guest);
    (guest || !caller.is_household()).then(|| {
        (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": moli_i18n::tr!("serveur.acces.refuse") })),
        )
            .into_response()
    })
}

/// The two routes, with their folder.
pub(crate) fn routes(data_dir: Option<&Path>) -> axum::Router<moli_runtime::Hub> {
    axum::Router::new()
        .route("/api/affichage/photos.json", axum::routing::get(list))
        .route("/api/affichage/photos/{file}", axum::routing::get(photo))
        .layer(Extension(Photos::open(data_dir)))
}

/// `GET /api/affichage/photos.json`
pub(crate) async fn list(Extension(photos): Extension<Photos>, caller: Caller) -> Response {
    if let Some(no) = refused(&caller) {
        return no;
    }
    let listing = photos.listing().await;
    let names: Vec<String> = listing
        .order
        .iter()
        .map(|id| format!("photos/{id}.jpg"))
        .collect();
    (
        [(CACHE_CONTROL, "no-store")],
        Json(json!({ "photos": names })),
    )
        .into_response()
}

/// `GET /api/affichage/photos/{id}.jpg`
pub(crate) async fn photo(
    Extension(photos): Extension<Photos>,
    caller: Caller,
    UrlPath(file): UrlPath<String>,
) -> Response {
    if let Some(no) = refused(&caller) {
        return no;
    }
    let id = file.strip_suffix(".jpg").unwrap_or(&file);
    if id.len() != 24 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match photos.photo(id).await {
        Some(bytes) => (
            [
                (CONTENT_TYPE, "image/jpeg"),
                (CACHE_CONTROL, "private, max-age=86400"),
            ],
            bytes,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "moli-photos-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(dir.join("vacances/@eaDir")).unwrap();
        std::fs::create_dir_all(dir.join(".cache")).unwrap();
        dir
    }

    fn jpeg(path: &Path, width: u32, height: u32) {
        let picture = image::RgbImage::from_pixel(width, height, image::Rgb([200, 120, 40]));
        picture.save(path).unwrap();
    }

    #[test]
    fn the_list_keeps_photos_only() {
        let dir = folder();
        jpeg(&dir.join("a.jpg"), 8, 8);
        jpeg(&dir.join("vacances/b.JPEG"), 8, 8);
        jpeg(&dir.join("vacances/@eaDir/vignette.jpg"), 8, 8);
        jpeg(&dir.join(".cache/c.jpg"), 8, 8);
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        std::fs::write(dir.join("film.mp4"), "x").unwrap();
        let listing = scan(&dir);
        assert_eq!(listing.order.len(), 2);
        assert_eq!(listing.order[0], id_of(Path::new("a.jpg")));
        assert_eq!(listing.order[1], id_of(Path::new("vacances/b.JPEG")));
        assert_eq!(listing.order[0].len(), 24);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_photo_is_reduced_once_then_kept() {
        let dir = folder();
        jpeg(&dir.join("grande.jpg"), 3000, 2000);
        jpeg(&dir.join("petite.jpg"), 640, 480);
        let cache = dir.join("cache");
        let photos = Photos::with(Some(dir.clone()), Some(cache.clone()));
        let big = photos.photo(&id_of(Path::new("grande.jpg"))).await.unwrap();
        let read = image::load_from_memory(&big).unwrap();
        assert_eq!((read.width(), read.height()), (1620, 1080));
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);
        let small = photos.photo(&id_of(Path::new("petite.jpg"))).await.unwrap();
        let read = image::load_from_memory(&small).unwrap();
        assert_eq!((read.width(), read.height()), (640, 480));
        assert!(photos.photo("000000000000000000000000").await.is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_turned_photo_is_reduced_to_the_screen() {
        let dir = folder();
        let plain = dir.join("couchee.jpg");
        jpeg(&plain, 3000, 2000);
        // The same picture, with an EXIF orientation of 6 (a quarter turn).
        let bytes = std::fs::read(&plain).unwrap();
        let exif: &[u8] = &[
            0xff, 0xe1, 0, 34, b'E', b'x', b'i', b'f', 0, 0, b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1,
            0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0,
        ];
        let turned = dir.join("debout.jpg");
        std::fs::write(&turned, [&bytes[..2], exif, &bytes[2..]].concat()).unwrap();
        let read = image::load_from_memory(&reduce(&turned).unwrap()).unwrap();
        assert_eq!((read.width(), read.height()), (720, 1080));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_oldest_copies_go_first() {
        let dir = folder().join("vacances/@eaDir");
        for (name, age) in [("a", 30), ("b", 20), ("c", 10)] {
            let file = std::fs::File::create(dir.join(name)).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(age))
                .unwrap();
        }
        prune(&dir, 2);
        assert!(!dir.join("a").exists());
        assert!(dir.join("b").exists() && dir.join("c").exists());
        std::fs::remove_dir_all(dir.ancestors().nth(2).unwrap()).unwrap();
    }

    #[tokio::test]
    async fn no_folder_no_photo() {
        let photos = Photos::with(None, None);
        assert!(photos.listing().await.order.is_empty());
    }
}
