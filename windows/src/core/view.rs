use std::cmp::Ordering;
use std::path::PathBuf;

use crate::core::fs::FsEntry;
use crate::core::model::{NodeId, ScanTree};

#[derive(Clone, Debug)]
pub struct Row {
    /// Some for directory rows, None for direct file rows.
    pub node_id: Option<NodeId>,
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    /// Allocated bytes.
    pub size: u64,
    /// 0..100 share of the selected folder's rolled-up size.
    pub percent: f64,
    /// Direct child count for folders; None for files (shown as a dash).
    pub items: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortColumn {
    Name,
    Size,
    Percent,
    Items,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortState {
    pub column: SortColumn,
    pub dir: SortDir,
}

impl Default for SortState {
    fn default() -> Self {
        Self {
            column: SortColumn::Size,
            dir: SortDir::Desc,
        }
    }
}

fn percent_of(size: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        size as f64 / total as f64 * 100.0
    }
}

/// Build table rows for `folder_id`: direct child folders from the tree plus
/// direct regular files listed by the filesystem. Percent is relative to the
/// selected folder's total size.
pub fn build_rows(tree: &ScanTree, folder_id: NodeId, files: &[FsEntry]) -> Vec<Row> {
    let Some(folder) = tree.node(folder_id) else {
        return Vec::new();
    };
    let total = folder.size;
    let mut rows = Vec::with_capacity(folder.children.len() + files.len());

    for &child_id in &folder.children {
        let Some(child) = tree.node(child_id) else {
            continue;
        };
        rows.push(Row {
            node_id: Some(child_id),
            name: child.name.clone(),
            path: child.path.clone(),
            is_dir: true,
            size: child.size,
            percent: percent_of(child.size, total),
            items: Some(tree.direct_items(child_id).unwrap_or(0)),
        });
    }

    for entry in files {
        if entry.is_dir {
            continue;
        }
        rows.push(Row {
            node_id: None,
            name: entry.name.clone(),
            path: entry.path.clone(),
            is_dir: false,
            size: entry.allocated_size,
            percent: percent_of(entry.allocated_size, total),
            items: None,
        });
    }

    rows
}

/// Case-insensitive name order with the original-case name as tiebreak.
fn cmp_name(a: &Row, b: &Row) -> Ordering {
    let a_lower = a.name.to_lowercase();
    let b_lower = b.name.to_lowercase();
    a_lower
        .cmp(&b_lower)
        .then_with(|| a.name.cmp(&b.name))
}

/// Percent ordering that treats NaN as equal to NaN and below every number.
fn cmp_percent(a: f64, b: f64) -> Ordering {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        (false, false) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
    }
}

fn cmp_primary(a: &Row, b: &Row, column: SortColumn) -> Ordering {
    match column {
        SortColumn::Name => cmp_name(a, b),
        SortColumn::Size => a.size.cmp(&b.size),
        SortColumn::Percent => cmp_percent(a.percent, b.percent),
        SortColumn::Items => a.items.unwrap_or(0).cmp(&b.items.unwrap_or(0)),
    }
}

