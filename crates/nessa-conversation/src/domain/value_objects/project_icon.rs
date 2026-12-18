pub const MAX_ICON_FILE_BYTES: u64 = 1024 * 1024;

pub const MAX_ICON_DEPTH: usize = 6;

pub const MAX_ICON_ENTRIES: usize = 20_000;

pub const MAX_ICON_TRIES: usize = 6;

pub const MAX_ICON_ROOTS: usize = 8;

pub const SKIPPED_ICON_FOLDERS: &[&str] = &[
    "node_modules",
    "target",
    ".git",
    "dist",
    "build",
    "out",
    "vendor",
    "Pods",
    ".next",
    ".nuxt",
    ".venv",
    "venv",
    "__pycache__",
    "coverage",
    "DerivedData",
    ".gradle",
    ".turbo",
    ".cache",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconCandidate {
    pub root: usize,
    pub relative: String,
    pub bytes: u64,
}

#[must_use]
pub fn looks_like_picture(name: &str) -> bool {
    extension(&name.to_ascii_lowercase()).is_some()
}

#[must_use]
pub fn walks_into(name: &str) -> bool {
    if SKIPPED_ICON_FOLDERS.contains(&name) {
        return false;
    }
    !name.starts_with('.') || name == ".github"
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Png,
    Svg,
    Ico,
    Jpeg,
    Webp,
}

fn extension(name: &str) -> Option<Kind> {
    let (_, ext) = name.rsplit_once('.')?;
    match ext {
        "png" => Some(Kind::Png),
        "svg" => Some(Kind::Svg),
        "ico" => Some(Kind::Ico),
        "jpg" | "jpeg" => Some(Kind::Jpeg),
        "webp" => Some(Kind::Webp),
        _ => None,
    }
}

const NEVER_UNDER: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "spec",
    "fixture",
    "fixtures",
    "example",
    "examples",
    "sample",
    "samples",
    "screenshots",
    "node_modules",
    "third_party",
    "third-party",
];

const NEAR_THE_TOP: &[&str] = &[
    "public",
    "static",
    "assets",
    "app",
    "src",
    "icons",
    "images",
    "img",
    ".github",
    "docs",
    "resources",
    "res",
];

fn pixels_named(stem: &str) -> Option<u32> {
    let (body, scale) = match stem.rsplit_once('@') {
        Some((body, tail)) => (body, tail.trim_end_matches('x').parse::<u32>().unwrap_or(1)),
        None => (stem, 1),
    };
    body.split(|char: char| !char.is_ascii_digit())
        .filter_map(|run| run.parse::<u32>().ok())
        .max()
        .map(|value| value.saturating_mul(scale))
}

fn size_fit(pixels: Option<u32>) -> i32 {
    match pixels {
        None => 0,
        Some(px) if px < 32 => -8,
        Some(px) if px < 128 => -2,
        Some(px) if px <= 512 => 4,
        Some(_) => 2,
    }
}

