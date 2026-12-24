/*
 * This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not
 * distributed with this file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */
//! How the terminals of a session share its area: a binary tree of splits.
//!
//! The tree knows nothing about widgets, so everything here is testable.

use gtk::Orientation;

/// Keeps a pane from being squeezed out completely by a broken file.
const MIN_RATIO: f64 = 0.01;

#[derive(Debug, Clone, PartialEq)]
pub enum Node<T> {
    Leaf(T),
    Split(Box<Split<T>>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Split<T> {
    /// Horizontal puts the children side by side, as in GtkPaned.
    pub orientation: Orientation,
    /// Size of the first child divided by the size of the split.
    ratio: f64,
    pub first: Node<T>,
    pub second: Node<T>,
}

/// Way to a split from the root: false for the first child, true for the second.
pub type Path = Vec<bool>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Handle {
    pub path: Path,
    pub orientation: Orientation,
    pub rect: Rect,
    /// Area of the whole split that the handle divides.
    pub area: Rect,
}

#[derive(Debug, PartialEq)]
pub struct Arrangement<T> {
    pub panes: Vec<(T, Rect)>,
    pub handles: Vec<Handle>,
}

impl Side {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "left" => Self::Left,
            "right" => Self::Right,
            "up" => Self::Up,
            "down" => Self::Down,
            _ => return None,
        })
    }

    /// The side of a pane a point belongs to, when divided along its diagonals.
    pub fn at_point(x: f64, y: f64, width: f64, height: f64) -> Self {
        let dx = x / width.max(1.0) - 0.5;
        let dy = y / height.max(1.0) - 0.5;
        match (dx.abs() >= dy.abs(), dx < 0.0, dy < 0.0) {
            (true, true, _) => Self::Left,
            (true, false, _) => Self::Right,
            (false, _, true) => Self::Up,
            (false, _, false) => Self::Down,
        }
    }

    pub fn orientation(self) -> Orientation {
        match self {
            Self::Left | Self::Right => Orientation::Horizontal,
            Self::Up | Self::Down => Orientation::Vertical,
        }
    }

    pub fn is_before(self) -> bool {
        matches!(self, Self::Left | Self::Up)
    }
}

impl Rect {
    pub fn size(&self, orientation: Orientation) -> i32 {
        match orientation {
            Orientation::Horizontal => self.width,
            _ => self.height,
        }
    }

    /// Cuts the area into two parts with a gap between them.
    fn divide(&self, orientation: Orientation, first: i32, gap: i32) -> (Rect, Rect, Rect) {
        let rest = (self.size(orientation) - first - gap).max(0);
        match orientation {
            Orientation::Horizontal => (
                Rect {
                    width: first,
                    ..*self
                },
                Rect {
                    x: self.x + first,
                    width: gap,
                    ..*self
                },
                Rect {
                    x: self.x + first + gap,
                    width: rest,
                    ..*self
                },
            ),
            _ => (
                Rect {
                    height: first,
                    ..*self
                },
                Rect {
                    y: self.y + first,
                    height: gap,
                    ..*self
                },
                Rect {
                    y: self.y + first + gap,
                    height: rest,
                    ..*self
                },
            ),
        }
    }

    /// The half of this area on one side.
    pub fn half(&self, side: Side) -> Rect {
        let orientation = side.orientation();
        let (first, _, second) = self.divide(orientation, self.size(orientation) / 2, 0);
        if side.is_before() { first } else { second }
    }
}

impl<T> Split<T> {
    pub fn new(orientation: Orientation, ratio: f64, first: Node<T>, second: Node<T>) -> Self {
        let mut split = Self {
            orientation,
            ratio: 0.5,
            first,
            second,
        };
        split.set_ratio(ratio);
        split
    }

    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    pub fn set_ratio(&mut self, ratio: f64) {
        self.ratio = if ratio.is_finite() {
            ratio.clamp(MIN_RATIO, 1.0 - MIN_RATIO)
        } else {
            0.5
        };
    }
}

impl<T: Clone + PartialEq> Node<T> {
    pub fn split(orientation: Orientation, ratio: f64, first: Node<T>, second: Node<T>) -> Self {
        Self::Split(Box::new(Split::new(orientation, ratio, first, second)))
    }

