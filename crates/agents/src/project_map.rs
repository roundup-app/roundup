//! PM1b: what each folder of the Project says about itself, read from files git tracks.

use std::collections::{BTreeSet, HashSet};
use std::io::Read;
use std::path::Path;

use contracts::project::{MapDirectory, MapFile, ProjectMap};

/// The most of a file any source reads: a description is in its first lines.
const HEAD: u64 = 8192;

pub(crate) fn build(project: &Path, tracked: Vec<(String, u64)>) -> ProjectMap {
    let paths: HashSet<&str> = tracked.iter().map(|(path, _)| path.as_str()).collect();
    let mut directories: BTreeSet<&str> = BTreeSet::from([""]);
    for (path, _) in &tracked {
        let mut folder = path.as_str();
        while let Some((parent, _)) = folder.rsplit_once('/') {
            directories.insert(parent);
            folder = parent;
        }
    }
    let directories = directories
        .into_iter()
        .map(|folder| MapDirectory {
            path: folder.to_owned(),
            description: describe(project, &paths, folder),
        })
        .collect();
    let files = tracked
        .into_iter()
        .map(|(path, lines)| MapFile { path, lines })
        .collect();
    ProjectMap { files, directories }
}

fn describe(project: &Path, tracked: &HashSet<&str>, folder: &str) -> Option<String> {
    let join = |name: &str| {
        if folder.is_empty() {
            name.to_owned()
        } else {
            format!("{folder}/{name}")
        }
    };
    let read = |name: &str| {
        let path = join(name);
        tracked
            .contains(path.as_str())
            .then(|| head(&project.join(path)))?
    };
    if let Some(text) = read("README.md")
        && let Some(line) = readme_line(&text)
    {
        return Some(sentence(&line));
    }
    let beside = (!folder.is_empty())
        .then(|| format!("{folder}.rs"))
        .filter(|path| tracked.contains(path.as_str()))
        .and_then(|path| head(&project.join(path)));
    let modules = ["mod.rs", "lib.rs", "main.rs"].map(&read);
    for text in modules.into_iter().chain([beside]).flatten() {
        let found = text
            .lines()
            .filter_map(|line| line.trim_start().strip_prefix("//!"))
            .map(str::trim)
            .find(|line| usable(line));
        if let Some(line) = found {
            return Some(sentence(line));
        }
    }
    let manifest = read("Cargo.toml")
        .and_then(|text| cargo_description(&text))
        .or_else(|| read("package.json").and_then(|text| package_description(&text)));
    if let Some(text) = manifest.filter(|text| usable(text)) {
        return Some(sentence(&text));
    }
    read("index.ts")
        .and_then(|text| opening_comment(&text))
        .map(|line| sentence(&line))
}

fn head(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(HEAD)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// A line that says something: not empty, and not one that only names an owner.
fn usable(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty() && !line.to_ascii_lowercase().starts_with("owner:")
}

/// The line up to its first `. ` or its end, without the closing full stop.
fn sentence(line: &str) -> String {
    let line = line.trim();
    let cut = line.split_once(". ").map_or(line, |(first, _)| first);
    cut.trim_end_matches('.').trim().to_owned()
}

fn readme_line(text: &str) -> Option<String> {
    let mut lines = text.lines();
    let mut front = text.starts_with("---");
    if front {
        lines.next();
    }
    let mut in_comment = false;
    lines.map(str::trim).find_map(|line| {
        if front {
            front = line != "---";
            return None;
        }
        if in_comment {
            in_comment = !line.contains("-->");
            return None;
        }
        in_comment = line.starts_with("<!--") && !line.contains("-->");
        let skip = line.is_empty()
            || line.starts_with('#')
            || line.starts_with('<')
            || only_links(line)
            || !usable(line);
        (!skip).then(|| line.to_owned())
    })
}

/// Whether `line` is only images, links or a bare address: `[![badge](a)](b) [text](c)`.
fn only_links(line: &str) -> bool {
    if (line.starts_with("http://") || line.starts_with("https://")) && !line.contains(' ') {
        return true;
    }
    let mut rest = line;
    while !rest.is_empty() {
        let Some(open) = rest.strip_prefix('!').unwrap_or(rest).strip_prefix('[') else {
            return false;
        };
        let mut depth = 1;
        let mut end = None;
        for (at, ch) in open.char_indices() {
            match ch {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                end = Some(at);
                break;
            }
        }
        let Some(after) = end.and_then(|at| open.get(at + 1..)) else {
            return false;
        };
        let Some(target) = after.strip_prefix('(') else {
            return false;
        };
        let Some((_, next)) = target.split_once(')') else {
            return false;
        };
        rest = next.trim_start();
    }
    true
}

/// `description = "…"` in the `[package]` table.
fn cargo_description(text: &str) -> Option<String> {
    let mut in_package = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && let Some(value) = line.strip_prefix("description") {
            let value = value.trim_start().strip_prefix('=')?.trim();
            return serde_json::from_str::<String>(value)
                .ok()
                .or_else(|| Some(value.trim_matches('\'').to_owned()));
        }
    }
    None
}

fn package_description(text: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(text).ok()?;
    json.get("description")?.as_str().map(str::to_owned)
}

/// The first usable line of the comment that opens a file: `//` lines or one `/* */` block.
fn opening_comment(text: &str) -> Option<String> {
    let text = text.trim_start();
    if text.starts_with("//") {
        text.lines()
            .map(str::trim)
            .take_while(|line| line.starts_with("//"))
            .map(|line| line.trim_start_matches('/').trim())
            .find(|line| usable(line))
            .map(str::to_owned)
    } else if let Some(block) = text.strip_prefix("/*") {
        let block = block.split_once("*/").map_or(block, |(inside, _)| inside);
        block
            .lines()
            .map(|line| line.trim().trim_start_matches('*').trim())
            .find(|line| usable(line) && !line.starts_with('@'))
            .map(str::to_owned)
    } else {
        None
    }
}