#[must_use]
pub fn rank(candidate: &IconCandidate) -> Option<i32> {
    if candidate.bytes == 0 || candidate.bytes > MAX_ICON_FILE_BYTES {
        return None;
    }
    let lower = candidate.relative.to_ascii_lowercase();
    let mut parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    let file = parts.pop()?;
    if parts.iter().any(|part| NEVER_UNDER.contains(part)) {
        return None;
    }
    let kind = extension(file)?;
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let folder = parts.join("/");
    let pixels = pixels_named(stem);
    let base = if folder.ends_with(".appiconset") {
        90 + size_fit(pixels)
    } else if folder.ends_with("src-tauri/icons") || (folder == "icons" && stem == "icon") {
        match stem {
            "icon" | "128x128@2x" => 96,
            "128x128" => 94,
            _ if stem.starts_with("square") || stem.starts_with("storelogo") => 60,
            _ => 84 + size_fit(pixels),
        }
    } else if stem == "ic_launcher" || stem == "ic_launcher_round" {
        if folder.contains("xxxhdpi") {
            86
        } else if folder.contains("mipmap") {
            80
        } else {
            70
        }
    } else if stem.starts_with("apple-touch-icon") {
        90
    } else if stem.starts_with("android-chrome") || stem.starts_with("pwa-") {
        88 + size_fit(pixels)
    } else if stem == "favicon" || stem.starts_with("favicon-") {
        match kind {
            Kind::Svg => 87,
            Kind::Png => 85 + size_fit(pixels),
            Kind::Ico => 72,
            Kind::Jpeg | Kind::Webp => 70,
        }
    } else if matches!(stem, "icon" | "app-icon" | "appicon" | "app_icon")
        || stem.starts_with("icon-")
    {
        84 + size_fit(pixels)
    } else if stem == "logo" || stem.starts_with("logo-") || stem.starts_with("logo_") {
        78 + size_fit(pixels)
    } else if stem.ends_with("-logo") || stem.ends_with("_logo") || stem.ends_with("-mark") {
        74
    } else {
        return None;
    };
    let near = parts
        .first()
        .is_some_and(|first| NEAR_THE_TOP.contains(first));
    let depth_cost = i32::try_from(parts.len())
        .unwrap_or(i32::MAX)
        .saturating_sub(1)
        .max(0);
    let dark = stem.contains("dark") || stem.contains("white") || stem.contains("mono");
    Some(base + i32::from(near) * 3 - depth_cost - i32::from(dark) * 3)
}

#[must_use]
pub fn choose(candidates: &[IconCandidate]) -> Option<&IconCandidate> {
    candidates
        .iter()
        .filter_map(|candidate| rank(candidate).map(|score| (score, candidate)))
        .max_by(|(left_score, left), (right_score, right)| {
            left_score
                .cmp(right_score)
                .then_with(|| right.root.cmp(&left.root))
                .then_with(|| right.relative.len().cmp(&left.relative.len()))
                .then_with(|| right.relative.cmp(&left.relative))
        })
        .map(|(_, candidate)| candidate)
}