    pub fn leaves(&self) -> Vec<T> {
        match self {
            Self::Leaf(leaf) => vec![leaf.clone()],
            Self::Split(split) => {
                let mut leaves = split.first.leaves();
                leaves.extend(split.second.leaves());
                leaves
            }
        }
    }

    /// Same shape with other leaves. The first error stops it.
    pub fn try_map<U, E>(&self, f: &mut impl FnMut(&T) -> Result<U, E>) -> Result<Node<U>, E> {
        Ok(match self {
            Self::Leaf(leaf) => Node::Leaf(f(leaf)?),
            Self::Split(split) => Node::Split(Box::new(Split {
                orientation: split.orientation,
                ratio: split.ratio,
                first: split.first.try_map(f)?,
                second: split.second.try_map(f)?,
            })),
        })
    }

    /// Splits the pane `at` in half and puts `new` on one side of it.
    pub fn insert(&mut self, at: &T, new: T, side: Side) -> bool {
        match self {
            Self::Leaf(leaf) if leaf == at => {
                let (old, new) = (Self::Leaf(leaf.clone()), Self::Leaf(new));
                let (first, second) = if side.is_before() {
                    (new, old)
                } else {
                    (old, new)
                };
                *self = Self::split(side.orientation(), 0.5, first, second);
                true
            }
            Self::Leaf(_) => false,
            Self::Split(split) => {
                split.first.insert(at, new.clone(), side) || split.second.insert(at, new, side)
            }
        }
    }

    /// Removes a leaf; its sibling takes over the space. None if it was the last.
    pub fn without(self, leaf: &T) -> Option<Self> {
        match self {
            Self::Leaf(l) if l == *leaf => None,
            Self::Leaf(_) => Some(self),
            Self::Split(split) => {
                let Split {
                    orientation,
                    ratio,
                    first,
                    second,
                } = *split;
                match (first.without(leaf), second.without(leaf)) {
                    (Some(first), Some(second)) => {
                        Some(Self::split(orientation, ratio, first, second))
                    }
                    (first, second) => first.or(second),
                }
            }
        }
    }

    fn path_to(&self, leaf: &T) -> Option<Path> {
        match self {
            Self::Leaf(l) => (l == leaf).then(Vec::new),
            Self::Split(split) => [(false, &split.first), (true, &split.second)]
                .into_iter()
                .find_map(|(step, child)| {
                    let mut path = child.path_to(leaf)?;
                    path.insert(0, step);
                    Some(path)
                }),
        }
    }

    pub fn split_at(&mut self, path: &[bool]) -> Option<&mut Split<T>> {
        let Self::Split(split) = self else {
            return None;
        };
        match path {
            [] => Some(split),
            [false, rest @ ..] => split.first.split_at(rest),
            [true, rest @ ..] => split.second.split_at(rest),
        }
    }

    /// Path of the innermost split around a leaf that divides in this direction.
    pub fn enclosing_split(&mut self, leaf: &T, orientation: Orientation) -> Option<Path> {
        let mut path = self.path_to(leaf)?;
        while path.pop().is_some() {
            if self.split_at(&path)?.orientation == orientation {
                return Some(path);
            }
        }
        None
    }

    /// Gives all panes in a row (or column) the same size. The row is made of
    /// the split at `path` and all directly connected splits in its direction.
    pub fn even_out(&mut self, path: &[bool]) {
        let Some(orientation) = self.split_at(path).map(|s| s.orientation) else {
            return;
        };
        let mut top = path;
        while let Some((_, parent)) = top.split_last() {
            if self.split_at(parent).map(|s| s.orientation) != Some(orientation) {
                break;
            }
            top = parent;
        }
        if let Some(split) = self.split_at(top) {
            split.even_out(orientation);
        }
    }

    /// Smallest or natural size along one direction, from the sizes of the panes.
    pub fn measure(&self, along: Orientation, gap: i32, pane: &impl Fn(&T) -> i32) -> i32 {
        match self {
            Self::Leaf(leaf) => pane(leaf),
            Self::Split(split) => {
                let first = split.first.measure(along, gap, pane);
                let second = split.second.measure(along, gap, pane);
                if split.orientation == along {
                    first + gap + second
                } else {
                    first.max(second)
                }
            }
        }
    }

