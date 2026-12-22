//! Local Timeline: a self-contained file index (no Baloo dependency),
//! activity grouping, day cloud and month scale models.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use r11_config::paths;
use serde::{Deserialize, Serialize};

pub const MAX_ACTIVITIES_PER_DAY: usize = 500;
pub const CLOUD_MAX_IMAGES: usize = 4;
pub const CLOUD_MAX_VIDEOS: usize = 2;
pub const CLOUD_MAX_DOCUMENTS: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityKind {
    Image,
    Video,
    Document,
}

impl ActivityKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ActivityKind::Image => "Image",
            ActivityKind::Video => "Video",
            ActivityKind::Document => "Document",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activity {
    pub path: PathBuf,
    pub kind: ActivityKind,
    pub modified_secs: u64,
    pub mime: String,
    /// Reference behavior: 100x100 for images, 0x0 otherwise (unknown size
    /// until a preview is available).
    pub width: u32,
    pub height: u32,
    pub size: u64,
}

impl Activity {
    pub fn url(&self) -> String {
        r11_core::file_url_from_path(&self.path.to_string_lossy())
    }
}

/// Classify a file by extension. Returns `(kind, mime)`.
pub fn classify_path(path: &Path) -> Option<(ActivityKind, &'static str)> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let res = match ext.as_str() {
        "jpg" | "jpeg" => (ActivityKind::Image, "image/jpeg"),
        "png" => (ActivityKind::Image, "image/png"),
        "gif" => (ActivityKind::Image, "image/gif"),
        "bmp" => (ActivityKind::Image, "image/bmp"),
        "webp" => (ActivityKind::Image, "image/webp"),
        "svg" => (ActivityKind::Image, "image/svg+xml"),
        "tif" | "tiff" => (ActivityKind::Image, "image/tiff"),
        "ico" => (ActivityKind::Image, "image/x-icon"),
        "mp4" | "m4v" => (ActivityKind::Video, "video/mp4"),
        "mkv" => (ActivityKind::Video, "video/x-matroska"),
        "avi" => (ActivityKind::Video, "video/x-msvideo"),
        "mov" => (ActivityKind::Video, "video/quicktime"),
        "webm" => (ActivityKind::Video, "video/webm"),
        "flv" => (ActivityKind::Video, "video/x-flv"),
        "wmv" => (ActivityKind::Video, "video/x-ms-wmv"),
        "3gp" => (ActivityKind::Video, "video/3gpp"),
        "ogv" => (ActivityKind::Video, "video/ogg"),
        "pdf" => (ActivityKind::Document, "application/pdf"),
        "odt" => (
            ActivityKind::Document,
            "application/vnd.oasis.opendocument.text",
        ),
        "ods" => (
            ActivityKind::Document,
            "application/vnd.oasis.opendocument.spreadsheet",
        ),
        "odp" => (
            ActivityKind::Document,
            "application/vnd.oasis.opendocument.presentation",
        ),
        "doc" => (ActivityKind::Document, "application/msword"),
        "docx" => (
            ActivityKind::Document,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        "xls" => (ActivityKind::Document, "application/vnd.ms-excel"),
        "xlsx" => (
            ActivityKind::Document,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
        "ppt" => (ActivityKind::Document, "application/vnd.ms-powerpoint"),
        "pptx" => (
            ActivityKind::Document,
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        ),
        "txt" => (ActivityKind::Document, "text/plain"),
        "md" => (ActivityKind::Document, "text/markdown"),
        "rtf" => (ActivityKind::Document, "application/rtf"),
        "csv" => (ActivityKind::Document, "text/csv"),
        "epub" => (ActivityKind::Document, "application/epub+zip"),
        _ => return None,
    };
    Some(res)
}

/// Convert a `SystemTime` to a civil date `(year, month, day)`.
pub fn civil_date(time: SystemTime) -> (i32, u32, u32) {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}

pub fn date_string(date: (i32, u32, u32)) -> String {
    format!("{:04}-{:02}-{:02}", date.0, date.1, date.2)
}

fn mtime(meta: &fs::Metadata) -> SystemTime {
    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)
}

