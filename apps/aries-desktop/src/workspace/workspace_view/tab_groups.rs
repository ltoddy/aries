use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::ResizableState;
use gpui_kit::*;

use crate::workspace::workspace_view::WorkspaceView;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TabGroupId(usize);

impl TabGroupId {
    fn new(id: usize) -> Self {
        Self(id)
    }

    pub fn as_usize(self) -> usize {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplitSide {
    Left,
    Right,
    Top,
    Bottom,
}

impl SplitSide {
    pub fn left() -> Self {
        Self::Left
    }

    pub fn right() -> Self {
        Self::Right
    }

    pub fn top() -> Self {
        Self::Top
    }

    pub fn bottom() -> Self {
        Self::Bottom
    }

    pub fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Right => Axis::Horizontal,
            Self::Top | Self::Bottom => Axis::Vertical,
        }
    }

    fn before(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
}

pub struct TabGroup {
    id: TabGroupId,
    tabs: Vec<usize>,
    selected: Option<usize>,
    scroll: ScrollHandle,
    focus: FocusHandle,
    _focus_subscription: Subscription,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl TabGroup {
    fn new(id: TabGroupId, window: &mut Window, cx: &mut Context<WorkspaceView>) -> Self {
        let focus = cx.focus_handle();
        let focus_subscription =
            cx.on_focus_in(&focus, window, move |this, _, cx| this.activate_group(id, cx));
        Self {
            id,
            tabs: Vec::new(),
            selected: None,
            scroll: ScrollHandle::new(),
            focus,
            _focus_subscription: focus_subscription,
            bounds: Rc::new(Cell::new(Bounds::default())),
        }
    }

    pub fn id(&self) -> TabGroupId {
        self.id
    }

    pub fn tabs(&self) -> &[usize] {
        &self.tabs
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn bounds(&self) -> Bounds<Pixels> {
        self.bounds.get()
    }

    pub fn bounds_handle(&self) -> Rc<Cell<Bounds<Pixels>>> {
        Rc::clone(&self.bounds)
    }

    fn index(&self, tab: usize) -> Option<usize> {
        self.tabs.iter().position(|&id| id == tab)
    }

    fn insert(&mut self, tab: usize, index: usize) {
        self.tabs.insert(index, tab);
        self.selected.get_or_insert(tab);
    }

    fn retain(&mut self, predicate: &impl Fn(usize) -> bool) {
        let selected = self.selected;
        let mut seen_selected = false;
        let mut right = None;
        let mut left = None;
        self.tabs.retain(|&tab| {
            seen_selected |= Some(tab) == selected;
            if !predicate(tab) {
                return false;
            }
            if seen_selected {
                right.get_or_insert(tab);
            } else {
                left = Some(tab);
            }
            true
        });
        self.selected = right.or(left);
    }
}

pub enum TabNode {
    Group(TabGroup),
    Split(TabSplit),
}

impl TabNode {
    fn new_group(group: TabGroup) -> Self {
        Self::Group(group)
    }

    fn new_split(split: TabSplit) -> Self {
        Self::Split(split)
    }

    pub fn span(&self, axis: Axis) -> f32 {
        match self {
            Self::Group(_) => 1.,
            Self::Split(split) => {
                let first = split.first().span(axis);
                let second = split.second().span(axis);
                if split.axis() == axis { first + second } else { first.max(second) }
            },
        }
    }

    fn find_group(&self, predicate: &impl Fn(&TabGroup) -> bool) -> Option<&TabGroup> {
        match self {
            Self::Group(group) => predicate(group).then_some(group),
            Self::Split(split) => {
                split.first().find_group(predicate).or_else(|| split.second().find_group(predicate))
            },
        }
    }

    fn find_group_mut(&mut self, predicate: &impl Fn(&TabGroup) -> bool) -> Option<&mut TabGroup> {
        match self {
            Self::Group(group) => predicate(group).then_some(group),
            Self::Split(split) => {
                let [first, second] = &mut *split.children;
                first.find_group_mut(predicate).or_else(|| second.find_group_mut(predicate))
            },
        }
    }

    fn visit_groups_mut(&mut self, visit: &mut impl FnMut(&mut TabGroup)) {
        match self {
            Self::Group(group) => visit(group),
            Self::Split(split) => {
                for child in &mut *split.children {
                    child.visit_groups_mut(visit);
                }
            },
        }
    }

    fn map_group(self, target: TabGroupId, map: impl FnOnce(TabGroup) -> Self) -> Self {
        match self {
            Self::Group(group) => map(group),
            Self::Split(mut split) => {
                let [first, second] = *split.children;
                let children = if first.find_group(&|group| group.id == target).is_some() {
                    [first.map_group(target, map), second]
                } else {
                    [first, second.map_group(target, map)]
                };
                split.children = Box::new(children);
                Self::new_split(split)
            },
        }
    }

    fn collapse(self, keep: TabGroupId) -> Option<Self> {
        match self {
            Self::Group(group) => {
                (group.id == keep || !group.tabs.is_empty()).then(|| Self::new_group(group))
            },
            Self::Split(mut split) => {
                let [first, second] = *split.children;
                match (first.collapse(keep), second.collapse(keep)) {
                    (Some(first), Some(second)) => {
                        split.children = Box::new([first, second]);
                        Some(Self::new_split(split))
                    },
                    (node, None) | (None, node) => node,
                }
            },
        }
    }
}

pub struct TabSplit {
    id: usize,
    axis: Axis,
    state: Entity<ResizableState>,
    children: Box<[TabNode; 2]>,
}

impl TabSplit {
    fn new(
        id: usize,
        side: SplitSide,
        target: TabGroup,
        moved: TabGroup,
        cx: &mut Context<WorkspaceView>,
    ) -> Self {
        let target = TabNode::new_group(target);
        let moved = TabNode::new_group(moved);
        let children = if side.before() { [moved, target] } else { [target, moved] };
        Self {
            id,
            axis: side.axis(),
            state: cx.new(|_| ResizableState::default()),
            children: Box::new(children),
        }
    }

    pub fn id(&self) -> usize {
        self.id
    }

    pub fn axis(&self) -> Axis {
        self.axis
    }

    pub fn state(&self) -> &Entity<ResizableState> {
        &self.state
    }

    pub fn first(&self) -> &TabNode {
        &self.children[0]
    }

    pub fn second(&self) -> &TabNode {
        &self.children[1]
    }
}

pub struct TabGroups {
    root: Option<TabNode>,
    active: TabGroupId,
    next_id: usize,
}

impl TabGroups {
    pub fn new(window: &mut Window, cx: &mut Context<WorkspaceView>) -> Self {
        let active = TabGroupId::new(0);
        let root = TabNode::new_group(TabGroup::new(active, window, cx));
        Self { root: Some(root), active, next_id: 1 }
    }

    pub fn root(&self) -> &TabNode {
        self.root.as_ref().expect("tab groups always have a root")
    }

    pub fn is_split(&self) -> bool {
        matches!(self.root(), TabNode::Split(_))
    }

    pub fn active(&self) -> &TabGroup {
        self.group(self.active).expect("the active tab group must exist")
    }

    pub fn group(&self, id: TabGroupId) -> Option<&TabGroup> {
        self.root().find_group(&|group| group.id == id)
    }

    pub fn containing(&self, tab: usize) -> Option<&TabGroup> {
        self.root().find_group(&|group| group.tabs.contains(&tab))
    }

    pub fn insert(&mut self, tab: usize, after: Option<usize>) {
        let (group, index) = after
            .and_then(|after| {
                let group = self.containing(after)?;
                Some((group.id, group.index(after)? + 1))
            })
            .unwrap_or_else(|| (self.active, self.active().tabs.len()));
        self.group_mut(group).insert(tab, index);
    }

    pub fn select(&mut self, tab: usize) -> Option<&TabGroup> {
        let group = self.root.as_mut()?.find_group_mut(&|group| group.tabs.contains(&tab))?;
        self.active = group.id;
        group.selected = Some(tab);
        Some(group)
    }

    pub fn retain(&mut self, predicate: impl Fn(usize) -> bool) {
        let mut leaves = Vec::new();
        let mut active_index = 0;
        let active = self.active;
        self.root_mut().visit_groups_mut(&mut |group| {
            group.retain(&predicate);
            if group.id == active {
                active_index = leaves.len();
            }
            leaves.push((group.id, group.tabs.is_empty()));
        });
        if leaves[active_index].1
            && let Some((_, &(id, _))) = leaves
                .iter()
                .enumerate()
                .filter(|(_, (_, empty))| !empty)
                .min_by_key(|(index, _)| (index.abs_diff(active_index), *index < active_index))
        {
            self.active = id;
        }
        if leaves.len() > 1 && leaves.iter().any(|&(_, empty)| empty) {
            self.collapse_empty();
        }
    }

    pub fn can_split(&self, tab: usize, target: TabGroupId) -> bool {
        self.split_source(tab, target).is_some()
    }

    pub fn split(
        &mut self,
        tab: usize,
        target: TabGroupId,
        side: SplitSide,
        window: &mut Window,
        cx: &mut Context<WorkspaceView>,
    ) -> bool {
        let Some(source) = self.split_source(tab, target) else {
            return false;
        };
        let new_group = TabGroupId::new(self.next_id);
        let split_id = self.next_id + 1;
        self.next_id += 2;

        let mut moved = TabGroup::new(new_group, window, cx);
        moved.insert(tab, 0);
        let source = self.group_mut(source);
        source.retain(&|id| id != tab);
        let source_empty = source.tabs.is_empty();
        let root = self.take_root();
        self.root = Some(root.map_group(target, |target| {
            TabNode::new_split(TabSplit::new(split_id, side, target, moved, cx))
        }));
        self.active = new_group;
        if source_empty {
            self.collapse_empty();
        }
        true
    }

    pub fn move_tab(&mut self, tab: usize, target: TabGroupId, before: Option<usize>) -> bool {
        let (Some(source), Some(destination)) = (self.containing(tab), self.group(target)) else {
            return false;
        };
        let same_group = source.id == target;
        let to = match before {
            Some(anchor) => {
                let Some(index) = destination.index(anchor) else {
                    return false;
                };
                index
            },
            None => destination.tabs.len() - usize::from(same_group),
        };
        let source = self.group_mut(source.id);
        if same_group {
            let from = source.index(tab).expect("the source group contains the tab");
            if from == to {
                return false;
            }
            source.tabs.remove(from);
            source.tabs.insert(to, tab);
        } else {
            source.retain(&|id| id != tab);
            let source_empty = source.tabs.is_empty();
            let destination = self.group_mut(target);
            destination.insert(tab, to);
            destination.selected = Some(tab);
            self.active = target;
            if source_empty {
                self.collapse_empty();
            }
        }
        true
    }

    fn root_mut(&mut self) -> &mut TabNode {
        self.root.as_mut().expect("tab groups always have a root")
    }

    fn take_root(&mut self) -> TabNode {
        self.root.take().expect("tab groups always have a root")
    }

    fn group_mut(&mut self, id: TabGroupId) -> &mut TabGroup {
        self.root_mut().find_group_mut(&|group| group.id == id).expect("the tab group must exist")
    }

    fn split_source(&self, tab: usize, target: TabGroupId) -> Option<TabGroupId> {
        self.group(target)?;
        let source = self.containing(tab)?;
        (source.id != target || source.tabs.len() > 1).then_some(source.id)
    }

    fn collapse_empty(&mut self) {
        self.root = self.take_root().collapse(self.active);
    }
}