    /// Places all panes and the handles between them. No pane gets smaller than
    /// its minimum as long as the area has room for all of them.
    pub fn arrange(
        &self,
        area: Rect,
        gap: i32,
        minimum: &impl Fn(&T, Orientation) -> i32,
    ) -> Arrangement<T> {
        let mut result = Arrangement {
            panes: Vec::new(),
            handles: Vec::new(),
        };
        self.arrange_into(area, gap, minimum, &mut Vec::new(), &mut result);
        result
    }

    fn arrange_into(
        &self,
        area: Rect,
        gap: i32,
        minimum: &impl Fn(&T, Orientation) -> i32,
        path: &mut Path,
        result: &mut Arrangement<T>,
    ) {
        let split = match self {
            Self::Leaf(leaf) => return result.panes.push((leaf.clone(), area)),
            Self::Split(split) => split,
        };
        let along = split.orientation;
        let size = area.size(along);
        let min = |node: &Self| node.measure(along, gap, &|leaf| minimum(leaf, along));
        let wanted = (f64::from(size) * split.ratio).round() as i32;
        let first = wanted
            .min(size - gap - min(&split.second))
            .max(min(&split.first));
        let (first, handle, second) = area.divide(along, first, gap);
        result.handles.push(Handle {
            path: path.clone(),
            orientation: along,
            rect: handle,
            area,
        });
        for (step, child, rect) in [(false, &split.first, first), (true, &split.second, second)] {
            path.push(step);
            child.arrange_into(rect, gap, minimum, path, result);
            path.pop();
        }
    }
}

impl<T> Split<T> {
    /// Returns the number of panes in a row below this split.
    fn even_out(&mut self, orientation: Orientation) -> usize {
        fn count<T>(node: &mut Node<T>, orientation: Orientation) -> usize {
            match node {
                Node::Split(split) if split.orientation == orientation => {
                    split.even_out(orientation)
                }
                _ => 1,
            }
        }
        let first = count(&mut self.first, orientation);
        let second = count(&mut self.second, orientation);
        self.set_ratio(first as f64 / (first + second) as f64);
        first + second
    }
}

/// The next pane in a direction, looking from near the top left corner of the
/// current one, as Tilix does.
pub fn neighbor<T: Clone + PartialEq>(
    panes: &[(T, Rect)],
    current: &T,
    direction: Side,
) -> Option<T> {
    const INSET: i32 = 5;
    let (_, from) = panes.iter().find(|(pane, _)| pane == current)?;
    let (x, y) = (from.x + INSET, from.y + INSET);
    let in_row = |r: &Rect| r.y <= y && y <= r.y + r.height;
    let in_column = |r: &Rect| r.x <= x && x <= r.x + r.width;
    panes
        .iter()
        .filter(|(pane, _)| pane != current)
        .filter_map(|(pane, r)| {
            let distance = match direction {
                Side::Left if in_row(r) => from.x - r.x,
                Side::Right if in_row(r) => r.x - from.x,
                Side::Up if in_column(r) => from.y - r.y,
                Side::Down if in_column(r) => r.y - from.y,
                _ => return None,
            };
            (distance > 0).then_some((distance, pane))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, pane)| pane.clone())
}

