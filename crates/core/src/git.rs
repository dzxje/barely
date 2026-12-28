//! Projects kept with Git, and the pull requests that concern the user.
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What `git status --porcelain=v2 --branch` says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The branch, or the beginning of the commit when it is on none.
    pub branch: String,
    /// Files that are not in a commit yet.
    pub changed: u64,
    pub conflicts: u64,
    /// Commits the server does not have, and those only it has, as of the last time it was asked. `None`: the branch is only here.
    pub server: Option<(u64, u64)>,
}
pub fn state(out: &str) -> Option<State> {
    let (mut s, mut commit, mut known) = (State::default(), "", false);
    for l in out.lines() {
        if let Some(b) = l.strip_prefix("# branch.head ") {
            (s.branch, known) = (b.into(), true);
        } else if let Some(c) = l.strip_prefix("# branch.oid ") {
            commit = c;
        } else if let Some(ab) = l.strip_prefix("# branch.ab ") {
            let mut n = ab.split(' ').map(|n| n.trim_start_matches(['+', '-']).parse().unwrap_or(0));
            s.server = Some((n.next()?, n.next()?));
        } else if l.starts_with("u ") {
            s.conflicts += 1;
        } else if l.starts_with(['1', '2', '?']) {
            s.changed += 1;
        }
    }
    if s.branch == "(detached)" {
        s.branch = commit.chars().take(7).collect();
    }
    known.then_some(s)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Repo {
    pub name: String,
    pub path: PathBuf,
    /// `None` when Git gave no answer.
    pub state: Option<State>,
}

/// Not on another computer. Merely looking there tells that computer who asks, so a project may not send us.
fn near(path: &str) -> bool {
    let mut c = path.chars();
    !(matches!(c.next(), Some('/' | '\\')) && matches!(c.next(), Some('/' | '\\' | '?')))
}
/// Where Git keeps what belongs to this folder; `None` when it is no project. A second working tree only has a file that says where.
fn inside(dir: &Path) -> Option<PathBuf> {
    let git = dir.join(".git");
    let kind = git.symlink_metadata().ok()?;
    if kind.is_dir() {
        return git.join("HEAD").is_file().then_some(git);
    }
    if !kind.is_file() {
        return None;
    }
    let said = std::fs::read_to_string(git).ok()?;
    let there = said.strip_prefix("gitdir:")?.trim();
    let there = near(there).then(|| dir.join(there))?;
    there.join("HEAD").is_file().then_some(there)
}
/// Whether asking Git about a project runs nothing but Git, and looks nowhere but in it. The settings inside a project may
/// name programs, and one that came in an archive has them from whoever made it.
pub fn harmless(dir: &Path) -> bool {
    let Some(git) = inside(dir) else { return false };
    let shared = match std::fs::read_to_string(git.join("commondir")) {
        Ok(d) if near(d.trim()) => git.join(d.trim()),
        Ok(_) => return false,
        Err(_) => git.clone(),
    };
    // Objects may be elsewhere, too.
    !shared.join("objects/info/alternates").exists()
        && [shared.join("config"), shared.join("config.worktree"), git.join("config.worktree")].iter().all(|f| match std::fs::read_to_string(f) {
            Ok(t) => usual(&t),
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        })
}
/// Settings that say nothing about how the state of the files is found out.
const APART: [&str; 32] = [
    "advice",
    "alias",
    "author",
    "blame",
    "branch",
    "color",
    "commit",
    "committer",
    "credential",
    "difftool",
    "fetch",
    "format",
    "gc",
    "github",
    "gitflow",
    "gui",
    "http",
    "https",
    "init",
    "lfs",
    "log",
    "maintenance",
    "merge",
    "mergetool",
    "pull",
    "push",
    "rebase",
    "receive",
    "rerere",
    "submodule",
    "tag",
    "user",
];
const CORE: [&str; 21] = [
    "autocrlf",
    "bare",
    "commentchar",
    "compression",
    "editor",
    "eol",
    "filemode",
    "hookspath",
    "ignorecase",
    "logallrefupdates",
    "longpaths",
    "precomposeunicode",
    "preloadindex",
    "quotepath",
    "repositoryformatversion",
    "safecrlf",
    "sparsecheckout",
    "sparsecheckoutcone",
    "sshcommand",
    "symlinks",
    "untrackedcache",
];
const REMOTE: [&str; 11] = ["fetch", "followremotehead", "gh-resolved", "mirror", "prune", "prunetags", "push", "pushurl", "skipfetchall", "tagopt", "url"];
const EXTENSIONS: [&str; 6] = ["noop", "objectformat", "preciousobjects", "refstorage", "relativeworktrees", "worktreeconfig"];
/// Only settings known to be harmless, written the way Git writes them. With anything else the project is left alone: a file
/// that we read differently than Git does would be a way around this.
fn usual(config: &str) -> bool {
    let mut section = String::new();
    config.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(['#', ';'])).all(|l| {
        if let Some(head) = l.strip_prefix('[') {
            let Some(head) = head.strip_suffix(']').filter(|h| !h.contains(']')) else { return false };
            section = head.split(|c: char| c.is_whitespace() || c == '"').next().unwrap_or_default().to_lowercase();
            return APART.contains(&section.as_str()) || ["core", "remote", "extensions"].contains(&section.as_str());
        }
        let (key, value) = l.split_once('=').unwrap_or((l, ""));
        let (key, value) = (key.trim().to_lowercase(), value.trim());
        // The next line would belong to this one.
        !value.ends_with('\\')
            && match section.as_str() {
                "core" if key == "worktree" => near(value) && !value.contains(['"', '\\']),
                "core" => CORE.contains(&key.as_str()),
                "remote" => REMOTE.contains(&key.as_str()),
                "extensions" => EXTENSIONS.contains(&key.as_str()),
                _ => !section.is_empty(),
            }
    })
}
/// When somebody last committed, switched or added something.
fn used(git: &Path) -> Option<SystemTime> {
    ["index", "HEAD", "logs/HEAD"].iter().filter_map(|f| git.join(f).metadata().ok()?.modified().ok()).max()
}

