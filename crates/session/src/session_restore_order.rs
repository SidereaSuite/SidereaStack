//! The order a session's windows are restored in (Swift: `SessionRestoreOrder.swift`). An edit project that combines its image with
//! a second one resolves that reference while its steps are replayed, so the window it points at has to be open by then.
//!
//! Not ported: `nodes(of:)`, which reads the nodes from the edit projects of a session (SIDEREA-250).

use stack_core::ImageReference;

/// What the restore order needs to know about one window of a session before it is opened: how the other windows can point at its
/// image, and which images its own edit project points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRestoreNode {
    /// How the image is named in the app (the window title, else the name of its file).
    pub title: Option<String>,
    /// The file the image is opened from; `None` for an image without one (a stack).
    pub path: Option<String>,
    /// The images its edit project combines with, by the reference stored in the file.
    pub references: Vec<ImageReference>,
}

/// One open image a reference can point at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageCandidate {
    /// How the image is named in the app (the window title, else the name of its file).
    pub title: String,
    /// The file the image comes from; `None` for an image without one.
    pub path: Option<String>,
}

/// How a reference lines up with the open images (Swift: `ImageReference.Match`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageMatch {
    /// The index in the candidates of the one image the reference points at.
    Found(usize),
    /// More than one candidate fits at the stage that decides (the same file, the same title): none is guessed.
    Ambiguous,
    Missing,
}

/// The image a reference points at: the one open image with the same file path, else with the same title; more than one hit at the
/// stage that decides is ambiguous, never a guess. (Swift: `ImageReference.match(among:)`, without the runtime document identity a
/// file does not hold; an app that has one checks it first.)
pub fn match_reference(reference: &ImageReference, candidates: &[ImageCandidate]) -> ImageMatch {
    fn decision(hits: &[usize]) -> Option<ImageMatch> {
        match hits {
            [] => None,
            [one] => Some(ImageMatch::Found(*one)),
            _ => Some(ImageMatch::Ambiguous),
        }
    }
    if let Some(path) = &reference.path {
        let hits: Vec<usize> = (0..candidates.len())
            .filter(|&index| candidates[index].path.as_deref() == Some(path.as_str()))
            .collect();
        if let Some(decided) = decision(&hits) {
            return decided;
        }
    }
    let hits: Vec<usize> = (0..candidates.len())
        .filter(|&index| candidates[index].title == reference.title)
        .collect();
    decision(&hits).unwrap_or(ImageMatch::Missing)
}

/// The node a reference points at, `None` when it points at none or at several.
fn target_of(reference: &ImageReference, nodes: &[SessionRestoreNode]) -> Option<usize> {
    let candidates: Vec<ImageCandidate> = nodes
        .iter()
        .map(|node| ImageCandidate {
            title: node.title.clone().unwrap_or_default(),
            path: node.path.clone(),
        })
        .collect();
    match match_reference(reference, &candidates) {
        ImageMatch::Found(index) => Some(index),
        ImageMatch::Ambiguous | ImageMatch::Missing => None,
    }
}

/// Indices into `nodes`, each node after the nodes its references point at, otherwise in the saved order. A reference that points at
/// no node, at more than one (ambiguous) or at the node itself adds no dependency, and among nodes that wait for each other (a
/// cycle) the saved order decides.
pub fn restore_order(nodes: &[SessionRestoreNode]) -> Vec<usize> {
    let dependencies: Vec<Vec<usize>> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            node.references
                .iter()
                .filter_map(|reference| target_of(reference, nodes))
                .filter(|target| *target != index)
                .collect()
        })
        .collect();
    let mut placed: Vec<usize> = Vec::new();
    let mut remaining: Vec<usize> = (0..nodes.len()).collect();
    while !remaining.is_empty() {
        // The first one whose dependencies are all placed; in a cycle none is, so the first one goes.
        let position = remaining
            .iter()
            .position(|index| {
                dependencies[*index]
                    .iter()
                    .all(|dependency| placed.contains(dependency))
            })
            .unwrap_or(0);
        placed.push(remaining.remove(position));
    }
    placed
}
