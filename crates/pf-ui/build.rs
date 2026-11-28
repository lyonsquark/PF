//! Builds in the git commit the app is built from, as `PF_GIT_COMMIT` (shown in the About panel).
//! Reruns whenever HEAD moves (a commit, checkout or pull), so every build carries the current
//! commit. Without git, or outside a repository, the commit is "unknown".

use std::path::Path;
use std::process::Command;

/// The trimmed output of `git {args}`, or `None` if git fails or prints nothing.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn main() {
    let commit = git(&["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=PF_GIT_COMMIT={commit}");
    println!("cargo:rerun-if-changed=build.rs");
    // HEAD names the branch; the branch's ref (loose or packed) names the commit. A path that does
    // not exist is skipped, as Cargo would otherwise rerun this on every build.
    for name in ["HEAD", "packed-refs", "refs/heads"] {
        if let Some(path) = git(&["rev-parse", "--git-path", name])
            && Path::new(&path).exists()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}