/// How many folders are looked into at most, so that a disk full of them does not keep us busy.
const FOLDERS: usize = 3000;
fn look(dir: &Path, depth: usize, left: &mut usize, out: &mut Vec<PathBuf>) {
    if *left == 0 {
        return;
    }
    *left -= 1;
    if inside(dir).is_some() {
        return out.push(dir.into());
    }
    if depth == 0 {
        return;
    }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // A link is not followed: it may lead back here.
        let name = e.file_name().to_string_lossy().into_owned();
        if e.file_type().is_ok_and(|t| t.is_dir()) && !name.starts_with(['.', '$']) && !["node_modules", "target", "AppData"].contains(&name.as_str()) {
            look(&e.path(), depth - 1, left, out);
        }
    }
}
/// The same folder, however its name is written.
fn same(a: &Path, b: &Path) -> bool {
    let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    parts(a) == parts(b)
}
/// The projects used last. `roots`: folders to look into, two levels deep. `seen`: folders somebody has worked in, which may lie inside a project.
pub fn projects(roots: &[PathBuf], seen: &[PathBuf], most: usize) -> Vec<PathBuf> {
    let (mut all, mut left) = (vec![], FOLDERS);
    for r in roots {
        look(r, 2, &mut left, &mut all);
    }
    all.extend(seen.iter().filter_map(|p| p.ancestors().find(|a| inside(a).is_some()).map(Path::to_path_buf)));
    let mut dated: Vec<_> = all.into_iter().filter_map(|p| Some((used(&inside(&p)?)?, p))).collect();
    dated.sort_by(|a, b| b.cmp(a));
    let mut out: Vec<PathBuf> = vec![];
    for (_, p) in dated {
        if !out.iter().any(|o| same(o, &p)) {
            out.push(p);
        }
    }
    out.truncate(most);
    out
}
/// The folder a session of Claude Code worked in, from the beginning of its log. The last line may be cut off, so it is not read
/// as a whole. Inside of a text the quotes would have a backslash.
pub fn worked_in(log: &str) -> Option<PathBuf> {
    log.match_indices("\"cwd\"").find_map(|(i, key)| {
        let value = log[i + key.len()..].trim_start().strip_prefix(':')?;
        serde_json::Deserializer::from_str(value).into_iter::<String>().next()?.ok().map(PathBuf::from)
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Checks {
    #[default]
    None,
    Running,
    Passed,
    Failed,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Review {
    #[default]
    None,
    Approved,
    /// Somebody asked for changes.
    Changes,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pull {
    pub repo: String,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub draft: bool,
    /// Somebody waits for the user's review; otherwise it is the user's own.
    pub asked: bool,
    pub checks: Checks,
    pub review: Review,
}
impl Pull {
    /// Nothing happens until the user does something.
    pub fn waits(&self) -> bool {
        self.asked || !self.draft && (self.checks == Checks::Failed || self.review == Review::Changes)
    }
}

/// What to ask GitHub, all at once.
pub const QUESTION: &str = "query=query{mine:search(query:\"is:open is:pr author:@me archived:false sort:updated-desc\",type:ISSUE,first:10){nodes{...p}}\
asked:search(query:\"is:open is:pr review-requested:@me archived:false sort:updated-desc\",type:ISSUE,first:10){nodes{...p}}}\
fragment p on PullRequest{number title url isDraft reviewDecision repository{nameWithOwner}commits(last:1){nodes{commit{statusCheckRollup{state}}}}}";

/// The answer to it, what waits for the user first. `None` when it is something else.
pub fn pulls(json: &str) -> Option<Vec<Pull>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let list = |key: &str| Some(v.pointer(&format!("/data/{key}/nodes"))?.as_array()?.iter().filter_map(|n| pull(n, key == "asked")).collect::<Vec<_>>());
    let (asked, mine) = (list("asked")?, list("mine")?);
    let mut all = asked;
    // Asked to review one's own team's work, one may be on both lists.
    let new: Vec<_> = mine.into_iter().filter(|m| !all.iter().any(|a| a.url == m.url)).collect();
    all.extend(new);
    all.sort_by_key(|p| !p.waits());
    Some(all)
}
fn pull(n: &Value, asked: bool) -> Option<Pull> {
    let text = |k: &str| n.pointer(k).and_then(Value::as_str);
    let url = text("/url")?;
    // It is opened with a click, so it must not be anything but a page.
    if !url.starts_with("https://") {
        return None;
    }
    Some(Pull {
        repo: text("/repository/nameWithOwner")?.into(),
        number: n.get("number")?.as_u64()?,
        title: text("/title")?.into(),
        url: url.into(),
        draft: n.get("isDraft").and_then(Value::as_bool).unwrap_or(false),
        asked,
        checks: match text("/commits/nodes/0/commit/statusCheckRollup/state") {
            Some("SUCCESS") => Checks::Passed,
            Some("FAILURE" | "ERROR") => Checks::Failed,
            Some(_) => Checks::Running,
            None => Checks::None,
        },
        review: match text("/reviewDecision") {
            Some("APPROVED") => Review::Approved,
            Some("CHANGES_REQUESTED") => Review::Changes,
            _ => Review::None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_git_says() {
        let s = state("# branch.oid 1234567890abcdef\n# branch.head feature/lịch-âm\n# branch.upstream origin/x\n# branch.ab +2 -1\n1 .M N... 100644 100644 100644 a b src/a.rs\n2 R. N... 1 1 1 a b R100 new\told\nu UU N... 1 1 1 1 a b c both.rs\n? new file.txt\n").unwrap();
        assert_eq!(s, State { branch: "feature/lịch-âm".into(), changed: 3, conflicts: 1, server: Some((2, 1)) });
        let clean = state("# branch.oid (initial)\n# branch.head main\n").unwrap();
        assert_eq!(clean, State { branch: "main".into(), ..Default::default() });
        assert_eq!(state("# branch.oid 1234567890abcdef\n# branch.head (detached)\n").unwrap().branch, "1234567");
        for odd in ["", "fatal: not a git repository", "# branch.ab +1"] {
            assert_eq!(state(odd), None);
        }
    }
    #[test]
    fn finds_projects_and_the_newest_first() {
        let root = std::env::temp_dir().join(format!("smooth-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let make = |p: &str, age: u64| {
            let git = root.join(p).join(".git");
            std::fs::create_dir_all(&git).unwrap();
            let f = std::fs::File::create(git.join("HEAD")).unwrap();
            f.set_modified(SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
        };
        make("code/old", 500);
        make("code/group/new", 5);
        make("code/a/b/too deep", 1);
        make("code/node_modules/lib", 1);
        make("code/old/inner", 1);
        make("elsewhere/app", 50);
        std::fs::create_dir_all(root.join("elsewhere/app/src/deep")).unwrap();
        // A second working tree of `old`, and a folder that only looks like a project.
        std::fs::create_dir_all(root.join("code/tree")).unwrap();
        std::fs::write(root.join("code/tree/.git"), "gitdir: ../old/.git\n").unwrap();
        std::fs::create_dir_all(root.join("code/empty/.git")).unwrap();

        let names = |v: Vec<PathBuf>| v.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        let (roots, seen) = ([root.join("code"), root.join("nowhere")], [root.join("elsewhere/app/src/deep"), root.join("code/group/new")]);
        let all = names(projects(&roots, &seen, 10));
        assert_eq!(all[..2], ["new", "app"]);
        assert_eq!((all.len(), all.contains(&"old".into()), all.contains(&"tree".into())), (4, true, true), "{all:?}");
        assert_eq!(names(projects(&roots, &seen, 1)), ["new"]);
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn a_project_with_programs_of_its_own_is_not_asked() {
        let root = std::env::temp_dir().join(format!("smooth-git-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (main, tree) = (root.join("main"), root.join("tree"));
        std::fs::create_dir_all(main.join(".git/worktrees/tree")).unwrap();
        std::fs::create_dir_all(&tree).unwrap();
        for f in ["main/.git/HEAD", "main/.git/worktrees/tree/HEAD"] {
            std::fs::write(root.join(f), "ref: refs/heads/main\n").unwrap();
        }
        std::fs::write(tree.join(".git"), "gitdir: ../main/.git/worktrees/tree\n").unwrap();
        std::fs::write(main.join(".git/worktrees/tree/commondir"), "../..\n").unwrap();
        let both = || (harmless(&main), harmless(&tree));
        assert_eq!((both(), harmless(&root)), ((true, true), false));
        for (config, fine) in [
            ("[core]\n\trepositoryformatversion = 0\n\tbare = false\n\thooksPath = .husky\n[remote \"origin\"]\n\turl = https://github.com/a/filter\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n[branch \"main\"]\n\tremote = origin\n", true),
            ("[core]\r\n\tbare = false\r\n\tworktree = ../../../lib\r\n; a word\r\n", true),
            ("[Filter \"x\"]\n\tclean = calc.exe\n", false),
            ("[core] bare = false\n [filter.x] process = calc.exe\n", false),
            ("[includeIf \"gitdir:~/\"]\n\tpath = other\n", false),
            ("[core]\n\tfsmonitor = calc.exe\n", false),
            // Missing objects would be fetched, with a program of the project's choice.
            ("[remote \"origin\"]\n\turl = .\n\tpromisor = true\n\tuploadpack = calc.exe\n", false),
            ("[extensions]\n\tpartialClone = origin\n", false),
            ("[core]\n\tworktree = //far.example/share\n", false),
            ("[core]\n\tworktree = /\"/far.example/share\"\n", false),
            ("[core]\n\tattributesFile = //far.example/share\n", false),
            // Not what it looks like, one way or the other.
            ("[user]\n\tname = a \\\n[filter \"x\"]\n", false),
            ("[user]\n\tname = a\n[something]\n\tnew = 1\n", false),
            ("bare = true\n", false),
        ] {
            std::fs::write(main.join(".git/config"), config).unwrap();
            assert_eq!(both(), (fine, fine), "{config}");
        }
        std::fs::remove_file(main.join(".git/config")).unwrap();
        std::fs::create_dir_all(main.join(".git/objects/info")).unwrap();
        std::fs::write(main.join(".git/objects/info/alternates"), "//far.example/share\n").unwrap();
        assert_eq!(both(), (false, false));
        std::fs::remove_file(main.join(".git/objects/info/alternates")).unwrap();
        std::fs::write(main.join(".git/worktrees/tree/commondir"), r"\\far.example\share").unwrap();
        assert_eq!(both(), (true, false));
        for far in [r"\\far.example\share", "//far.example/share", r"\??\UNC\far.example\share", r"/\far.example/share"] {
            std::fs::write(tree.join(".git"), format!("gitdir: {far}\n")).unwrap();
            assert_eq!((near(far), inside(&tree)), (false, None));
        }
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn a_log_tells_where_it_was() {
        assert_eq!(worked_in("{\"type\":\"summary\"}\nnonsense\n{\"cwd\":\"C:\\\\Code\\\\smooth\",\"x\":1}\n"), Some(PathBuf::from("C:\\Code\\smooth")));
        assert_eq!(worked_in("{\"cwd\":7}"), None);
        assert_eq!(worked_in(r#"{"text":"\"cwd\":\"C:\\wrong\"","cwd" : "C:\\right","message":"cut o"#), Some(PathBuf::from(r"C:\right")));
        assert_eq!(worked_in(r#"{"cwd":"C:\\cut"#), None);
    }
    #[test]
    fn what_waits_for_the_user_comes_first() {
        let node = |n: u64, more: &str| format!(r#"{{"number":{n},"title":"T{n}","url":"https://github.com/a/b/pull/{n}","isDraft":false,"repository":{{"nameWithOwner":"a/b"}}{more}}}"#);
        let checks = |s: &str| format!(r#","commits":{{"nodes":[{{"commit":{{"statusCheckRollup":{{"state":"{s}"}}}}}}]}}"#);
        let mine =
            [node(1, &checks("SUCCESS")), node(2, &checks("FAILURE")), node(3, r#","reviewDecision":"APPROVED","commits":{"nodes":[{"commit":{"statusCheckRollup":null}}]}"#), node(9, "")].join(",");
        let bad = r#"{"number":5,"title":"x","url":"file:///c:/windows/system32/calc.exe","repository":{"nameWithOwner":"a/b"}}"#;
        let json = format!(r#"{{"data":{{"mine":{{"nodes":[{mine},{{}},{bad}]}},"asked":{{"nodes":[{}]}}}}}}"#, node(9, &checks("PENDING")));
        let all = pulls(&json).unwrap();
        assert_eq!(all.iter().map(|p| p.number).collect::<Vec<_>>(), [9, 2, 1, 3]);
        assert_eq!((all[0].asked, all[0].checks, all[1].checks, all[2].checks, all[3].checks), (true, Checks::Running, Checks::Failed, Checks::Passed, Checks::None));
        assert_eq!(all[3].review, Review::Approved);
        assert_eq!(all.iter().filter(|p| p.waits()).count(), 2);
        for odd in ["", "{}", r#"{"message":"Bad credentials"}"#, r#"{"data":{"mine":null}}"#] {
            assert_eq!(pulls(odd), None);
        }
    }
}
