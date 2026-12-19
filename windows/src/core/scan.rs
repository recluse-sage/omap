use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;

use crate::core::fs::{FileSystem, FsEntry, FsError};
use crate::core::model::{NodeId, ScanNode, ScanSummary, ScanTree};

#[derive(Debug, Default)]
pub struct ScanStats {
    pub files: AtomicU64,
    pub folders: AtomicU64,
    pub bytes: AtomicU64,
    pub errors: AtomicU64,
    pub done: AtomicBool,
    pub cancelled: AtomicBool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StatsSnapshot {
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
    pub errors: u64,
    pub done: bool,
    pub cancelled: bool,
}

impl ScanStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        StatsSnapshot {
            files: self.files.load(Ordering::Relaxed),
            folders: self.folders.load(Ordering::Relaxed),
            bytes: self.bytes.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
            done: self.done.load(Ordering::Acquire),
            cancelled: self.cancelled.load(Ordering::Acquire),
        }
    }
}

#[derive(Debug)]
pub enum ScanOutcome {
    Completed(ScanTree),
    Cancelled,
    Failed(String),
}

pub fn default_worker_count() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 8))
        .unwrap_or(4)
}

/// Maximum number of worker threads spawned by `scan`, regardless of the
/// requested count.
const MAX_WORKERS: usize = 64;

/// How often (in directory entries) the scanner re-checks the cancel flag while
/// consuming one directory listing.
const CANCEL_CHECK_INTERVAL: usize = 256;

struct Job {
    node_id: NodeId,
    path: PathBuf,
    is_root: bool,
}

struct SharedState {
    /// Directory nodes in discovery order. Parents are always pushed before
    /// their children, so reverse index order is a valid roll-up order.
    nodes: Vec<ScanNode>,
    queue: VecDeque<Job>,
    /// Workers currently processing a job outside the lock.
    active: usize,
    /// Failed non-root directory reads.
    errors: u64,
    /// First failure message for the root directory read.
    root_failure: Option<String>,
    cancelled: bool,
}

struct Shared {
    state: Mutex<SharedState>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, SharedState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn saturating_add_atomic(counter: &AtomicU64, value: u64) {
    let _ = counter.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
        Some(current.saturating_add(value))
    });
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "filesystem read panicked".to_string()
    }
}

fn worker_loop(
    shared: Arc<Shared>,
    fs: Arc<dyn FileSystem>,
    cancel: Arc<AtomicBool>,
    stats: Arc<ScanStats>,
) {
    loop {
        // Pull the next job, waiting while other workers may still enqueue
        // children. Exit only when cancelled or when the queue is empty and no
        // job is in flight anywhere.
        let job = {
            let mut state = shared.lock();
            loop {
                if state.cancelled || cancel.load(Ordering::Acquire) {
                    state.cancelled = true;
                    break None;
                }
                if let Some(job) = state.queue.pop_front() {
                    state.active += 1;
                    break Some(job);
                }
                if state.active == 0 {
                    break None;
                }
                state = shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
            }
        };
        let Some(job) = job else {
            break;
        };

        // Filesystem I/O and directory listing happen outside the lock. A
        // panicking backend is converted into an ordinary read error so the
        // active-job accounting can never be stranded.
        let result = if cancel.load(Ordering::Acquire) {
            Err(FsError::Cancelled)
        } else {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                fs.read_dir(&job.path, &cancel)
            })) {
                Ok(result) => result,
                Err(payload) => Err(FsError::Io(panic_message(payload))),
            }
        };

        match result {
            Ok(entries) => {
                let mut state = shared.lock();
                if state.cancelled || cancel.load(Ordering::Acquire) {
                    state.cancelled = true;
                } else {
                    for (index, entry) in entries.into_iter().enumerate() {
                        if index % CANCEL_CHECK_INTERVAL == 0
                            && (state.cancelled || cancel.load(Ordering::Acquire))
                        {
                            state.cancelled = true;
                            break;
                        }
                        let FsEntry {
                            name,
                            path,
                            is_dir,
                            traversable,
                            allocated_size,
                        } = entry;
                        if is_dir {
                            // Non-traversable directories (junctions, symlinks,
                            // metadata folders) are skipped entirely: neither a
                            // node nor a job is created for them.
                            if !traversable {
                                continue;
                            }
                            let child_id = state.nodes.len();
                            state.nodes.push(ScanNode {
                                name,
                                path: path.clone(),
                                parent: Some(job.node_id),
                                size: 0,
                                own_size: 0,
                                direct_files: 0,
                                children: Vec::new(),
                            });
                            state.nodes[job.node_id].children.push(child_id);
                            state.queue.push_back(Job {
                                node_id: child_id,
                                path,
                                is_root: false,
                            });
                            saturating_add_atomic(&stats.folders, 1);
                        } else {
                            let node = &mut state.nodes[job.node_id];
                            node.own_size = node.own_size.saturating_add(allocated_size);
                            node.direct_files = node.direct_files.saturating_add(1);
                            saturating_add_atomic(&stats.files, 1);
                            saturating_add_atomic(&stats.bytes, allocated_size);
                        }
                    }
                }
                state.active -= 1;
                shared.wake.notify_all();
            }
            Err(FsError::Cancelled) => {
                let mut state = shared.lock();
                state.cancelled = true;
                state.active -= 1;
                shared.wake.notify_all();
            }
            Err(FsError::Io(message)) => {
                let mut state = shared.lock();
                if job.is_root {
                    if state.root_failure.is_none() {
                        state.root_failure = Some(message);
                    }
                } else {
                    state.errors = state.errors.saturating_add(1);
                    saturating_add_atomic(&stats.errors, 1);
                }
                state.active -= 1;
                shared.wake.notify_all();
            }
        }
    }
}

