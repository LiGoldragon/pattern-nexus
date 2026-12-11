//! The kernel's word that a registered repository's main may have moved.
//!
//! Each registered repository is watched where its main is written: its
//! `refs/heads` directory, where Git renames `main` into place, and its Git
//! directory, where `packed-refs` is written. The Nexus waits on that word
//! and is quiet while nothing is written there.

use nix::sys::inotify::{AddWatchFlags, InitFlags, Inotify};
use signal_belief_nexus as wire;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The file names whose writing may move a main.
const MAIN_NAMES: [&str; 2] = ["main", "packed-refs"];

/// One inotify instance over every registered repository.
pub struct RepositoryWatch {
    inotify: Inotify,
    watched: Mutex<HashSet<PathBuf>>,
}

/// Where a repository keeps its refs.
struct GitDirectory(PathBuf);

/// Watching a registered repository and waiting on its main.
pub trait Watching {
    /// Watches a repository where its main is written; a directory that
    /// cannot be watched is reported, and the rest still watched.
    fn watch(&self, repository: &wire::Repository);
    /// Blocks until a main or packed refs file is written in a watched
    /// directory; false once the watch itself fails.
    fn wait(&self) -> bool;
}

/// A watch opened over no repository yet.
pub trait WatchOpening: Sized {
    /// Opens the kernel's watch, over no directory yet.
    fn new() -> nix::Result<Self>;
}

impl WatchOpening for RepositoryWatch {
    fn new() -> nix::Result<Self> {
        Ok(Self {
            inotify: Inotify::init(InitFlags::IN_CLOEXEC)?,
            watched: Mutex::new(HashSet::new()),
        })
    }
}

impl Watching for RepositoryWatch {
    fn watch(&self, repository: &wire::Repository) {
        let mut watched = self
            .watched
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for directory in GitDirectory::from(Path::new(&repository.0 .0)).watched() {
            if watched.contains(&directory) {
                continue;
            }
            let flags = AddWatchFlags::IN_CREATE
                | AddWatchFlags::IN_MOVED_TO
                | AddWatchFlags::IN_CLOSE_WRITE
                | AddWatchFlags::IN_DELETE;
            match self.inotify.add_watch(&directory, flags) {
                Ok(_) => {
                    watched.insert(directory);
                }
                Err(error) => eprintln!(
                    "Belief Nexus cannot watch {} for {}: {error}",
                    directory.display(),
                    repository.0 .0
                ),
            }
        }
    }

    fn wait(&self) -> bool {
        loop {
            match self.inotify.read_events() {
                Ok(events) => {
                    let moved = events.iter().any(|event| {
                        event
                            .name
                            .as_deref()
                            .and_then(OsStr::to_str)
                            .is_some_and(|name| MAIN_NAMES.contains(&name))
                    });
                    if moved {
                        return true;
                    }
                }
                Err(nix::errno::Errno::EINTR) => {}
                Err(error) => {
                    eprintln!("Belief Nexus repository watch failed: {error}");
                    return false;
                }
            }
        }
    }
}

impl From<&Path> for GitDirectory {
    /// The Git directory of a checkout (`.git`, or the one a `.git` file
    /// names), or the repository itself when it is bare; a linked worktree's
    /// refs are its common directory's.
    fn from(repository: &Path) -> Self {
        let dot_git = repository.join(".git");
        let own = if dot_git.is_dir() {
            dot_git
        } else if let Some(named) = std::fs::read_to_string(&dot_git).ok().and_then(|text| {
            text.strip_prefix("gitdir:")
                .map(|path| path.trim().to_owned())
        }) {
            repository.join(named)
        } else {
            repository.to_path_buf()
        };
        let common = std::fs::read_to_string(own.join("commondir"))
            .map(|path| own.join(path.trim()))
            .unwrap_or(own);
        Self(common)
    }
}

/// A Git directory that names where its refs are written.
trait DirectoryWatching {
    /// The directories whose writing may move a main: its `refs/heads` and itself.
    fn watched(&self) -> [PathBuf; 2];
}

impl DirectoryWatching for GitDirectory {
    fn watched(&self) -> [PathBuf; 2] {
        [self.0.join("refs").join("heads"), self.0.clone()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::sync::Arc;
    use std::time::Duration;

    fn git(directory: &Path, arguments: &[&str]) {
        assert!(Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(arguments)
            .status()
            .unwrap()
            .success());
    }

    #[test]
    fn a_commit_on_main_wakes_the_watch() {
        let repository = tempfile::tempdir().unwrap();
        git(repository.path(), &["init", "-q", "-b", "main"]);
        git(
            repository.path(),
            &["config", "user.email", "belief@example.test"],
        );
        git(repository.path(), &["config", "user.name", "Belief Test"]);
        git(
            repository.path(),
            &["commit", "-q", "--allow-empty", "-m", "first"],
        );
        let watch = Arc::new(RepositoryWatch::new().unwrap());
        watch.watch(&wire::Repository(wire::RepositoryPath(
            repository.path().to_string_lossy().into_owned(),
        )));
        let waiting = Arc::clone(&watch);
        let woken = std::thread::spawn(move || waiting.wait());
        std::thread::sleep(Duration::from_millis(50));
        git(
            repository.path(),
            &["commit", "-q", "--allow-empty", "-m", "second"],
        );
        assert!(woken.join().unwrap());
    }

    #[test]
    fn a_bare_repository_and_a_checkout_are_watched_where_their_refs_are() {
        let checkout = tempfile::tempdir().unwrap();
        git(checkout.path(), &["init", "-q", "-b", "main"]);
        assert_eq!(
            GitDirectory::from(checkout.path()).0,
            checkout.path().join(".git")
        );
        let bare = tempfile::tempdir().unwrap();
        git(bare.path(), &["init", "-q", "--bare", "-b", "main"]);
        assert_eq!(GitDirectory::from(bare.path()).0, bare.path());
    }
}
