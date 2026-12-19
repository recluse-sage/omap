use std::path::Path;
use std::path::PathBuf;

pub type NodeId = usize;

/// Directory node stored in the scan tree. Direct files are not stored as nodes;
/// their sizes are folded into `own_size`/`direct_files`.
#[derive(Clone, Debug)]
pub struct ScanNode {
    pub name: String,
    pub path: PathBuf,
    pub parent: Option<NodeId>,
    /// Rolled-up allocated bytes for this directory and everything below it.
    pub size: u64,
    /// Allocated bytes of direct regular files in this directory.
    pub own_size: u64,
    /// Number of direct regular files in this directory.
    pub direct_files: u64,
    /// Direct child directory nodes, sorted by size descending then name ascending.
    pub children: Vec<NodeId>,
}

#[derive(Clone, Debug, Default)]
pub struct ScanSummary {
    pub files: u64,
    /// Directory count excluding the root.
    pub folders: u64,
    pub errors: u64,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug)]
pub struct ScanTree {
    pub nodes: Vec<ScanNode>,
    pub root: NodeId,
    pub summary: ScanSummary,
}

impl ScanTree {
    pub fn root(&self) -> &ScanNode {
        &self.nodes[self.root]
    }

    pub fn node(&self, id: NodeId) -> Option<&ScanNode> {
        self.nodes.get(id)
    }

    pub fn path(&self, id: NodeId) -> Option<&Path> {
        self.nodes.get(id).map(|node| node.path.as_path())
    }

    /// Direct children count shown in the "Items" column for folder rows.
    pub fn direct_items(&self, folder_id: NodeId) -> Option<u64> {
        self.nodes
            .get(folder_id)
            .map(|node| node.direct_files + node.children.len() as u64)
    }
}