/// Scan `root` in parallel and return the rolled-up directory tree.
/// Implemented with std threads only (no third-party crates).
pub fn scan(
    root: &Path,
    fs: Arc<dyn FileSystem>,
    cancel: Arc<AtomicBool>,
    stats: Arc<ScanStats>,
    workers: usize,
) -> ScanOutcome {
    let started = Instant::now();

    // Clean slate: callers may reuse a ScanStats across scans.
    stats.files.store(0, Ordering::Relaxed);
    stats.folders.store(0, Ordering::Relaxed);
    stats.bytes.store(0, Ordering::Relaxed);
    stats.errors.store(0, Ordering::Relaxed);
    stats.cancelled.store(false, Ordering::Release);
    stats.done.store(false, Ordering::Release);

    if cancel.load(Ordering::Acquire) {
        stats.cancelled.store(true, Ordering::Release);
        stats.done.store(true, Ordering::Release);
        return ScanOutcome::Cancelled;
    }

    let root_path = root.to_path_buf();
    let root_node = ScanNode {
        name: fs.root_label(root),
        path: root_path.clone(),
        parent: None,
        size: 0,
        own_size: 0,
        direct_files: 0,
        children: Vec::new(),
    };
    let mut queue = VecDeque::new();
    queue.push_back(Job {
        node_id: 0,
        path: root_path,
        is_root: true,
    });
    let shared = Arc::new(Shared {
        state: Mutex::new(SharedState {
            nodes: vec![root_node],
            queue,
            active: 0,
            errors: 0,
            root_failure: None,
            cancelled: false,
        }),
        wake: Condvar::new(),
    });

    let worker_count = workers.clamp(1, MAX_WORKERS);
    let mut handles = Vec::with_capacity(worker_count);
    for index in 0..worker_count {
        let shared = Arc::clone(&shared);
        let fs = Arc::clone(&fs);
        let cancel = Arc::clone(&cancel);
        let stats = Arc::clone(&stats);
        let spawned = std::thread::Builder::new()
            .name(format!("omap-scan-{index}"))
            .spawn(move || worker_loop(shared, fs, cancel, stats));
        match spawned {
            Ok(handle) => handles.push(handle),
            // If the OS refuses more threads, the workers already running (or
            // the inline fallback below) still drain the whole queue.
            Err(_) => break,
        }
    }
    if handles.is_empty() {
        worker_loop(
            Arc::clone(&shared),
            Arc::clone(&fs),
            Arc::clone(&cancel),
            Arc::clone(&stats),
        );
    }
    for handle in handles {
        let _ = handle.join();
    }

    let cancelled_by_flag = cancel.load(Ordering::Acquire);
    let (root_failure, was_cancelled, errors, mut nodes) = {
        let mut state = shared.lock();
        let root_failure = state.root_failure.take();
        let was_cancelled = state.cancelled || cancelled_by_flag;
        let errors = state.errors;
        let nodes = if root_failure.is_none() && !was_cancelled {
            std::mem::take(&mut state.nodes)
        } else {
            Vec::new()
        };
        (root_failure, was_cancelled, errors, nodes)
    };

    if let Some(message) = root_failure {
        stats.errors.store(errors, Ordering::Relaxed);
        stats.cancelled.store(false, Ordering::Release);
        stats.done.store(true, Ordering::Release);
        return ScanOutcome::Failed(message);
    }
    if was_cancelled {
        stats.errors.store(errors, Ordering::Relaxed);
        stats.cancelled.store(true, Ordering::Release);
        stats.done.store(true, Ordering::Release);
        return ScanOutcome::Cancelled;
    }

    // Seed each node with its direct-file total, then roll child totals into
    // parents in reverse discovery order (children always have larger indices
    // than their parents, so every child is final before its parent is visited).
    for node in &mut nodes {
        node.size = node.own_size;
    }
    for index in (0..nodes.len()).rev() {
        let mut child_total = 0u64;
        for &child_id in &nodes[index].children {
            if let Some(child) = nodes.get(child_id) {
                child_total = child_total.saturating_add(child.size);
            }
        }
        nodes[index].size = nodes[index].size.saturating_add(child_total);
    }

    // Sort every node's child list by size descending, then name case-insensitively
    // ascending, then original-case name ascending (ids make the order total).
    let lower_names: Vec<String> = nodes.iter().map(|node| node.name.to_lowercase()).collect();
    for index in 0..nodes.len() {
        if nodes[index].children.len() < 2 {
            continue;
        }
        let mut children = std::mem::take(&mut nodes[index].children);
        children.sort_by(|&a, &b| {
            let left = &nodes[a];
            let right = &nodes[b];
            right
                .size
                .cmp(&left.size)
                .then_with(|| lower_names[a].cmp(&lower_names[b]))
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| a.cmp(&b))
        });
        nodes[index].children = children;
    }

    let files = stats.files.load(Ordering::Relaxed);
    let folders = nodes.len().saturating_sub(1) as u64;
    let elapsed_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    stats.folders.store(folders, Ordering::Relaxed);
    stats.errors.store(errors, Ordering::Relaxed);
    let summary = ScanSummary {
        files,
        folders,
        errors,
        elapsed_ms,
    };
    stats.cancelled.store(false, Ordering::Release);
    stats.done.store(true, Ordering::Release);

    ScanOutcome::Completed(ScanTree {
        nodes,
        root: 0,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::AtomicUsize;

    struct MockDir {
        entries: Vec<FsEntry>,
        error: Option<String>,
    }

    struct GateState {
        entered: bool,
        released: bool,
    }

    struct BlockGate {
        state: Mutex<GateState>,
        wake: Condvar,
    }

    impl BlockGate {
        fn new() -> Self {
            Self {
                state: Mutex::new(GateState {
                    entered: false,
                    released: false,
                }),
                wake: Condvar::new(),
            }
        }

        fn block_here(&self) {
            let mut state = self.state.lock().unwrap();
            state.entered = true;
            self.wake.notify_all();
            while !state.released {
                state = self.wake.wait(state).unwrap();
            }
        }

        fn wait_until_entered(&self) {
            let mut state = self.state.lock().unwrap();
            while !state.entered {
                state = self.wake.wait(state).unwrap();
            }
        }

        fn release(&self) {
            let mut state = self.state.lock().unwrap();
            state.released = true;
            self.wake.notify_all();
        }
    }

    struct MockFs {
        dirs: HashMap<PathBuf, MockDir>,
        label: Option<String>,
        calls: AtomicUsize,
        visited: Mutex<Vec<PathBuf>>,
        cancel_flag: Option<Arc<AtomicBool>>,
        /// 1-based read_dir call on which the mock sets `cancel_flag` and still
        /// returns its entries normally.
        cancel_on_call: usize,
        /// 1-based read_dir call that returns FsError::Cancelled.
        cancelled_on_call: usize,
        /// Pause inside read_dir for this path until the gate is released.
        block_on_path: Option<(PathBuf, Arc<BlockGate>)>,
        /// Simulate a backend bug/panic while reading this directory.
        panic_dir: Option<PathBuf>,
    }

    impl MockFs {
        fn new() -> Self {
            Self {
                dirs: HashMap::new(),
                label: None,
                calls: AtomicUsize::new(0),
                visited: Mutex::new(Vec::new()),
                cancel_flag: None,
                cancel_on_call: 0,
                cancelled_on_call: 0,
                block_on_path: None,
                panic_dir: None,
            }
        }

        fn panicking_dir(&mut self, path: &Path) {
            self.panic_dir = Some(path.to_path_buf());
        }

        fn with_label(mut self, label: &str) -> Self {
            self.label = Some(label.to_string());
            self
        }

        fn cancelling_on_call(mut self, cancel: Arc<AtomicBool>, call: usize) -> Self {
            self.cancel_flag = Some(cancel);
            self.cancel_on_call = call;
            self
        }

        fn cancelled_on_call(mut self, call: usize) -> Self {
            self.cancelled_on_call = call;
            self
        }

        fn blocking_on(mut self, path: &Path) -> (Self, Arc<BlockGate>) {
            let gate = Arc::new(BlockGate::new());
            self.block_on_path = Some((path.to_path_buf(), Arc::clone(&gate)));
            (self, gate)
        }

        fn ensure_dir(&mut self, path: &Path) -> &mut MockDir {
            self.dirs.entry(path.to_path_buf()).or_insert_with(|| MockDir {
                entries: Vec::new(),
                error: None,
            })
        }

        fn dir(&mut self, path: &Path) {
            self.ensure_dir(path);
        }

        fn error_dir(&mut self, path: &Path, message: &str) {
            self.ensure_dir(path).error = Some(message.to_string());
        }

        fn add_file(&mut self, dir: &Path, name: &str, size: u64) {
            let path = dir.join(name);
            self.ensure_dir(dir)
                .entries
                .push(FsEntry::file(name, path, size));
        }

        fn add_dir(&mut self, dir: &Path, name: &str) -> PathBuf {
            let path = dir.join(name);
            self.ensure_dir(dir)
                .entries
                .push(FsEntry::dir(name, path.clone(), true));
            self.ensure_dir(&path);
            path
        }

        fn add_nontraversable(&mut self, dir: &Path, name: &str) -> PathBuf {
            let path = dir.join(name);
            self.ensure_dir(dir)
                .entries
                .push(FsEntry::dir(name, path.clone(), false));
            self.ensure_dir(&path);
            path
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }

        fn visited(&self) -> Vec<PathBuf> {
            self.visited.lock().unwrap().clone()
        }
    }

    impl FileSystem for MockFs {
        fn read_dir(&self, dir: &Path, cancel: &AtomicBool) -> Result<Vec<FsEntry>, FsError> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            self.visited.lock().unwrap().push(dir.to_path_buf());

            if let Some((blocked_path, gate)) = &self.block_on_path {
                if dir == blocked_path.as_path() {
                    gate.block_here();
                }
            }
            if let Some(panic_path) = &self.panic_dir {
                if dir == panic_path.as_path() {
                    panic!("mock read_dir panic");
                }
            }
            if self.cancelled_on_call != 0 && call == self.cancelled_on_call {
                return Err(FsError::Cancelled);
            }
            if cancel.load(Ordering::SeqCst) {
                return Err(FsError::Cancelled);
            }
            if self.cancel_on_call != 0 && call == self.cancel_on_call {
                if let Some(flag) = &self.cancel_flag {
                    flag.store(true, Ordering::SeqCst);
                }
            }
            match self.dirs.get(dir) {
                Some(mock) => {
                    if let Some(message) = &mock.error {
                        return Err(FsError::Io(message.clone()));
                    }
                    Ok(mock.entries.clone())
                }
                None => Err(FsError::Io(format!("not found: {}", dir.display()))),
            }
        }

        fn root_label(&self, root: &Path) -> String {
            match &self.label {
                Some(label) => label.clone(),
                None => {
                    if let Some(name) = root.file_name() {
                        let text = name.to_string_lossy();
                        if !text.is_empty() {
                            return text.into_owned();
                        }
                    }
                    root.display().to_string()
                }
            }
        }
    }

    fn run_scan(
        root: &Path,
        mock: &Arc<MockFs>,
        cancel: &Arc<AtomicBool>,
        stats: &Arc<ScanStats>,
        workers: usize,
    ) -> ScanOutcome {
        let fs: Arc<dyn FileSystem> = mock.clone();
        scan(root, fs, Arc::clone(cancel), Arc::clone(stats), workers)
    }

    /// Builds:
    /// scan-root/
    ///   root.txt                 3000
    ///   Alpha/
    ///     big.bin                40000
    ///     nested/
    ///       deep.bin             15000
    ///   Beta/
    ///     file.bin               12000
    ///   Gamma/                   (empty)
    ///   EmptyDir/                (empty)
    ///   LinkDir ->              (non-traversable, contents must not be read)
    ///   Junction ->             (non-traversable)
    fn build_fixture() -> (MockFs, PathBuf) {
        let root = PathBuf::from("scan-root");
        let mut fs = MockFs::new().with_label("RootLabel");
        fs.dir(&root);
        fs.add_file(&root, "root.txt", 3000);

        let alpha = fs.add_dir(&root, "Alpha");
        fs.add_file(&alpha, "big.bin", 40000);
        let nested = fs.add_dir(&alpha, "nested");
        fs.add_file(&nested, "deep.bin", 15000);

        let beta = fs.add_dir(&root, "Beta");
        fs.add_file(&beta, "file.bin", 12000);

        fs.add_dir(&root, "Gamma");
        fs.add_dir(&root, "EmptyDir");

        let link = fs.add_nontraversable(&root, "LinkDir");
        fs.add_file(&link, "secret.bin", 999_999);
        let secret_child = fs.add_dir(&link, "secret_child");
        fs.add_file(&secret_child, "inner.bin", 5);

        let junction = fs.add_nontraversable(&root, "Junction");
        fs.add_file(&junction, "hidden.bin", 777_777);

        (fs, root)
    }

    fn completed(outcome: ScanOutcome) -> ScanTree {
        match outcome {
            ScanOutcome::Completed(tree) => tree,
            ScanOutcome::Cancelled => panic!("expected Completed, got Cancelled"),
            ScanOutcome::Failed(message) => panic!("expected Completed, got Failed({message})"),
        }
    }

    fn node<'a>(tree: &'a ScanTree, name: &str) -> &'a ScanNode {
        tree.nodes
            .iter()
            .find(|node| node.name == name)
            .unwrap_or_else(|| panic!("missing node {name}"))
    }

    fn child_names(tree: &ScanTree, id: NodeId) -> Vec<&str> {
        tree.nodes[id]
            .children
            .iter()
            .map(|&child| tree.nodes[child].name.as_str())
            .collect()
    }

    #[test]
    fn default_worker_count_is_sane() {
        let count = default_worker_count();
        assert!((2..=8).contains(&count), "count {count}");
    }

    #[test]
    fn fixture_scan_rolls_up_sizes_and_sorts_children() {
        let (fs, root) = build_fixture();
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let outcome = run_scan(&root, &mock, &cancel, &stats, 4);
        let tree = completed(outcome);

        assert_eq!(tree.root, 0);
        assert_eq!(tree.nodes.len(), 6);

        let root_node = tree.root();
        assert_eq!(root_node.name, "RootLabel");
        assert_eq!(root_node.path, root);
        assert_eq!(root_node.parent, None);
        assert_eq!(root_node.own_size, 3000);
        assert_eq!(root_node.direct_files, 1);
        assert_eq!(root_node.size, 70000);
        assert_eq!(
            child_names(&tree, 0),
            vec!["Alpha", "Beta", "EmptyDir", "Gamma"]
        );
        assert_eq!(tree.direct_items(0), Some(5)); // root.txt + 4 child folders

        let alpha_id = root_node.children[0];
        let alpha = &tree.nodes[alpha_id];
        assert_eq!(alpha.name, "Alpha");
        assert_eq!(alpha.path, root.join("Alpha"));
        assert_eq!(alpha.parent, Some(0));
        assert_eq!(alpha.own_size, 40000);
        assert_eq!(alpha.direct_files, 1);
        assert_eq!(alpha.size, 55000);
        assert_eq!(alpha.children.len(), 1);
        assert_eq!(tree.direct_items(alpha_id), Some(2));

        let nested_id = alpha.children[0];
        let nested = &tree.nodes[nested_id];
        assert_eq!(nested.name, "nested");
        assert_eq!(nested.path, root.join("Alpha").join("nested"));
        assert_eq!(nested.parent, Some(alpha_id));
        assert_eq!(nested.own_size, 15000);
        assert_eq!(nested.direct_files, 1);
        assert_eq!(nested.size, 15000);
        assert!(nested.children.is_empty());
        assert_eq!(tree.direct_items(nested_id), Some(1));

        let beta = node(&tree, "Beta");
        assert_eq!(beta.parent, Some(0));
        assert_eq!(beta.size, 12000);
        assert_eq!(beta.own_size, 12000);
        assert_eq!(beta.direct_files, 1);
        assert!(beta.children.is_empty());

        for empty in ["EmptyDir", "Gamma"] {
            let empty_node = node(&tree, empty);
            assert_eq!(empty_node.parent, Some(0));
            assert_eq!(empty_node.size, 0);
            assert_eq!(empty_node.own_size, 0);
            assert_eq!(empty_node.direct_files, 0);
            assert!(empty_node.children.is_empty());
        }

        // Non-traversable entries never become nodes and their contents are never visited.
        for skipped in [
            "LinkDir",
            "Junction",
            "secret.bin",
            "hidden.bin",
            "secret_child",
            "inner.bin",
        ] {
            assert!(
                tree.nodes.iter().all(|node| node.name != skipped),
                "unexpected node {skipped}"
            );
        }
        let visited = mock.visited();
        assert_eq!(visited.len(), 6);
        assert!(!visited.iter().any(|path| path.ends_with("LinkDir")));
        assert!(!visited.iter().any(|path| path.ends_with("Junction")));
        for expected in [
            root.clone(),
            root.join("Alpha"),
            root.join("Alpha").join("nested"),
            root.join("Beta"),
            root.join("Gamma"),
            root.join("EmptyDir"),
        ] {
            assert!(visited.contains(&expected), "missing visit to {expected:?}");
        }

        assert_eq!(tree.summary.files, 4);
        assert_eq!(tree.summary.folders, 5);
        assert_eq!(tree.summary.errors, 0);

        let snap = stats.snapshot();
        assert_eq!(snap.files, 4);
        assert_eq!(snap.folders, tree.summary.folders);
        assert_eq!(snap.bytes, 70000);
        assert_eq!(snap.errors, 0);
        assert!(snap.done);
        assert!(!snap.cancelled);
    }

    fn canonical(tree: &ScanTree) -> String {
        fn visit(tree: &ScanTree, id: NodeId, depth: usize, out: &mut String) {
            let node = &tree.nodes[id];
            let parent_name = node.parent.map(|parent| tree.nodes[parent].name.clone());
            let children: Vec<&str> = node
                .children
                .iter()
                .map(|&child| tree.nodes[child].name.as_str())
                .collect();
            out.push_str(&format!(
                "{}{}|parent={:?}|size={}|own={}|files={}|children={:?}\n",
                "  ".repeat(depth),
                node.name,
                parent_name,
                node.size,
                node.own_size,
                node.direct_files,
                children
            ));
            for &child in &node.children {
                visit(tree, child, depth + 1, out);
            }
        }
        let mut out = String::new();
        visit(tree, tree.root, 0, &mut out);
        out.push_str(&format!(
            "summary files={} folders={} errors={}",
            tree.summary.files, tree.summary.folders, tree.summary.errors
        ));
        out
    }

    fn wide_fixture() -> (MockFs, PathBuf) {
        let root = PathBuf::from("wide-root");
        let mut fs = MockFs::new();
        fs.dir(&root);
        for dir_index in 0..8 {
            let dir_name = format!("dir_{dir_index}");
            let dir = fs.add_dir(&root, &dir_name);
            for file_index in 0..(dir_index + 1) {
                fs.add_file(
                    &dir,
                    &format!("f{file_index}.bin"),
                    ((dir_index + 1) * 100 + file_index) as u64,
                );
            }
            if dir_index % 2 == 0 {
                let sub = fs.add_dir(&dir, "sub");
                fs.add_file(&sub, "leaf.bin", (dir_index * 10) as u64);
            }
        }
        for file_index in 0..6 {
            fs.add_file(&root, &format!("root_{file_index}.txt"), 50);
        }
        (fs, root)
    }

    #[test]
    fn worker_counts_produce_the_same_tree() {
        let (fs, root) = build_fixture();
        let mock = Arc::new(fs);
        let reference = {
            let cancel = Arc::new(AtomicBool::new(false));
            let stats = Arc::new(ScanStats::new());
            let tree = completed(run_scan(&root, &mock, &cancel, &stats, 1));
            canonical(&tree)
        };

        for workers in [0usize, 1, 2, 4, 8] {
            for _ in 0..3 {
                let cancel = Arc::new(AtomicBool::new(false));
                let stats = Arc::new(ScanStats::new());
                let tree = completed(run_scan(&root, &mock, &cancel, &stats, workers));
                assert_eq!(canonical(&tree), reference, "workers {workers}");
                let snap = stats.snapshot();
                assert_eq!(snap.files, 4);
                assert_eq!(snap.folders, 5);
                assert_eq!(snap.bytes, 70000);
                assert!(snap.done && !snap.cancelled);
            }
        }
    }

    #[test]
    fn worker_counts_produce_the_same_tree_for_a_wider_fixture() {
        let (fs, root) = wide_fixture();
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());
        let reference_tree = completed(run_scan(&root, &mock, &cancel, &stats, 1));
        let reference = canonical(&reference_tree);

        // Expected totals from the fixture generator.
        let total_files = 6u64 + (1..=8).sum::<u64>() + 4;
        let total_bytes = 6 * 50
            + (0..8u64).map(|d| ((d + 1) * 100 * (d + 1)) + (0..(d + 1)).sum::<u64>()).sum::<u64>()
            + (0..8u64).step_by(2).map(|d| d * 10).sum::<u64>();
        assert_eq!(reference_tree.summary.files, total_files);
        assert_eq!(reference_tree.root().size, total_bytes);

        for workers in [2usize, 4, 8, 16] {
            for _ in 0..4 {
                let stats = Arc::new(ScanStats::new());
                let tree = completed(run_scan(&root, &mock, &cancel, &stats, workers));
                assert_eq!(canonical(&tree), reference, "workers {workers}");
                let snap = stats.snapshot();
                assert_eq!(snap.files, total_files);
                assert_eq!(snap.bytes, total_bytes);
                assert_eq!(snap.folders, tree.summary.folders);
                assert!(snap.done && !snap.cancelled);
            }
        }
    }

    #[test]
    fn empty_root_completes_with_only_the_root_node() {
        let root = PathBuf::from("empty-root");
        let mut fs = MockFs::new();
        fs.dir(&root);
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let tree = completed(run_scan(&root, &mock, &cancel, &stats, 4));
        assert_eq!(tree.nodes.len(), 1);
        assert_eq!(tree.root().name, "empty-root");
        assert_eq!(tree.root().size, 0);
        assert_eq!(tree.root().own_size, 0);
        assert_eq!(tree.root().direct_files, 0);
        assert!(tree.root().children.is_empty());
        assert_eq!(tree.direct_items(0), Some(0));
        assert_eq!(tree.summary.files, 0);
        assert_eq!(tree.summary.folders, 0);
        assert_eq!(tree.summary.errors, 0);
        let snap = stats.snapshot();
        assert_eq!((snap.files, snap.folders, snap.bytes, snap.errors), (0, 0, 0, 0));
        assert!(snap.done && !snap.cancelled);
    }

    #[test]
    fn children_sort_by_size_desc_then_case_insensitive_name() {
        let root = PathBuf::from("sort-root");
        let mut fs = MockFs::new();
        fs.dir(&root);
        for name in ["beta", "Alpha", "alpha", "Gamma", "delta", "ALPHA"] {
            let dir = fs.add_dir(&root, name);
            let size = if name == "Gamma" { 200 } else { 100 };
            fs.add_file(&dir, "file.bin", size);
        }
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let tree = completed(run_scan(&root, &mock, &cancel, &stats, 4));
        assert_eq!(
            child_names(&tree, 0),
            vec!["Gamma", "ALPHA", "Alpha", "alpha", "beta", "delta"]
        );
        assert_eq!(tree.root().size, 700);
        assert_eq!(tree.summary.folders, 6);
    }

    #[test]
    fn root_read_error_fails_the_scan() {
        let root = PathBuf::from("root");
        let mut fs = MockFs::new();
        fs.error_dir(&root, "access denied");
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());
        stats.files.store(123, Ordering::Relaxed);
        stats.done.store(true, Ordering::Release);
        stats.cancelled.store(true, Ordering::Release);

        let outcome = run_scan(&root, &mock, &cancel, &stats, 4);
        match outcome {
            ScanOutcome::Failed(message) => assert_eq!(message, "access denied"),
            other => panic!("expected Failed, got {other:?}"),
        }
        let snap = stats.snapshot();
        assert!(snap.done);
        assert!(!snap.cancelled);
        assert_eq!(snap.files, 0);
        assert_eq!(snap.folders, 0);
        assert_eq!(snap.bytes, 0);
        assert_eq!(snap.errors, 0);
        assert_eq!(mock.calls(), 1);
    }

    #[test]
    fn missing_root_fails_the_scan() {
        let root = PathBuf::from("does-not-exist");
        let mock = Arc::new(MockFs::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let outcome = run_scan(&root, &mock, &cancel, &stats, 0);
        match outcome {
            ScanOutcome::Failed(message) => assert!(message.contains("not found"), "message {message}"),
            other => panic!("expected Failed, got {other:?}"),
        }
        let snap = stats.snapshot();
        assert!(snap.done && !snap.cancelled);
    }

    #[test]
    fn subdirectory_errors_are_counted_and_scan_completes() {
        let root = PathBuf::from("err-root");
        let mut fs = MockFs::new();
        fs.dir(&root);
        let good = fs.add_dir(&root, "Good");
        fs.add_file(&good, "a.bin", 100);
        let bad_one = fs.add_dir(&root, "BadOne");
        fs.error_dir(&bad_one, "denied one");
        let bad_two = fs.add_dir(&root, "BadTwo");
        fs.error_dir(&bad_two, "denied two");
        let also_good = fs.add_dir(&root, "AlsoGood");
        fs.add_file(&also_good, "b.bin", 200);
        fs.add_file(&root, "root.bin", 50);
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let tree = completed(run_scan(&root, &mock, &cancel, &stats, 4));
        assert_eq!(tree.nodes.len(), 5);
        assert_eq!(tree.root().size, 350);
        assert_eq!(tree.root().own_size, 50);
        assert_eq!(tree.summary.files, 3);
        assert_eq!(tree.summary.folders, 4);
        assert_eq!(tree.summary.errors, 2);
        assert_eq!(
            child_names(&tree, 0),
            vec!["AlsoGood", "Good", "BadOne", "BadTwo"]
        );
        for bad in ["BadOne", "BadTwo"] {
            let bad_node = node(&tree, bad);
            assert_eq!(bad_node.size, 0);
            assert_eq!(bad_node.own_size, 0);
            assert!(bad_node.children.is_empty());
        }
        let snap = stats.snapshot();
        assert_eq!(snap.errors, 2);
        assert_eq!(snap.folders, tree.summary.folders);
        assert_eq!(snap.files, 3);
        assert_eq!(snap.bytes, 350);
        assert!(snap.done && !snap.cancelled);
    }

    #[test]
    fn preset_cancel_returns_cancelled_without_reading() {
        let (fs, root) = build_fixture();
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(true));
        let stats = Arc::new(ScanStats::new());
        stats.files.store(9, Ordering::Relaxed);
        stats.folders.store(9, Ordering::Relaxed);
        stats.bytes.store(9, Ordering::Relaxed);
        stats.errors.store(9, Ordering::Relaxed);
        stats.done.store(true, Ordering::Release);

        let outcome = run_scan(&root, &mock, &cancel, &stats, 4);
        assert!(matches!(outcome, ScanOutcome::Cancelled));
        let snap = stats.snapshot();
        assert!(snap.done);
        assert!(snap.cancelled);
        assert_eq!((snap.files, snap.folders, snap.bytes, snap.errors), (0, 0, 0, 0));
        assert_eq!(mock.calls(), 0);
    }

    #[test]
    fn cancelled_error_on_root_returns_cancelled() {
        let (fs, root) = build_fixture();
        let mock = Arc::new(fs.cancelled_on_call(1));
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let outcome = run_scan(&root, &mock, &cancel, &stats, 4);
        assert!(matches!(outcome, ScanOutcome::Cancelled));
        let snap = stats.snapshot();
        assert!(snap.done && snap.cancelled);
        assert_eq!((snap.files, snap.folders, snap.bytes), (0, 0, 0));
    }

    #[test]
    fn cancel_flag_set_during_root_read_discards_entries() {
        let (fs, root) = build_fixture();
        let cancel = Arc::new(AtomicBool::new(false));
        let mock = Arc::new(fs.cancelling_on_call(Arc::clone(&cancel), 1));
        let stats = Arc::new(ScanStats::new());

        let outcome = run_scan(&root, &mock, &cancel, &stats, 4);
        assert!(matches!(outcome, ScanOutcome::Cancelled));
        let snap = stats.snapshot();
        assert!(snap.done && snap.cancelled);
        assert_eq!((snap.files, snap.folders, snap.bytes), (0, 0, 0));
    }

    #[test]
    fn cancel_during_child_read_stops_queued_work_single_worker() {
        let (fs, root) = build_fixture();
        let cancel = Arc::new(AtomicBool::new(false));
        let mock = Arc::new(fs.cancelling_on_call(Arc::clone(&cancel), 2));
        let stats = Arc::new(ScanStats::new());

        let outcome = run_scan(&root, &mock, &cancel, &stats, 1);
        assert!(matches!(outcome, ScanOutcome::Cancelled));
        let snap = stats.snapshot();
        assert!(snap.done && snap.cancelled);
        // Only the root directory's direct entries were accounted for; the
        // cancelled child and the remaining queued folders were not processed.
        assert_eq!(snap.files, 1);
        assert_eq!(snap.bytes, 3000);
        assert_eq!(snap.folders, 4);
        assert_eq!(mock.calls(), 2);
    }

    #[test]
    fn cancelled_error_on_child_dir_stops_scan_single_worker() {
        let (fs, root) = build_fixture();
        let mock = Arc::new(fs.cancelled_on_call(2));
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let outcome = run_scan(&root, &mock, &cancel, &stats, 1);
        assert!(matches!(outcome, ScanOutcome::Cancelled));
        let snap = stats.snapshot();
        assert!(snap.done && snap.cancelled);
        assert_eq!(snap.files, 1);
        assert_eq!(snap.bytes, 3000);
        assert_eq!(snap.folders, 4);
        assert_eq!(snap.errors, 0);
        assert_eq!(mock.calls(), 2);
    }

    #[test]
    fn cancel_from_another_thread_wakes_blocked_scan() {
        let (fs, root) = build_fixture();
        let alpha_path = root.join("Alpha");
        let (fs, gate) = fs.blocking_on(&alpha_path);
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let cancel_thread = Arc::clone(&cancel);
        let stats_thread = Arc::clone(&stats);
        let mock_thread = Arc::clone(&mock);
        let root_thread = root.clone();
        let handle = std::thread::spawn(move || {
            let fs_arg: Arc<dyn FileSystem> = mock_thread;
            scan(&root_thread, fs_arg, cancel_thread, stats_thread, 3)
        });

        // Wait until a worker is parked inside Alpha's read_dir, then cancel.
        gate.wait_until_entered();
        cancel.store(true, Ordering::SeqCst);
        gate.release();

        let outcome = handle.join().expect("scan thread panicked");
        assert!(matches!(outcome, ScanOutcome::Cancelled));
        let snap = stats.snapshot();
        assert!(snap.done);
        assert!(snap.cancelled);
        assert!(snap.files >= 1);
        // The scan really did get past the root listing before being cancelled.
        assert!(mock.visited().contains(&alpha_path));
    }

    #[test]
    fn panicking_subdirectory_counts_as_error_and_completes() {
        let root = PathBuf::from("panic-root");
        let mut fs = MockFs::new();
        fs.dir(&root);
        let boom = fs.add_dir(&root, "Boom");
        fs.panicking_dir(&boom);
        let good = fs.add_dir(&root, "Good");
        fs.add_file(&good, "ok.bin", 42);
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let tree = completed(run_scan(&root, &mock, &cancel, &stats, 4));
        assert_eq!(tree.summary.errors, 1);
        assert_eq!(tree.summary.files, 1);
        assert_eq!(tree.root().size, 42);
        assert_eq!(node(&tree, "Boom").size, 0);
        let snap = stats.snapshot();
        assert_eq!(snap.errors, 1);
        assert!(snap.done && !snap.cancelled);
    }

    #[test]
    fn panicking_root_fails_scan_without_deadlock() {
        let root = PathBuf::from("panic-root");
        let mut fs = MockFs::new();
        fs.dir(&root);
        fs.panicking_dir(&root);
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let outcome = run_scan(&root, &mock, &cancel, &stats, 4);
        match outcome {
            ScanOutcome::Failed(message) => assert_eq!(message, "mock read_dir panic"),
            other => panic!("expected Failed, got {other:?}"),
        }
        let snap = stats.snapshot();
        assert!(snap.done && !snap.cancelled);
    }

    #[test]
    fn deep_directory_chain_rolls_up_iteratively() {
        let root = PathBuf::from("deep-root");
        let mut fs = MockFs::new();
        fs.dir(&root);
        let mut current = root.clone();
        for index in 0..400 {
            current = fs.add_dir(&current, &format!("level_{index:03}"));
        }
        fs.add_file(&current, "leaf.bin", 1234);
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let tree = completed(run_scan(&root, &mock, &cancel, &stats, 4));
        assert_eq!(tree.nodes.len(), 401);
        assert_eq!(tree.root().size, 1234);
        assert_eq!(tree.root().direct_files, 0);
        assert_eq!(tree.nodes[0].children.len(), 1);

        let mut id = tree.root;
        let mut depth = 0usize;
        while let Some(&child) = tree.nodes[id].children.first() {
            assert_eq!(tree.nodes[child].parent, Some(id));
            assert_eq!(tree.nodes[child].size, 1234);
            depth += 1;
            if depth < 400 {
                assert_eq!(tree.nodes[child].own_size, 0);
                assert_eq!(tree.nodes[child].direct_files, 0);
                assert_eq!(tree.nodes[child].children.len(), 1);
            }
            id = child;
        }
        assert_eq!(depth, 400);
        assert_eq!(tree.nodes[id].name, "level_399");
        assert_eq!(tree.nodes[id].path, current);
        assert_eq!(tree.nodes[id].own_size, 1234);
        assert_eq!(tree.nodes[id].direct_files, 1);
        assert!(tree.nodes[id].children.is_empty());
        assert_eq!(tree.summary.files, 1);
        assert_eq!(tree.summary.folders, 400);
        assert_eq!(tree.summary.errors, 0);
    }

    #[test]
    fn wide_directory_counts_every_file() {
        let root = PathBuf::from("wide-files");
        let mut fs = MockFs::new();
        fs.dir(&root);
        for index in 0..2000 {
            fs.add_file(&root, &format!("file_{index:04}.bin"), 1);
        }
        let sub = fs.add_dir(&root, "sub");
        for index in 0..300 {
            fs.add_file(&sub, &format!("s_{index:03}.bin"), 2);
        }
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let tree = completed(run_scan(&root, &mock, &cancel, &stats, 4));
        assert_eq!(tree.summary.files, 2300);
        assert_eq!(tree.summary.folders, 1);
        assert_eq!(tree.root().own_size, 2000);
        assert_eq!(tree.root().direct_files, 2000);
        assert_eq!(tree.root().size, 2600);
        assert_eq!(tree.nodes[1].own_size, 600);
        assert_eq!(tree.nodes[1].direct_files, 300);
        assert_eq!(tree.direct_items(0), Some(2001));
        let snap = stats.snapshot();
        assert_eq!(snap.files, 2300);
        assert_eq!(snap.bytes, 2600);
        assert_eq!(snap.folders, 1);
        assert!(snap.done && !snap.cancelled);
    }

    #[test]
    fn saturated_sizes_do_not_overflow() {
        let root = PathBuf::from("huge-root");
        let mut fs = MockFs::new();
        fs.dir(&root);
        fs.add_file(&root, "max.bin", u64::MAX);
        fs.add_file(&root, "more.bin", 100);
        let sub = fs.add_dir(&root, "sub");
        fs.add_file(&sub, "extra.bin", 5);
        let mock = Arc::new(fs);
        let cancel = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ScanStats::new());

        let tree = completed(run_scan(&root, &mock, &cancel, &stats, 2));
        assert_eq!(tree.root().own_size, u64::MAX);
        assert_eq!(tree.root().size, u64::MAX);
        assert_eq!(tree.root().direct_files, 2);
        assert_eq!(tree.nodes[1].size, 5);
        assert_eq!(tree.summary.files, 3);
        let snap = stats.snapshot();
        assert_eq!(snap.bytes, u64::MAX);
        assert_eq!(snap.files, 3);
    }
}
