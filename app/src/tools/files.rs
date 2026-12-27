//! Files: what the user added to a tool, turned into the files a run would process, one group for each folder and one for
//! files added by themselves.

// ── Imports ───────────────────────────────
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use prepkit_core::audio;
use prepkit_core::pixel_fix::{self, PixelFixOptions};

use super::Tool;

// ── Types ─────────────────────────────────
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: Arc<Path>,
    pub name: String,
    /// The folder inside the group's own one; empty for a file right in it.
    pub inside: String,
}

/// An added folder with its files, or the files added by themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The folder; none for the files added by themselves.
    pub root: Option<PathBuf>,
    pub name: String,
    pub files: Vec<File>,
}

// ── Public API ────────────────────────────
/// The last part of a path, for people to read.
pub fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// Reads the disk for the files that `inputs` point to, as a run of `tool` would take them.
pub fn list(tool: Tool, inputs: &[PathBuf], options: &PixelFixOptions) -> Vec<Group> {
    let found = match tool {
        Tool::PixelFix => pixel_fix::discover(inputs, options),
        Tool::AudioConvert => audio::discover(inputs),
    };
    let folders: Vec<&PathBuf> = inputs.iter().filter(|input| input.is_dir()).collect();
    group(&folders, inputs, found)
}

/// Puts each of `found` under the first added folder it's in. Folders without any stay, so the user sees they're empty.
fn group(folders: &[&PathBuf], inputs: &[PathBuf], found: Vec<PathBuf>) -> Vec<Group> {
    let alone: HashSet<&Path> = inputs.iter().map(PathBuf::as_path).collect();
    let mut groups: Vec<Group> = folders
        .iter()
        .map(|root| Group { root: Some(root.to_path_buf()), name: name_of(root), files: Vec::new() })
        .collect();
    let mut loose = Group { root: None, name: "Files".into(), files: Vec::new() };
    for path in &found {
        let name = name_of(path);
        let home = (!alone.contains(path.as_path())).then(|| folders.iter().position(|root| path.starts_with(root)));
        match home.flatten() {
            Some(at) => {
                let inside = path.strip_prefix(folders[at]).ok().and_then(Path::parent);
                let inside = inside.map(|inside| inside.to_string_lossy().into_owned()).unwrap_or_default();
                groups[at].files.push(File { path: path.as_path().into(), name, inside });
            }
            None => loose.files.push(File { path: path.as_path().into(), name, inside: String::new() }),
        }
    }
    if !loose.files.is_empty() {
        groups.push(loose);
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn grouped(folders: &[&str], inputs: &[&str], found: &[&str]) -> Vec<(String, Vec<String>)> {
        let folders = paths(folders);
        let groups = group(&folders.iter().collect::<Vec<_>>(), &paths(inputs), paths(found));
        groups.into_iter().map(|g| (g.name, g.files.into_iter().map(|f| f.name).collect())).collect()
    }

    #[test]
    fn a_group_for_each_folder_and_one_for_files_added_by_themselves() {
        let found = ["D:/other/logo.png", "D:/ui/coin.png", "D:/ui/icons/gem.png"];
        let groups = grouped(&["D:/ui"], &["D:/ui", "D:/other/logo.png"], &found);
        assert_eq!(groups[0], ("ui".into(), vec!["coin.png".into(), "gem.png".into()]));
        assert_eq!(groups[1], ("Files".into(), vec!["logo.png".into()]));
    }

    #[test]
    fn an_empty_folder_stays_and_a_file_in_two_folders_is_in_the_first() {
        let folders = ["D:/ui", "D:/ui/icons", "D:/empty"];
        let groups = grouped(&folders, &folders, &["D:/ui/icons/gem.png"]);
        assert_eq!(groups.iter().map(|(_, files)| files.len()).collect::<Vec<_>>(), [1, 0, 0]);
    }

    #[test]
    fn a_files_folder_inside_its_group_is_known() {
        let root = PathBuf::from("D:/ui");
        let groups = group(&[&root], std::slice::from_ref(&root), paths(&["D:/ui/a/b/gem.png", "D:/ui/coin.png"]));
        let inside: Vec<_> = groups[0].files.iter().map(|file| file.inside.replace('\\', "/")).collect();
        assert_eq!(inside, ["a/b", ""]);
    }

    #[test]
    fn listing_reads_only_what_the_tool_takes() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["a.png", "b.wav", "c.txt"] {
            std::fs::write(folder.path().join(name), b"").unwrap();
        }
        let inputs = [folder.path().to_path_buf()];
        for (tool, name) in [(Tool::PixelFix, "a.png"), (Tool::AudioConvert, "b.wav")] {
            let groups = list(tool, &inputs, &PixelFixOptions::default());
            assert_eq!(groups[0].files.iter().map(|file| file.name.as_str()).collect::<Vec<_>>(), [name]);
        }
    }
}