#[cfg(test)]
mod tests {
    use Orientation::{Horizontal, Vertical};

    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        width: 1001,
        height: 601,
    };

    fn rects(tree: &Node<u8>) -> Vec<(u8, Rect)> {
        tree.arrange(AREA, 1, &|_, _| 10).panes
    }

    /// 1 on the left, 2 above 3 on the right.
    fn tree() -> Node<u8> {
        let mut tree = Node::Leaf(1);
        assert!(tree.insert(&1, 2, Side::Right));
        assert!(tree.insert(&2, 3, Side::Down));
        tree
    }

    #[test]
    fn insert_on_each_side() {
        for (side, order, orientation) in [
            (Side::Left, [2, 1], Horizontal),
            (Side::Right, [1, 2], Horizontal),
            (Side::Up, [2, 1], Vertical),
            (Side::Down, [1, 2], Vertical),
        ] {
            let mut tree = Node::Leaf(1);
            assert!(tree.insert(&1, 2, side));
            assert_eq!(tree.leaves(), order);
            assert_eq!(tree.split_at(&[]).unwrap().orientation, orientation);
        }
        assert!(!tree().insert(&9, 4, Side::Up));
    }

    #[test]
    fn removal_gives_space_to_the_sibling() {
        let tree = tree().without(&2).unwrap();
        assert_eq!(
            tree,
            Node::split(Horizontal, 0.5, Node::Leaf(1), Node::Leaf(3))
        );
        let tree = tree.without(&9).unwrap();
        assert_eq!(tree.without(&1).unwrap().without(&3), None);
    }

    #[test]
    fn panes_and_handles_fill_the_area() {
        let arrangement = tree().arrange(AREA, 1, &|_, _| 10);
        let covered: i32 = arrangement
            .panes
            .iter()
            .map(|(_, r)| r)
            .chain(arrangement.handles.iter().map(|h| &h.rect))
            .map(|r| r.width * r.height)
            .sum();
        assert_eq!(covered, AREA.width * AREA.height);
        assert_eq!(arrangement.handles[1].path, [true]);
    }

    #[test]
    fn minimum_sizes_win_over_the_ratio() {
        let tree = Node::split(Horizontal, 0.99, Node::Leaf(1), Node::Leaf(2));
        let panes = tree.arrange(AREA, 1, &|_, _| 200).panes;
        assert_eq!(panes[1].1.width, 200);
    }

    #[test]
    fn directions() {
        let panes = rects(&tree());
        assert_eq!(neighbor(&panes, &1, Side::Right), Some(2));
        assert_eq!(neighbor(&panes, &2, Side::Down), Some(3));
        assert_eq!(neighbor(&panes, &3, Side::Up), Some(2));
        assert_eq!(neighbor(&panes, &3, Side::Left), Some(1));
        assert_eq!(neighbor(&panes, &1, Side::Left), None);
        assert_eq!(neighbor(&panes, &1, Side::Down), None);
    }

    #[test]
    fn even_out_covers_the_connected_row_only() {
        // A row of three, whose last pane is split in the other direction.
        let mut tree = Node::Leaf(1);
        tree.insert(&1, 2, Side::Right);
        tree.insert(&2, 3, Side::Right);
        tree.insert(&3, 4, Side::Down);
        tree.split_at(&[true, true]).unwrap().set_ratio(0.2);
        tree.even_out(&[true]);
        let widths: Vec<i32> = rects(&tree).iter().map(|(_, r)| r.width).collect();
        assert!(widths.iter().all(|w| (332..=335).contains(w)), "{widths:?}");
        assert_eq!(tree.split_at(&[true, true]).unwrap().ratio(), 0.2);
    }

    #[test]
    fn enclosing_split_is_the_innermost_match() {
        let mut tree = tree();
        assert_eq!(tree.enclosing_split(&3, Vertical), Some(vec![true]));
        assert_eq!(tree.enclosing_split(&3, Horizontal), Some(vec![]));
        assert_eq!(tree.enclosing_split(&1, Vertical), None);
    }

    #[test]
    fn points_map_to_the_nearest_side() {
        assert_eq!(Side::at_point(5.0, 50.0, 200.0, 100.0), Side::Left);
        assert_eq!(Side::at_point(195.0, 50.0, 200.0, 100.0), Side::Right);
        assert_eq!(Side::at_point(100.0, 5.0, 200.0, 100.0), Side::Up);
        assert_eq!(Side::at_point(100.0, 95.0, 200.0, 100.0), Side::Down);
    }

    #[test]
    fn broken_ratios_are_repaired() {
        let split = |r| Split::new(Horizontal, r, Node::Leaf(1), Node::Leaf(2)).ratio();
        assert_eq!(split(f64::NAN), 0.5);
        assert_eq!(split(7.0), 0.99);
        assert_eq!(split(-1.0), 0.01);
    }
}