/// Sort rows by the selected column/direction. Name comparisons are
/// case-insensitive; primary ties always fall back to name ascending.
pub fn sort_rows(rows: &mut [Row], state: SortState) {
    rows.sort_by(|a, b| {
        let primary = cmp_primary(a, b, state.column);
        let ordered = match state.dir {
            SortDir::Asc => primary,
            SortDir::Desc => primary.reverse(),
        };
        if state.column == SortColumn::Name || ordered != Ordering::Equal {
            ordered
        } else {
            cmp_name(a, b)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{ScanNode, ScanSummary};

    fn test_tree() -> ScanTree {
        let node = |name: &str, path: &str, parent, size, own_size, direct_files, children| ScanNode {
            name: name.to_string(),
            path: PathBuf::from(path),
            parent,
            size,
            own_size,
            direct_files,
            children,
        };
        // root (0): own 150 bytes / 1 file, children Alpha (600), Beta (250), Gamma (0)
        // Alpha (1): own 100 bytes / 1 file, child nested (500)
        // Beta (2): own 250 bytes / 1 file, no children
        // Gamma (3): empty directory with an empty child folder
        // nested (4): own 500 bytes / 2 files
        // child (5): empty folder inside Gamma
        ScanTree {
            nodes: vec![
                node("root", "/root", None, 1000, 150, 1, vec![1, 2, 3]),
                node("Alpha", "/root/Alpha", Some(0), 600, 100, 1, vec![4]),
                node("Beta", "/root/Beta", Some(0), 250, 250, 1, vec![]),
                node("Gamma", "/root/Gamma", Some(0), 0, 0, 0, vec![5]),
                node("nested", "/root/Alpha/nested", Some(1), 500, 500, 2, vec![]),
                node("child", "/root/Gamma/child", Some(3), 0, 0, 0, vec![]),
            ],
            root: 0,
            summary: ScanSummary::default(),
        }
    }

    #[test]
    fn build_rows_lists_folder_children_then_files() {
        let tree = test_tree();
        let files = vec![
            FsEntry::file("root.txt", PathBuf::from("/root/root.txt"), 150),
            FsEntry::dir("IgnoredDir", PathBuf::from("/root/IgnoredDir"), true),
            FsEntry::file("zero.bin", PathBuf::from("/root/zero.bin"), 0),
        ];
        let rows = build_rows(&tree, 0, &files);
        assert_eq!(rows.len(), 5);

        // Direct child folders keep tree order (build_rows does not sort).
        assert_eq!(rows[0].node_id, Some(1));
        assert_eq!(rows[0].name, "Alpha");
        assert_eq!(rows[0].path, PathBuf::from("/root/Alpha"));
        assert!(rows[0].is_dir);
        assert_eq!(rows[0].size, 600);
        assert_eq!(rows[0].percent, 60.0);
        assert_eq!(rows[0].items, Some(2)); // nested folder + direct file

        assert_eq!(rows[1].node_id, Some(2));
        assert_eq!(rows[1].name, "Beta");
        assert_eq!(rows[1].size, 250);
        assert_eq!(rows[1].percent, 25.0);
        assert_eq!(rows[1].items, Some(1));

        assert_eq!(rows[2].node_id, Some(3));
        assert_eq!(rows[2].name, "Gamma");
        assert_eq!(rows[2].size, 0);
        assert_eq!(rows[2].percent, 0.0);
        assert_eq!(rows[2].items, Some(1));

        // Regular files follow, directory entries in `files` are ignored.
        assert_eq!(rows[3].node_id, None);
        assert_eq!(rows[3].name, "root.txt");
        assert_eq!(rows[3].path, PathBuf::from("/root/root.txt"));
        assert!(!rows[3].is_dir);
        assert_eq!(rows[3].size, 150);
        assert!((rows[3].percent - 15.0).abs() < 1e-12);
        assert_eq!(rows[3].items, None);

        assert_eq!(rows[4].node_id, None);
        assert_eq!(rows[4].name, "zero.bin");
        assert_eq!(rows[4].size, 0);
        assert_eq!(rows[4].percent, 0.0);
        assert_eq!(rows[4].items, None);
    }

    #[test]
    fn build_rows_zero_size_folder_yields_zero_percent_not_nan() {
        let tree = test_tree();
        let files = vec![FsEntry::file("f.bin", PathBuf::from("/root/Gamma/f.bin"), 0)];
        let rows = build_rows(&tree, 3, &files);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].node_id, Some(5));
        assert_eq!(rows[0].name, "child");
        assert_eq!(rows[0].items, Some(0));
        assert_eq!(rows[0].percent, 0.0);
        assert_eq!(rows[1].name, "f.bin");
        assert_eq!(rows[1].percent, 0.0);
        assert!(rows.iter().all(|row| !row.percent.is_nan()));
    }

    #[test]
    fn build_rows_invalid_folder_returns_empty() {
        let tree = test_tree();
        let files = vec![FsEntry::file("a", PathBuf::from("/root/a"), 10)];
        assert!(build_rows(&tree, 999, &files).is_empty());
        assert!(build_rows(&tree, usize::MAX, &files).is_empty());
    }

    #[test]
    fn build_rows_leaf_folder_without_files_is_empty() {
        let tree = test_tree();
        assert!(build_rows(&tree, 2, &[]).is_empty());
    }

    fn row(node_id: Option<NodeId>, name: &str, size: u64, percent: f64, items: Option<u64>) -> Row {
        Row {
            node_id,
            name: name.to_string(),
            path: PathBuf::from(format!("/root/{name}")),
            is_dir: node_id.is_some(),
            size,
            percent,
            items,
        }
    }

    fn names(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.name.as_str()).collect()
    }

    fn sample_rows() -> Vec<Row> {
        vec![
            row(Some(1), "beta", 300, 30.0, Some(2)),
            row(None, "alpha.txt", 500, 50.0, None),
            row(Some(2), "Alpha", 300, 30.0, Some(4)),
            row(Some(3), "gamma", 200, 20.0, Some(1)),
            row(None, "Zeta.bin", 100, 10.0, None),
            row(Some(4), "delta", 300, 30.0, Some(0)),
        ]
    }

    #[test]
    fn default_sort_is_size_descending_with_name_fallback() {
        let mut rows = sample_rows();
        sort_rows(&mut rows, SortState::default());
        // 500; then the 300-byte group falls back to name ascending (case-insensitive,
        // raw name as tiebreak); then 200; then 100.
        assert_eq!(
            names(&rows),
            vec!["alpha.txt", "Alpha", "beta", "delta", "gamma", "Zeta.bin"]
        );
    }

    #[test]
    fn size_ascending_uses_ascending_name_fallback() {
        let mut rows = sample_rows();
        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Size,
                dir: SortDir::Asc,
            },
        );
        assert_eq!(
            names(&rows),
            vec!["Zeta.bin", "gamma", "Alpha", "beta", "delta", "alpha.txt"]
        );
    }

    #[test]
    fn name_sort_is_case_insensitive_in_both_directions() {
        let mut asc = sample_rows();
        sort_rows(
            &mut asc,
            SortState {
                column: SortColumn::Name,
                dir: SortDir::Asc,
            },
        );
        assert_eq!(
            names(&asc),
            vec!["Alpha", "alpha.txt", "beta", "delta", "gamma", "Zeta.bin"]
        );

        let mut desc = sample_rows();
        sort_rows(
            &mut desc,
            SortState {
                column: SortColumn::Name,
                dir: SortDir::Desc,
            },
        );
        assert_eq!(
            names(&desc),
            vec!["Zeta.bin", "gamma", "delta", "beta", "alpha.txt", "Alpha"]
        );
    }

    #[test]
    fn name_ties_break_on_original_case() {
        let mut rows = vec![
            row(Some(1), "alpha", 10, 10.0, Some(0)),
            row(Some(2), "Alpha", 20, 20.0, Some(0)),
            row(Some(3), "ALPHA", 30, 30.0, Some(0)),
            row(Some(4), "beta", 40, 40.0, Some(0)),
        ];
        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Name,
                dir: SortDir::Asc,
            },
        );
        assert_eq!(names(&rows), vec!["ALPHA", "Alpha", "alpha", "beta"]);

        let mut rows = vec![
            row(Some(1), "alpha", 10, 10.0, Some(0)),
            row(Some(2), "Alpha", 20, 20.0, Some(0)),
            row(Some(3), "ALPHA", 30, 30.0, Some(0)),
            row(Some(4), "beta", 40, 40.0, Some(0)),
        ];
        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Name,
                dir: SortDir::Desc,
            },
        );
        assert_eq!(names(&rows), vec!["beta", "alpha", "Alpha", "ALPHA"]);
    }

    #[test]
    fn percent_sort_orders_by_percent_with_name_fallback() {
        let mut rows = vec![
            row(None, "b.txt", 0, 50.0, None),
            row(None, "a.txt", 0, 10.0, None),
            row(None, "c.txt", 0, 50.0, None),
            row(None, "d.txt", 0, 25.0, None),
        ];
        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Percent,
                dir: SortDir::Desc,
            },
        );
        assert_eq!(names(&rows), vec!["b.txt", "c.txt", "d.txt", "a.txt"]);

        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Percent,
                dir: SortDir::Asc,
            },
        );
        assert_eq!(names(&rows), vec!["a.txt", "d.txt", "b.txt", "c.txt"]);
    }

    #[test]
    fn percent_sort_handles_nan_deterministically() {
        let mut rows = vec![
            row(None, "high.txt", 0, 80.0, None),
            row(None, "nan-b.txt", 0, f64::NAN, None),
            row(None, "low.txt", 0, 20.0, None),
            row(None, "nan-a.txt", 0, f64::NAN, None),
        ];
        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Percent,
                dir: SortDir::Desc,
            },
        );
        assert_eq!(
            names(&rows),
            vec!["high.txt", "low.txt", "nan-a.txt", "nan-b.txt"]
        );

        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Percent,
                dir: SortDir::Asc,
            },
        );
        assert_eq!(
            names(&rows),
            vec!["nan-a.txt", "nan-b.txt", "low.txt", "high.txt"]
        );
    }

    #[test]
    fn items_sort_treats_files_as_zero() {
        let mut rows = vec![
            row(None, "file.txt", 500, 50.0, None),
            row(Some(1), "two", 10, 1.0, Some(2)),
            row(Some(2), "zero", 20, 2.0, Some(0)),
            row(Some(3), "ten", 5, 0.5, Some(10)),
        ];
        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Items,
                dir: SortDir::Desc,
            },
        );
        // 10, 2, then the zero group (folder "zero" and file with None) by name.
        assert_eq!(names(&rows), vec!["ten", "two", "file.txt", "zero"]);

        sort_rows(
            &mut rows,
            SortState {
                column: SortColumn::Items,
                dir: SortDir::Asc,
            },
        );
        // Files (None -> 0) and "zero" tie on 0 and fall back to name ascending.
        assert_eq!(names(&rows), vec!["file.txt", "zero", "two", "ten"]);
    }

    #[test]
    fn primary_ties_always_fall_back_to_name_ascending() {
        // Even in descending order, equal sizes order by name ascending.
        let mut rows = vec![
            row(None, "zebra", 100, 10.0, None),
            row(None, "Apple", 100, 10.0, None),
            row(None, "apple", 100, 10.0, None),
            row(None, "banana", 100, 10.0, None),
        ];
        for dir in [SortDir::Asc, SortDir::Desc] {
            sort_rows(
                &mut rows,
                SortState {
                    column: SortColumn::Size,
                    dir,
                },
            );
            assert_eq!(names(&rows), vec!["Apple", "apple", "banana", "zebra"]);
        }
    }

    #[test]
    fn sorting_is_deterministic_for_any_input_permutation() {
        let base = sample_rows();
        let mut expected = base.clone();
        sort_rows(&mut expected, SortState::default());
        let expected_names = names(&expected);
        let expected_ids: Vec<Option<NodeId>> = expected.iter().map(|r| r.node_id).collect();

        // Rotations and reversals exercise many different input orders.
        for shift in 0..base.len() {
            let mut shuffled: Vec<Row> = base.iter().cloned().collect();
            shuffled.rotate_left(shift);
            if shift % 2 == 1 {
                shuffled.reverse();
            }
            sort_rows(&mut shuffled, SortState::default());
            assert_eq!(names(&shuffled), expected_names, "shift {shift}");
            let ids: Vec<Option<NodeId>> = shuffled.iter().map(|r| r.node_id).collect();
            assert_eq!(ids, expected_ids, "shift {shift}");
        }

        // Also for every other column and direction.
        for column in [SortColumn::Name, SortColumn::Size, SortColumn::Percent, SortColumn::Items] {
            for dir in [SortDir::Asc, SortDir::Desc] {
                let state = SortState { column, dir };
                let mut reference = base.clone();
                sort_rows(&mut reference, state);
                let reference_names = names(&reference);
                for shift in 0..base.len() {
                    let mut shuffled = base.clone();
                    shuffled.rotate_left(shift);
                    sort_rows(&mut shuffled, state);
                    assert_eq!(names(&shuffled), reference_names, "{column:?} {dir:?} shift {shift}");
                }
            }
        }
    }
}
