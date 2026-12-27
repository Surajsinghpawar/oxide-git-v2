use crate::models::CommitRow;

/// Single edge segment drawn inside a commit row's graph gutter.
/// Packed to 8 bytes (vs 32 bytes with `usize`) to keep 200k-commit RAM low.
#[derive(Debug, Clone, Copy)]
pub struct GraphEdge {
    pub from_lane: u16,
    pub to_lane: u16,
    pub color_idx: u16,
    pub is_top_half: bool,
}

#[derive(Debug, Clone)]
pub struct GraphRow {
    pub lane: u16,
    pub color_idx: u16,
    pub max_lanes: u16,
    pub edges: Box<[GraphEdge]>,
    pub has_parent: bool,
    pub has_child: bool,
}

/// Incremental commit graph builder so 200k-commit histories can build lanes
/// on the streaming worker thread without cloning `Vec<CommitRow>`.
pub struct GraphBuilder {
    active: Vec<Option<(String, usize)>>,
    next_color: usize,
    pub max_lanes: usize,
}

impl Default for GraphBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl GraphBuilder {
    pub fn new() -> Self {
        Self {
            active: Vec::new(),
            next_color: 0,
            max_lanes: 1,
        }
    }

    pub fn push_batch(&mut self, commits: &[CommitRow], out: &mut Vec<GraphRow>) {
        out.reserve(commits.len());
        let mut edges_buf: Vec<GraphEdge> = Vec::with_capacity(8);
        let mut matching_lanes: Vec<usize> = Vec::with_capacity(4);

        for commit in commits {
            edges_buf.clear();
            matching_lanes.clear();

            for (idx, slot) in self.active.iter().enumerate() {
                if let Some((hash, _)) = slot {
                    if hash == &commit.hash {
                        matching_lanes.push(idx);
                    }
                }
            }

            let (lane, color_idx, has_child) = if let Some(&first_lane) = matching_lanes.first() {
                let col = self.active[first_lane].as_ref().unwrap().1;
                (first_lane, col, true)
            } else {
                let idx = if let Some(pos) = self.active.iter().position(|s| s.is_none()) {
                    pos
                } else {
                    self.active.push(None);
                    self.active.len() - 1
                };
                let col = self.next_color;
                self.next_color = self.next_color.wrapping_add(1);
                (idx, col, false)
            };

            let prev_len = self.active.len();
            for (idx, slot) in self.active.iter().enumerate() {
                if let Some((_, col)) = slot {
                    let to_lane = if matching_lanes.contains(&idx) {
                        lane
                    } else {
                        idx
                    };
                    edges_buf.push(GraphEdge {
                        from_lane: idx.min(u16::MAX as usize) as u16,
                        to_lane: to_lane.min(u16::MAX as usize) as u16,
                        color_idx: (*col & 0xffff) as u16,
                        is_top_half: true,
                    });
                }
            }

            for &m in &matching_lanes {
                self.active[m] = None;
            }

            let has_parent = !commit.parents.is_empty();
            let mut connected_to = vec![false; self.active.len()];
            if let Some(first_parent) = commit.parents.first() {
                if let Some(existing) = self
                    .active
                    .iter()
                    .position(|slot| slot.as_ref().is_some_and(|(h, _)| h == first_parent))
                {
                    if existing < connected_to.len() {
                        connected_to[existing] = true;
                    }
                    edges_buf.push(GraphEdge {
                        from_lane: lane.min(u16::MAX as usize) as u16,
                        to_lane: existing.min(u16::MAX as usize) as u16,
                        color_idx: (color_idx & 0xffff) as u16,
                        is_top_half: false,
                    });
                } else {
                    self.active[lane] = Some((first_parent.clone(), color_idx));
                    if lane < connected_to.len() {
                        connected_to[lane] = true;
                    }
                    edges_buf.push(GraphEdge {
                        from_lane: lane.min(u16::MAX as usize) as u16,
                        to_lane: lane.min(u16::MAX as usize) as u16,
                        color_idx: (color_idx & 0xffff) as u16,
                        is_top_half: false,
                    });
                }
            }

            for extra_parent in commit.parents.iter().skip(1) {
                if let Some(existing) = self
                    .active
                    .iter()
                    .position(|slot| slot.as_ref().is_some_and(|(h, _)| h == extra_parent))
                {
                    let col = self.active[existing].as_ref().unwrap().1;
                    if existing < connected_to.len() {
                        connected_to[existing] = true;
                    }
                    edges_buf.push(GraphEdge {
                        from_lane: lane.min(u16::MAX as usize) as u16,
                        to_lane: existing.min(u16::MAX as usize) as u16,
                        color_idx: (col & 0xffff) as u16,
                        is_top_half: false,
                    });
                } else {
                    let new_lane = if let Some(pos) = self.active.iter().position(|s| s.is_none()) {
                        pos
                    } else {
                        self.active.push(None);
                        connected_to.push(false);
                        self.active.len() - 1
                    };
                    let col = self.next_color;
                    self.next_color = self.next_color.wrapping_add(1);
                    self.active[new_lane] = Some((extra_parent.clone(), col));
                    if new_lane < connected_to.len() {
                        connected_to[new_lane] = true;
                    }
                    edges_buf.push(GraphEdge {
                        from_lane: lane.min(u16::MAX as usize) as u16,
                        to_lane: new_lane.min(u16::MAX as usize) as u16,
                        color_idx: (col & 0xffff) as u16,
                        is_top_half: false,
                    });
                }
            }

            for (idx, slot) in self.active.iter().enumerate() {
                if idx == lane {
                    continue;
                }
                if let Some((_, col)) = slot {
                    if !connected_to.get(idx).copied().unwrap_or(false) {
                        let idx_u16 = idx.min(u16::MAX as usize) as u16;
                        edges_buf.push(GraphEdge {
                            from_lane: idx_u16,
                            to_lane: idx_u16,
                            color_idx: (*col & 0xffff) as u16,
                            is_top_half: false,
                        });
                    }
                }
            }

            while self.active.last().is_some_and(|s| s.is_none()) {
                self.active.pop();
            }

            let row_max = prev_len.max(self.active.len()).max(lane + 1);
            if row_max > self.max_lanes {
                self.max_lanes = row_max;
            }
            out.push(GraphRow {
                lane: lane.min(u16::MAX as usize) as u16,
                color_idx: (color_idx & 0xffff) as u16,
                max_lanes: row_max.min(u16::MAX as usize) as u16,
                edges: edges_buf.clone().into_boxed_slice(),
                has_parent,
                has_child,
            });
        }
    }
}