/// Scan directories for supported files modified not later than `now`.
pub fn index_directories(dirs: &[PathBuf], max_depth: u32, max_per_day: usize) -> Vec<Activity> {
    let now = SystemTime::now();
    let mut activities = Vec::new();
    for dir in dirs {
        if dir.is_dir() {
            walk(dir, 0, max_depth, now, &mut activities);
        }
    }
    activities.sort_by(|a, b| {
        b.modified_secs
            .cmp(&a.modified_secs)
            .then_with(|| a.path.cmp(&b.path))
    });

    let limit = max_per_day.min(MAX_ACTIVITIES_PER_DAY);
    let mut per_day: BTreeMap<(i32, u32, u32), usize> = BTreeMap::new();
    let mut out = Vec::new();
    for act in activities {
        let date = civil_date(UNIX_EPOCH + std::time::Duration::from_secs(act.modified_secs));
        let count = per_day.entry(date).or_insert(0);
        if *count >= limit {
            continue;
        }
        *count += 1;
        out.push(act);
    }
    out
}

fn walk(dir: &Path, depth: u32, max_depth: u32, now: SystemTime, out: &mut Vec<Activity>) {
    if depth > max_depth {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if ft.is_dir() {
            walk(&path, depth + 1, max_depth, now, out);
        } else if ft.is_file() {
            let Some((kind, mime)) = classify_path(&path) else {
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let modified = mtime(&meta);
            if modified > now {
                continue;
            }
            let modified_secs = modified
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let (width, height) = match kind {
                ActivityKind::Image => (100, 100),
                _ => (0, 0),
            };
            out.push(Activity {
                path,
                kind,
                modified_secs,
                mime: mime.to_string(),
                width,
                height,
                size: meta.len(),
            });
        }
    }
}

/// Default index directories: configured dirs, or XDG media dirs when empty.
pub fn default_index_dirs(configured: &[PathBuf]) -> Vec<PathBuf> {
    if !configured.is_empty() {
        return configured.to_vec();
    }
    let home = paths::home_dir();
    ["Documents", "Pictures", "Videos", "Downloads"]
        .iter()
        .map(|d| home.join(d))
        .filter(|p| p.is_dir())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayGroup {
    pub date: (i32, u32, u32),
    pub activities: Vec<Activity>,
}

impl DayGroup {
    pub fn date_string(&self) -> String {
        date_string(self.date)
    }
}

/// Group activities by day (newest first), enforcing the per-day limit.
pub fn build_days(activities: &[Activity], max_per_day: usize) -> Vec<DayGroup> {
    let limit = max_per_day.min(MAX_ACTIVITIES_PER_DAY);
    let mut map: BTreeMap<(i32, u32, u32), Vec<Activity>> = BTreeMap::new();
    for act in activities {
        let date = civil_date(UNIX_EPOCH + std::time::Duration::from_secs(act.modified_secs));
        let vec = map.entry(date).or_default();
        if vec.len() < limit {
            vec.push(act.clone());
        }
    }
    let mut days: Vec<DayGroup> = map
        .into_iter()
        .map(|(date, mut activities)| {
            activities.sort_by(|a, b| {
                b.modified_secs
                    .cmp(&a.modified_secs)
                    .then_with(|| a.path.cmp(&b.path))
            });
            DayGroup { date, activities }
        })
        .collect();
    days.sort_by_key(|d| std::cmp::Reverse(d.date));
    days
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cloud {
    pub images: Vec<Activity>,
    pub videos: Vec<Activity>,
    pub documents: Vec<Activity>,
}

/// Day cloud rules: at most 4 images, 2 videos and 1 document. Images are
/// ordered by size descending (proxy for area until image dimensions are
/// decoded), then by modification date.
pub fn cloud_for_day(day: &DayGroup) -> Cloud {
    let mut images: Vec<Activity> = day
        .activities
        .iter()
        .filter(|a| a.kind == ActivityKind::Image)
        .cloned()
        .collect();
    images.sort_by(|a, b| {
        b.size
            .cmp(&a.size)
            .then_with(|| b.modified_secs.cmp(&a.modified_secs))
            .then_with(|| a.path.cmp(&b.path))
    });
    images.truncate(CLOUD_MAX_IMAGES);
    let videos: Vec<Activity> = day
        .activities
        .iter()
        .filter(|a| a.kind == ActivityKind::Video)
        .take(CLOUD_MAX_VIDEOS)
        .cloned()
        .collect();
    let documents: Vec<Activity> = day
        .activities
        .iter()
        .filter(|a| a.kind == ActivityKind::Document)
        .take(CLOUD_MAX_DOCUMENTS)
        .cloned()
        .collect();
    Cloud {
        images,
        videos,
        documents,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthEntry {
    pub year: i32,
    pub month: u32,
    pub kinds: Vec<ActivityKind>,
}

/// Build the month scale (newest month first), accumulating the kinds that
/// occur in each month.
pub fn build_time_scale(activities: &[Activity]) -> Vec<MonthEntry> {
    let mut map: BTreeMap<(i32, u32), Vec<ActivityKind>> = BTreeMap::new();
    for act in activities {
        let (y, m, _) = civil_date(UNIX_EPOCH + std::time::Duration::from_secs(act.modified_secs));
        let kinds = map.entry((y, m)).or_default();
        if !kinds.contains(&act.kind) {
            kinds.push(act.kind);
        }
    }
    let mut out: Vec<MonthEntry> = map
        .into_iter()
        .map(|((year, month), mut kinds)| {
            kinds.sort();
            MonthEntry { year, month, kinds }
        })
        .collect();
    out.sort_by_key(|m| std::cmp::Reverse((m.year, m.month)));
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineFilter {
    Local,
    Images,
    Video,
    Documents,
}

impl TimelineFilter {
    pub fn matches(self, kind: ActivityKind) -> bool {
        match self {
            TimelineFilter::Local => true,
            TimelineFilter::Images => kind == ActivityKind::Image,
            TimelineFilter::Video => kind == ActivityKind::Video,
            TimelineFilter::Documents => kind == ActivityKind::Document,
        }
    }
}

/// Filter activities preserving order.
pub fn filter_activities(activities: &[Activity], filter: TimelineFilter) -> Vec<Activity> {
    activities
        .iter()
        .filter(|a| filter.matches(a.kind))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::time::Duration;

    fn fixed_time(secs: u64) -> SystemTime {
        // A fixed timestamp in the past so the "modified <= now" filter keeps it.
        UNIX_EPOCH + Duration::from_secs(1_700_000_000 + secs)
    }

    fn touch(path: &Path, bytes: usize, time: SystemTime) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, vec![b'x'; bytes]).unwrap();
        let f = File::options().write(true).open(path).unwrap();
        f.set_times(fs::FileTimes::new().set_modified(time))
            .unwrap();
    }

    #[test]
    fn civil_date_epoch_and_known_date() {
        assert_eq!(civil_date(UNIX_EPOCH), (1970, 1, 1));
        // 2026-12-19
        assert_eq!(
            civil_date(UNIX_EPOCH + Duration::from_secs(1_797_638_400)),
            (2026, 12, 19)
        );
    }

    #[test]
    fn classify_supported_extensions() {
        assert_eq!(
            classify_path(Path::new("a.JPG")),
            Some((ActivityKind::Image, "image/jpeg"))
        );
        assert_eq!(
            classify_path(Path::new("b.mp4")),
            Some((ActivityKind::Video, "video/mp4"))
        );
        assert_eq!(
            classify_path(Path::new("c.pdf")),
            Some((ActivityKind::Document, "application/pdf"))
        );
        assert_eq!(classify_path(Path::new("d.bin")), None);
    }

    #[test]
    fn index_filters_hidden_depth_and_future() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let t1 = fixed_time(10);
        touch(&root.join("a.jpg"), 10, t1);
        touch(&root.join("b.pdf"), 20, t1);
        touch(&root.join("c.mp4"), 30, t1);
        touch(&root.join(".hidden.jpg"), 10, t1);
        touch(&root.join("sub/d.png"), 40, t1);
        touch(&root.join("sub/deep/e.txt"), 10, t1);
        touch(
            &root.join("future.jpg"),
            10,
            SystemTime::now() + Duration::from_secs(3600),
        );
        let acts = index_directories(&[root.to_path_buf()], 1, 500);
        let names: Vec<String> = acts
            .iter()
            .map(|a| {
                a.path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert!(names.contains(&"a.jpg".to_string()));
        assert!(names.contains(&"sub/d.png".to_string()));
        assert!(!names.contains(&".hidden.jpg".to_string()));
        assert!(!names.contains(&"sub/deep/e.txt".to_string()));
        assert!(!names.contains(&"future.jpg".to_string()));
        let img = acts.iter().find(|a| a.path.ends_with("a.jpg")).unwrap();
        assert_eq!((img.width, img.height), (100, 100));
        let doc = acts.iter().find(|a| a.path.ends_with("b.pdf")).unwrap();
        assert_eq!((doc.width, doc.height), (0, 0));
    }

    #[test]
    fn days_cloud_and_timescale() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // Two days in different months.
        let day1 = 53_000_000u64; // arbitrary; compute date via civil_date
        let acts = vec![
            Activity {
                path: root.join("i1.jpg"),
                kind: ActivityKind::Image,
                modified_secs: day1,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 10,
            },
            Activity {
                path: root.join("i2.jpg"),
                kind: ActivityKind::Image,
                modified_secs: day1 + 1,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 50,
            },
            Activity {
                path: root.join("i3.jpg"),
                kind: ActivityKind::Image,
                modified_secs: day1 + 2,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 30,
            },
            Activity {
                path: root.join("i4.jpg"),
                kind: ActivityKind::Image,
                modified_secs: day1 + 3,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 40,
            },
            Activity {
                path: root.join("i5.jpg"),
                kind: ActivityKind::Image,
                modified_secs: day1 + 4,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 20,
            },
            Activity {
                path: root.join("v1.mp4"),
                kind: ActivityKind::Video,
                modified_secs: day1 + 5,
                mime: "video/mp4".into(),
                width: 0,
                height: 0,
                size: 5,
            },
            Activity {
                path: root.join("v2.mp4"),
                kind: ActivityKind::Video,
                modified_secs: day1 + 6,
                mime: "video/mp4".into(),
                width: 0,
                height: 0,
                size: 5,
            },
            Activity {
                path: root.join("v3.mp4"),
                kind: ActivityKind::Video,
                modified_secs: day1 + 7,
                mime: "video/mp4".into(),
                width: 0,
                height: 0,
                size: 5,
            },
            Activity {
                path: root.join("d1.pdf"),
                kind: ActivityKind::Document,
                modified_secs: day1 + 8,
                mime: "application/pdf".into(),
                width: 0,
                height: 0,
                size: 5,
            },
            Activity {
                path: root.join("old.jpg"),
                kind: ActivityKind::Image,
                modified_secs: 1_000,
                mime: "image/jpeg".into(),
                width: 100,
                height: 100,
                size: 1,
            },
        ];
        let days = build_days(&acts, 500);
        assert_eq!(days.len(), 2);
        let day = days.iter().find(|d| d.activities.len() == 9).unwrap();
        let cloud = cloud_for_day(day);
        assert_eq!(cloud.images.len(), 4);
        assert_eq!(cloud.images[0].path, root.join("i2.jpg"));
        assert_eq!(cloud.images[1].path, root.join("i4.jpg"));
        assert_eq!(cloud.videos.len(), 2);
        assert_eq!(cloud.documents.len(), 1);
        let scale = build_time_scale(&acts);
        assert_eq!(scale.len(), 2);
        let filtered = filter_activities(&acts, TimelineFilter::Images);
        assert_eq!(filtered.len(), 6);
    }
}