pub fn find<R, T>(
    roots: &[R],
    mut list: impl FnMut(usize, &R) -> Vec<IconCandidate>,
    mut read: impl FnMut(&R, &str) -> Option<Vec<u8>>,
    fit: impl Fn(Vec<u8>) -> Option<T>,
) -> Option<T> {
    let mut ranked: Vec<IconCandidate> = roots
        .iter()
        .enumerate()
        .take(MAX_ICON_ROOTS)
        .flat_map(|(index, root)| list(index, root))
        .filter(|candidate| rank(candidate).is_some())
        .collect();
    for _ in 0..MAX_ICON_TRIES {
        let best = choose(&ranked)?.clone();
        let root = roots.get(best.root)?;
        if let Some(fitted) = read(root, &best.relative).and_then(&fit) {
            return Some(fitted);
        }
        ranked.retain(|candidate| candidate != &best);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_at_most_the_tries_and_lists_at_most_the_roots() {
        let roots: Vec<usize> = (0..MAX_ICON_ROOTS + 3).collect();
        let mut listed = Vec::new();
        let mut reads = 0usize;
        let found: Option<()> = find(
            &roots,
            |index, _| {
                listed.push(index);
                (0..4)
                    .map(|n| IconCandidate {
                        root: index,
                        relative: format!("icon-{n}.png"),
                        bytes: 2_000,
                    })
                    .collect()
            },
            |_, _| {
                reads += 1;
                Some(vec![0])
            },
            |_| None,
        );
        assert_eq!(found, None);
        assert_eq!(listed, (0..MAX_ICON_ROOTS).collect::<Vec<_>>());
        assert_eq!(reads, MAX_ICON_TRIES);
    }

    #[test]
    fn falls_back_to_the_next_candidate_when_one_does_not_fit() {
        let roots = [()];
        let picked = find(
            &roots,
            |_, _| {
                ["public/favicon.svg", "assets/logo.png"]
                    .iter()
                    .map(|relative| IconCandidate {
                        root: 0,
                        relative: (*relative).to_owned(),
                        bytes: 2_000,
                    })
                    .collect()
            },
            |_, relative| Some(relative.as_bytes().to_vec()),
            |bytes| (bytes != b"public/favicon.svg").then_some(bytes),
        );
        assert_eq!(picked.as_deref(), Some(&b"assets/logo.png"[..]));
    }

    fn at(relative: &str) -> IconCandidate {
        IconCandidate {
            root: 0,
            relative: relative.to_owned(),
            bytes: 2_000,
        }
    }

    fn chosen(names: &[&str]) -> Option<String> {
        let found: Vec<IconCandidate> = names.iter().map(|name| at(name)).collect();
        choose(&found).map(|candidate| candidate.relative.clone())
    }

    #[test]
    fn an_app_icon_wins_over_a_favicon_and_a_logo() {
        assert_eq!(
            chosen(&[
                "public/favicon.ico",
                "docs/logo.png",
                "src-tauri/icons/icon.png"
            ])
            .as_deref(),
            Some("src-tauri/icons/icon.png")
        );
    }

    #[test]
    fn an_svg_favicon_wins_over_an_ico() {
        assert_eq!(
            chosen(&["public/favicon.ico", "public/favicon.svg"]).as_deref(),
            Some("public/favicon.svg")
        );
    }

    #[test]
    fn the_xcode_set_prefers_a_large_picture() {
        let set = "ios/App/Assets.xcassets/AppIcon.appiconset";
        assert_eq!(
            chosen(&[
                &format!("{set}/Icon-20@2x.png"),
                &format!("{set}/Icon-1024.png"),
                &format!("{set}/Icon-60@3x.png"),
            ])
            .as_deref(),
            Some(format!("{set}/Icon-60@3x.png").as_str())
        );
    }

    #[test]
    fn pictures_under_tests_examples_or_dependencies_are_never_icons() {
        assert_eq!(
            chosen(&["tests/fixtures/logo.png", "examples/app/favicon.svg"]),
            None
        );
        assert_eq!(chosen(&["third_party/lib/icon.png"]), None);
    }

    #[test]
    fn a_file_merely_named_like_a_picture_is_not_an_icon() {
        assert_eq!(chosen(&["public/hero.png", "docs/screenshot.png"]), None);
    }

    #[test]
    fn empty_or_huge_files_are_not_read() {
        let mut huge = at("public/favicon.svg");
        huge.bytes = MAX_ICON_FILE_BYTES + 1;
        let mut empty = at("public/icon.png");
        empty.bytes = 0;
        assert_eq!(choose(&[huge, empty]), None);
    }

    #[test]
    fn the_folder_wins_a_tie_with_a_resource() {
        let mut resource = at("public/favicon.svg");
        resource.root = 1;
        let folder = at("public/favicon.svg");
        assert_eq!(choose(&[resource, folder.clone()]), Some(&folder));
    }

    #[test]
    fn hidden_and_dependency_folders_are_not_walked() {
        assert!(!walks_into("node_modules"));
        assert!(!walks_into(".vscode"));
        assert!(walks_into(".github"));
        assert!(walks_into("public"));
        assert!(looks_like_picture("Icon.PNG"));
        assert!(!looks_like_picture("icon.psd"));
    }

    #[test]
    fn the_choice_is_the_same_whatever_order_the_names_come_in() {
        let names = [
            "public/favicon.ico",
            "public/favicon.svg",
            "assets/logo.png",
            "src-tauri/icons/128x128.png",
            "src-tauri/icons/icon.png",
            "app/icon.png",
            "public/apple-touch-icon.png",
        ];
        let base: Vec<IconCandidate> = names.iter().map(|name| at(name)).collect();
        let expected = choose(&base).cloned();
        let mut order: Vec<usize> = (0..base.len()).collect();
        loop {
            let shuffled: Vec<IconCandidate> = order.iter().map(|&at| base[at].clone()).collect();
            assert_eq!(choose(&shuffled).cloned(), expected);
            let Some(i) = (0..order.len() - 1)
                .rev()
                .find(|&i| order[i] < order[i + 1])
            else {
                break;
            };
            let j = (i + 1..order.len())
                .rev()
                .find(|&j| order[i] < order[j])
                .unwrap_or(i);
            order.swap(i, j);
            order[i + 1..].reverse();
        }
    }
}