/// Computes commit graph lanes and edges for a topologically ordered commit list.
/// Reused from the original OxideGit `src/graph.rs` (zero UI dependency).
pub fn compute_graph(commits: &[CommitRow]) -> Vec<GraphRow> {
    let mut b = GraphBuilder::new();
    let mut rows = Vec::with_capacity(commits.len());
    b.push_batch(commits, &mut rows);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(h: &str, parents: Vec<&str>) -> CommitRow {
        CommitRow {
            hash: h.to_string(),
            short_hash: h[..h.len().min(7)].to_string(),
            author: "A".to_string(),
            email: "a@b".to_string(),
            timestamp: 0,
            relative_time: "now".to_string(),
            subject: "msg".to_string(),
            refs: String::new(),
            refs_list: Vec::new(),
            parents: parents.into_iter().map(|s| s.to_string()).collect(),
            parent_count: 1,
        }
    }

    #[test]
    fn computes_merge_lanes() {
        let commits = vec![
            mk("c4", vec!["c3", "c2"]),
            mk("c3", vec!["c1"]),
            mk("c2", vec!["c1"]),
            mk("c1", vec![]),
        ];
        let g = compute_graph(&commits);
        assert_eq!(g.len(), 4);
        assert!(g[0].max_lanes >= 2);
        assert_eq!(g[3].has_parent, false);
    }
}
