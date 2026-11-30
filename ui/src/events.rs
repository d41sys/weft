//! Input: hit testing use, hover/active/focus state, click synthesis,
//! `data-action`, context menu, focus traversal, `data-drag` drags,
//! `app-region`, wheel routing, key dispatch, file drops.
//!
//! OWNER: events agent (also owns `scroll.rs`). Text editing and control
//! behaviour live in `forms.rs` (forms agent); call the hooks declared there.

use std::time::Instant;

use weft_base::{Cursor, Modifiers, Point};
use weft_style::{AppRegion, ElementState};

use crate::forms::ControlKind;
use crate::layout::BoxKind;
use crate::scroll::Axis;
use crate::{
    DragPhase, ImeEvent, InputEvent, Key, NodeId, PlatformRequest, PointerButton, Ui, UiEvent,
};

/// Minimum pointer movement in logical px before a press on a `data-drag` element becomes a drag.
const DRAG_THRESHOLD: f32 = 3.0;

/// Pending `data-drag` gesture waiting for movement past [`DRAG_THRESHOLD`].
#[derive(Clone, Copy)]
pub(crate) struct PendingDrag {
    pub(crate) node: NodeId,
    pub(crate) start: Point,
}

/// What owns pointer capture while the primary button is held.
#[derive(Clone, Copy)]
pub(crate) enum Capture {
    Scrollbar(NodeId),
    Control(NodeId),
    DataDrag { node: NodeId, start: Point },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusReason {
    Pointer,
    Keyboard,
    Programmatic,
}

/// Pointer, focus and keyboard state (field `Ui::input`).
#[derive(Default)]
pub(crate) struct InputState {
    pub(crate) pos: Option<Point>,
    pub(crate) mods: Modifiers,
    pub(crate) hover: Option<NodeId>,
    pub(crate) hover_chain: Vec<NodeId>,
    pub(crate) active: Option<NodeId>,
    pub(crate) active_chain: Vec<NodeId>,
    pub(crate) focus: Option<NodeId>,
    pub(crate) focus_chain: Vec<NodeId>,
    pub(crate) focus_visible: bool,
    pub(crate) last_input_was_key: bool,
    pub(crate) press_target: Option<NodeId>,
    pub(crate) press_count: u8,
    pub(crate) capture: Option<Capture>,
    pub(crate) pending_drag: Option<PendingDrag>,
    pub(crate) hover_stale: bool,
    pub(crate) scrollbar_hover: Option<(NodeId, Axis)>,
    pub(crate) space_pressed_on: Option<NodeId>,
}

impl Ui {
    /// A node is being freed: forget hover/focus/active/capture references to it
    /// (restoring state bits is not needed for freed nodes; blur the document if the focus was inside).
    pub(crate) fn input_node_freed(&mut self, node: NodeId) {
        self.input.hover_stale = true;
        if self.input.hover == Some(node) {
            self.input.hover = None;
        }
        self.input.hover_chain.retain(|&n| n != node);

        if self.input.active == Some(node) {
            self.input.active = None;
        }
        self.input.active_chain.retain(|&n| n != node);

        if self.input.press_target == Some(node) {
            self.input.press_target = None;
        }
        if self
            .input
            .pending_drag
            .as_ref()
            .is_some_and(|p| p.node == node)
        {
            self.input.pending_drag = None;
        }
        if let Some(cap) = &self.input.capture {
            let drop = match *cap {
                Capture::Scrollbar(n) | Capture::Control(n) | Capture::DataDrag { node: n, .. } => {
                    n == node
                }
            };
            if drop {
                self.input.capture = None;
            }
        }
        if self
            .input
            .scrollbar_hover
            .as_ref()
            .is_some_and(|(n, _)| *n == node)
        {
            self.input.scrollbar_hover = None;
        }
        if self.input.space_pressed_on == Some(node) {
            self.input.space_pressed_on = None;
        }

        if self.input.focus == Some(node) || self.input.focus_chain.contains(&node) {
            let old = self.input.focus;
            let old_chain = std::mem::take(&mut self.input.focus_chain);
            self.input.focus = None;
            self.input.focus_visible = false;
            for n in old_chain {
                if n != node && self.dom.element(n).is_some() {
                    self.set_state(n, ElementState::FOCUS_WITHIN, false);
                }
            }
            if let Some(old_node) = old {
                if old_node != node && self.dom.element(old_node).is_some() {
                    self.set_state(old_node, ElementState::FOCUS, false);
                    self.set_state(old_node, ElementState::FOCUS_VISIBLE, false);
                    let now = self.now;
                    self.form_focus_changed(old_node, false, now);
                }
                self.events.push(UiEvent::Blur { node: old_node });
            }
            self.dirty.paint = true;
        }
    }

    /// The cursor to show now (captured drag, hovered element's `cursor`, scrollbars -> default).
    pub(crate) fn current_cursor(&self) -> Cursor {
        if let Some(cap) = &self.input.capture {
            return match *cap {
                Capture::Scrollbar(_) => Cursor::Default,
                Capture::DataDrag { node, .. } => self
                    .style_of(node)
                    .map(|s| s.cursor)
                    .filter(|&c| c != Cursor::Default)
                    .unwrap_or(Cursor::Grabbing),
                Capture::Control(node) => self.style_of(node).map_or(Cursor::Default, |s| s.cursor),
            };
        }
        if self.input.scrollbar_hover.is_some() {
            return Cursor::Default;
        }
        if let Some(hover) = self.input.hover
            && let Some(style) = self.style_of(hover)
        {
            return style.cursor;
        }
        Cursor::Default
    }

    // ---- public API owned by this module ----

    pub fn focus(&mut self, node: Option<NodeId>) {
        let now = self.now;
        self.focus_node(node, FocusReason::Programmatic, now);
    }

    pub fn focused(&self) -> Option<NodeId> {
        self.input.focus
    }

    pub fn hovered(&self) -> Option<NodeId> {
        self.input.hover
    }

    /// Feeds one input event. Returns whether a frame is needed.
    /// Brings style/layout/paint up to date first (`update(now)`) so hit tests see the current state.
    pub fn handle(&mut self, event: InputEvent, now: Instant) -> bool {
        let d = self.dirty;
        if d.style || d.layout || d.paint {
            self.update(now);
        }
        if self.input.hover_stale {
            self.input.hover_stale = false;
            if let Some(pos) = self.input.pos {
                self.update_hover(pos, now);
            }
        }

        self.process_event(event, now);
        if self.input.hover_stale {
            // Content moved under a still pointer (scroll, relayout): recompute hover on fresh geometry.
            self.update(now);
            self.input.hover_stale = false;
            if let Some(pos) = self.input.pos {
                self.update_hover(pos, now);
            }
        }

        self.needs_frame(now)
    }

    // ---- internal event processing ----

    fn process_event(&mut self, event: InputEvent, now: Instant) {
        match event {
            InputEvent::PointerMove { pos } => self.handle_pointer_move(pos, now),
            InputEvent::PointerDown { pos, button, count } => {
                self.handle_pointer_down(pos, button, count, now)
            }
            InputEvent::PointerUp { pos, button } => self.handle_pointer_up(pos, button, now),
            InputEvent::PointerLeave => self.handle_pointer_leave(),
            InputEvent::Wheel {
                pos,
                delta,
                precise,
            } => self.handle_wheel(pos, delta, precise),
            InputEvent::Key {
                key,
                mods,
                pressed,
                repeat,
                text,
            } => self.handle_key(key, mods, pressed, repeat, text.as_deref(), now),
            InputEvent::Modifiers(mods) => {
                self.input.mods = mods;
            }
            InputEvent::Ime(ime) => self.handle_ime(ime, now),
            InputEvent::WindowFocus(focused) => self.handle_window_focus(focused),
            InputEvent::FileDrop { pos, paths } => self.handle_file_drop(pos, paths),
        }
    }

    fn handle_pointer_move(&mut self, pos: Point, now: Instant) {
        self.input.pos = Some(pos);

        if let Some(cap) = &self.input.capture {
            match *cap {
                Capture::Scrollbar(node) => {
                    let local = self.window_to_local(node, pos).unwrap_or(pos);
                    self.scrollbar_drag_move(node, local);
                    return;
                }
                Capture::Control(node) => {
                    let local = self.window_to_local(node, pos).unwrap_or(pos);
                    self.form_pointer_move(node, local, now);
                }
                Capture::DataDrag { node, start } => {
                    self.events.push(UiEvent::Drag {
                        node,
                        phase: DragPhase::Move,
                        start,
                        pos,
                    });
                    return;
                }
            }
        }

        if let Some(pending) = self.input.pending_drag {
            let dx = pos.x - pending.start.x;
            let dy = pos.y - pending.start.y;
            if (dx * dx + dy * dy).sqrt() > DRAG_THRESHOLD {
                self.input.pending_drag = None;
                self.input.capture = Some(Capture::DataDrag {
                    node: pending.node,
                    start: pending.start,
                });
                self.input.press_target = None;
                self.events.push(UiEvent::Drag {
                    node: pending.node,
                    phase: DragPhase::Start,
                    start: pending.start,
                    pos,
                });
                return;
            }
        }

        self.update_hover(pos, now);
    }

    fn handle_pointer_down(&mut self, pos: Point, button: PointerButton, count: u8, now: Instant) {
        self.input.pos = Some(pos);
        self.input.last_input_was_key = false;
        self.update_hover(pos, now);
        let hit = self.input.hover;

        if button == PointerButton::Secondary
            || (button == PointerButton::Primary && self.input.mods.ctrl)
        {
            if let Some(node) = hit {
                self.events.push(UiEvent::ContextMenu { node, pos });
            }
            return;
        }

        if button != PointerButton::Primary {
            return;
        }

        let Some(hit_node) = hit else {
            self.focus_node(None, FocusReason::Pointer, now);
            return;
        };

        if self.check_app_region(hit_node, count) {
            return;
        }

        if self.check_scrollbar_press(hit_node, pos, now) {
            return;
        }

        let focus_target = self.find_focusable(hit_node);
        self.focus_node(focus_target, FocusReason::Pointer, now);

        if let Some(ctrl) = self.find_control(hit_node) {
            let local = self.window_to_local(ctrl, pos).unwrap_or(pos);
            if self.form_pointer_down(ctrl, local, count, self.input.mods, now) {
                self.input.capture = Some(Capture::Control(ctrl));
            }
        }

        if let Some(drag_node) = self.find_data_drag(hit_node) {
            self.input.pending_drag = Some(PendingDrag {
                node: drag_node,
                start: pos,
            });
        }

        self.input.press_target = Some(hit_node);
        self.input.press_count = count;
        self.set_active_chain(hit_node);
    }

    fn handle_pointer_up(&mut self, pos: Point, button: PointerButton, now: Instant) {
        self.input.pos = Some(pos);
        if button != PointerButton::Primary {
            return;
        }

        self.input.pending_drag = None;
        match self.input.capture.take() {
            Some(Capture::DataDrag { node, start }) => {
                self.events.push(UiEvent::Drag {
                    node,
                    phase: DragPhase::End,
                    start,
                    pos,
                });
                self.clear_active_chain();
                return;
            }
            Some(Capture::Scrollbar(node)) => {
                self.scrollbar_drag_end(node);
                self.clear_active_chain();
                return;
            }
            Some(Capture::Control(node)) => {
                let local = self.window_to_local(node, pos).unwrap_or(pos);
                self.form_pointer_up(node, local, now);
            }
            None => {}
        }

        self.clear_active_chain();

        let was_target = self.input.press_target.take();
        self.update_hover(pos, now);
        let hit = self.input.hover;

        if let (Some(target), Some(released_on)) = (was_target, hit)
            && target == released_on
        {
            let mods = self.input.mods;
            let count = self.input.press_count;
            self.events.push(UiEvent::Click {
                node: target,
                pos,
                count,
                mods,
            });
            self.form_click(target, now);
            self.activate_element(target, mods);
        }
    }

    /// Leaving the window clears hover; a captured gesture continues until the button is released.
    fn handle_pointer_leave(&mut self) {
        self.input.pos = None;
        self.clear_hover();
        if self.input.capture.is_none() {
            self.clear_active_chain();
            self.input.pending_drag = None;
            self.input.press_target = None;
        }
    }

    fn handle_wheel(&mut self, pos: Point, delta: Point, precise: bool) {
        self.input.pos = Some(pos);
        let Some(hit_node) = self.resolve_hit(pos) else {
            return;
        };

        let scroller_x = if delta.x.abs() > 0.001 {
            self.find_scroller_for_axis(hit_node, Axis::X, delta.x)
        } else {
            None
        };
        let scroller_y = if delta.y.abs() > 0.001 {
            self.find_scroller_for_axis(hit_node, Axis::Y, delta.y)
        } else {
            None
        };

        if scroller_x == scroller_y {
            if let Some(node) = scroller_x {
                self.apply_wheel(node, delta, precise);
            }
        } else {
            if let Some(node) = scroller_x {
                self.apply_wheel(node, Point::new(delta.x, 0.0), precise);
            }
            if let Some(node) = scroller_y {
                self.apply_wheel(node, Point::new(0.0, delta.y), precise);
            }
        }
    }

    fn apply_wheel(&mut self, node: NodeId, delta: Point, precise: bool) {
        if precise {
            let cur = self.scroll_offset(node);
            self.scroll_to(node, cur + delta, false);
        } else {
            let target = self.scroll_target(node);
            self.scroll_to(node, target + delta, true);
        }
    }

    fn find_scroller_for_axis(&self, start: NodeId, axis: Axis, d: f32) -> Option<NodeId> {
        let mut cur = Some(start);
        while let Some(c) = cur {
            if self.is_scroll_container(c) {
                let max = self.scroll_max(c);
                let target = self.scroll_target(c);
                let can_scroll = match axis {
                    Axis::X => {
                        if d > 0.0 {
                            target.x < max.x - 0.5
                        } else {
                            target.x > 0.5
                        }
                    }
                    Axis::Y => {
                        if d > 0.0 {
                            target.y < max.y - 0.5
                        } else {
                            target.y > 0.5
                        }
                    }
                };
                if can_scroll {
                    return Some(c);
                }
            }
            cur = self.dom.parent(c);
        }
        None
    }

    fn handle_key(
        &mut self,
        key: Key,
        mods: Modifiers,
        pressed: bool,
        repeat: bool,
        text: Option<&str>,
        now: Instant,
    ) {
        self.input.mods = mods;
        if pressed {
            self.input.last_input_was_key = true;
        }

        if let Some(f) = self.input.focus
            && self.dom.element(f).is_some()
            && self.form_key(f, &key, mods, text, pressed, now)
        {
            return;
        }

        if key == Key::Tab && pressed && !mods.ctrl && !mods.alt && !mods.meta {
            self.tab_traverse(mods.shift, now);
            return;
        }

        if key == Key::Enter
            && pressed
            && !repeat
            && let Some(f) = self.input.focus
            && self.is_activatable(f)
        {
            self.activate_element(f, mods);
            return;
        }

        if key == Key::Space {
            if pressed {
                if let Some(f) = self.input.focus
                    && self.is_activatable(f)
                {
                    self.input.space_pressed_on = Some(f);
                    return;
                }
            } else {
                if let Some(f) = self.input.focus
                    && self.input.space_pressed_on == Some(f)
                {
                    self.activate_element(f, mods);
                    self.input.space_pressed_on = None;
                    return;
                }
                self.input.space_pressed_on = None;
            }
        }

        if pressed {
            self.events.push(UiEvent::KeyDown {
                node: self.input.focus,
                key,
                mods,
            });
        }
    }

    fn handle_ime(&mut self, ime: ImeEvent, now: Instant) {
        if let Some(f) = self.input.focus {
            self.form_ime(f, &ime, now);
        }
    }

    fn handle_window_focus(&mut self, focused: bool) {
        let root = self.dom.root;
        self.set_state(root, ElementState::WINDOW_INACTIVE, !focused);
    }

    fn handle_file_drop(&mut self, pos: Point, paths: Vec<std::path::PathBuf>) {
        self.input.pos = Some(pos);
        let node = self.resolve_hit(pos).unwrap_or(self.dom.root);
        self.events.push(UiEvent::FileDrop { node, paths });
    }

    // ---- helpers ----

    fn resolve_hit(&self, pos: Point) -> Option<NodeId> {
        let raw = self.hit_test(pos)?;
        if let Some(el) = self.dom.element(raw)
            && el.generated.is_some()
        {
            return self.dom.parent(raw).or(Some(raw));
        }
        Some(raw)
    }

    fn ancestor_chain(&self, node: NodeId) -> Vec<NodeId> {
        let mut chain = Vec::with_capacity(16);
        let mut cur = Some(node);
        while let Some(c) = cur {
            if self.dom.element(c).is_none() {
                break;
            }
            chain.push(c);
            cur = self.dom.parent(c);
        }
        chain
    }

    fn update_hover(&mut self, pos: Point, now: Instant) {
        let hit = self.resolve_hit(pos);
        if hit != self.input.hover {
            let new_chain = hit.map_or(Vec::new(), |h| self.ancestor_chain(h));
            let old_chain = std::mem::take(&mut self.input.hover_chain);
            for &n in &old_chain {
                if !new_chain.contains(&n) {
                    if self.dom.element(n).is_some() {
                        self.set_state(n, ElementState::HOVER, false);
                    }
                    self.scroll_set_hover(n, false);
                }
            }
            for &n in &new_chain {
                if !old_chain.contains(&n) {
                    if self.dom.element(n).is_some() {
                        self.set_state(n, ElementState::HOVER, true);
                    }
                    self.scroll_set_hover(n, true);
                }
            }
            self.input.hover = hit;
            self.input.hover_chain = new_chain;
        }

        let mut sb_hit = None;
        for &node in &self.input.hover_chain {
            if self.is_scroll_container(node)
                && let Some(local) = self.window_to_local(node, pos)
                && let Some(hit) = self.scrollbar_hit(node, local, now)
            {
                sb_hit = Some((node, hit.axis));
                break;
            }
        }
        if self.input.scrollbar_hover != sb_hit {
            if let Some((old_node, _)) = self.input.scrollbar_hover {
                self.scroll_set_bar_hover(old_node, None);
            }
            if let Some((new_node, axis)) = sb_hit {
                self.scroll_set_bar_hover(new_node, Some(axis));
            }
            self.input.scrollbar_hover = sb_hit;
        }
    }

    fn clear_hover(&mut self) {
        for n in std::mem::take(&mut self.input.hover_chain) {
            if self.dom.element(n).is_some() {
                self.set_state(n, ElementState::HOVER, false);
            }
            self.scroll_set_hover(n, false);
        }
        if let Some((old_node, _)) = self.input.scrollbar_hover.take() {
            self.scroll_set_bar_hover(old_node, None);
        }
        self.input.hover = None;
    }

    fn set_active_chain(&mut self, node: NodeId) {
        let new_chain = self.ancestor_chain(node);
        for &n in &new_chain {
            self.set_state(n, ElementState::ACTIVE, true);
        }
        self.input.active = Some(node);
        self.input.active_chain = new_chain;
    }

    fn clear_active_chain(&mut self) {
        for n in std::mem::take(&mut self.input.active_chain) {
            if self.dom.element(n).is_some() {
                self.set_state(n, ElementState::ACTIVE, false);
            }
        }
        self.input.active = None;
    }

    fn check_app_region(&mut self, hit: NodeId, count: u8) -> bool {
        let mut cur = Some(hit);
        let mut drag_region = None;
        let mut interactive = false;

        while let Some(c) = cur {
            if self.dom.element(c).is_none() {
                break;
            }
            let style = self.style_of(c);
            let region = style.map_or(AppRegion::None, |s| s.app_region);

            if self.is_interactive_app_region(c) {
                interactive = true;
            }

            if region == AppRegion::NoDrag {
                return false;
            }

            if region == AppRegion::Drag {
                drag_region = Some(c);
                break;
            }

            cur = self.dom.parent(c);
        }

        if drag_region.is_some() && !interactive {
            if count == 2 {
                self.requests.push(PlatformRequest::TitlebarDoubleClick);
            } else {
                self.requests.push(PlatformRequest::DragWindow);
            }
            return true;
        }
        false
    }

    fn is_interactive_app_region(&self, node: NodeId) -> bool {
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        match el.tag.as_str() {
            "button" | "textarea" | "select" => true,
            "input" => el.attr("type") != Some("hidden"),
            "a" => el.attr("href").is_some(),
            _ => el.attr("tabindex").is_some() || el.attr("data-action").is_some(),
        }
    }

    fn check_scrollbar_press(&mut self, hit: NodeId, pos: Point, now: Instant) -> bool {
        let mut cur = Some(hit);
        while let Some(c) = cur {
            if self.is_scroll_container(c)
                && let Some(local) = self.window_to_local(c, pos)
                && let Some(bar_hit) = self.scrollbar_hit(c, local, now)
                && self.scrollbar_drag_begin(c, bar_hit.axis, local, bar_hit.thumb)
            {
                self.input.capture = Some(Capture::Scrollbar(c));
                return true;
            }
            cur = self.dom.parent(c);
        }
        false
    }

    fn is_focusable(&self, node: NodeId, allow_negative_tabindex: bool) -> bool {
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        if el.state.contains(ElementState::DISABLED) || el.attr("disabled").is_some() {
            return false;
        }
        if el.layout.kind == BoxKind::None {
            return false;
        }
        let Some(style) = self.style_of(node) else {
            return false;
        };
        if style.display == weft_style::Display::None
            || style.visibility != weft_style::Visibility::Visible
        {
            return false;
        }

        if let Some(ti) = el
            .attr("tabindex")
            .and_then(|v| v.trim().parse::<i32>().ok())
        {
            return ti >= 0 || allow_negative_tabindex;
        }

        match el.tag.as_str() {
            "button" | "textarea" | "select" => true,
            "input" => el.attr("type") != Some("hidden"),
            "a" => el.attr("href").is_some(),
            _ => false,
        }
    }

    fn find_focusable(&self, start: NodeId) -> Option<NodeId> {
        let mut cur = Some(start);
        while let Some(c) = cur {
            if self.is_focusable(c, true) {
                return Some(c);
            }
            cur = self.dom.parent(c);
        }
        None
    }

    fn focus_node(&mut self, target: Option<NodeId>, reason: FocusReason, now: Instant) {
        let target = match target {
            Some(n) => {
                if self.dom.element(n).is_some() {
                    Some(n)
                } else {
                    self.dom.parent(n)
                }
            }
            None => None,
        };

        if let Some(t) = target
            && !self.is_focusable(t, true)
        {
            return;
        }

        let is_text_control = target
            .and_then(|n| self.control_kind(n))
            .is_some_and(|k| matches!(k, ControlKind::TextInput | ControlKind::Textarea));

        let focus_visible = match reason {
            FocusReason::Keyboard => true,
            FocusReason::Programmatic => is_text_control || self.input.last_input_was_key,
            FocusReason::Pointer => is_text_control,
        };

        if target == self.input.focus {
            if focus_visible && !self.input.focus_visible {
                self.input.focus_visible = true;
                if let Some(t) = target {
                    self.set_state(t, ElementState::FOCUS_VISIBLE, true);
                }
            }
            return;
        }

        let old = self.input.focus;
        let old_chain = std::mem::take(&mut self.input.focus_chain);
        if let Some(old_node) = old {
            if self.dom.element(old_node).is_some() {
                self.set_state(old_node, ElementState::FOCUS, false);
                self.set_state(old_node, ElementState::FOCUS_VISIBLE, false);
                self.form_focus_changed(old_node, false, now);
            }
            self.events.push(UiEvent::Blur { node: old_node });
        }

        let new_chain = target.map_or(Vec::new(), |n| self.ancestor_chain(n));
        for &node in &old_chain {
            if !new_chain.contains(&node) && self.dom.element(node).is_some() {
                self.set_state(node, ElementState::FOCUS_WITHIN, false);
            }
        }
        for &node in &new_chain {
            if !old_chain.contains(&node) && self.dom.element(node).is_some() {
                self.set_state(node, ElementState::FOCUS_WITHIN, true);
            }
        }

        self.input.focus = target;
        self.input.focus_chain = new_chain;
        self.input.focus_visible = focus_visible;

        if let Some(new_node) = target {
            if self.dom.element(new_node).is_some() {
                self.set_state(new_node, ElementState::FOCUS, true);
                if focus_visible {
                    self.set_state(new_node, ElementState::FOCUS_VISIBLE, true);
                }
                self.form_focus_changed(new_node, true, now);
            }
            self.events.push(UiEvent::Focus { node: new_node });
            if reason == FocusReason::Keyboard {
                self.scroll_into_view(new_node, true);
            }
        }

        self.dirty.paint = true;
    }

    fn tab_traverse(&mut self, reverse: bool, now: Instant) {
        let mut focusable = Vec::new();
        let descendants = self.dom.descendants(self.dom.root);
        for (doc_idx, &node) in descendants.iter().enumerate() {
            if !self.is_focusable(node, false) {
                continue;
            }
            let ti = self
                .dom
                .element(node)
                .and_then(|e| e.attr("tabindex"))
                .and_then(|v| v.trim().parse::<i32>().ok())
                .unwrap_or(0);
            if ti >= 0 {
                focusable.push((node, ti, doc_idx));
            }
        }
        if focusable.is_empty() {
            return;
        }

        focusable.sort_by_key(|&(_, ti, doc_idx)| {
            if ti > 0 {
                (0, ti, doc_idx)
            } else {
                (1, 0, doc_idx)
            }
        });

        let current = self.input.focus;
        let next_node =
            match current.and_then(|cur| focusable.iter().position(|&(n, _, _)| n == cur)) {
                Some(pos) => {
                    if reverse {
                        if pos == 0 {
                            focusable[focusable.len() - 1].0
                        } else {
                            focusable[pos - 1].0
                        }
                    } else {
                        focusable[(pos + 1) % focusable.len()].0
                    }
                }
                None => {
                    if reverse {
                        focusable[focusable.len() - 1].0
                    } else {
                        focusable[0].0
                    }
                }
            };

        self.focus_node(Some(next_node), FocusReason::Keyboard, now);
    }

    fn find_control(&self, start: NodeId) -> Option<NodeId> {
        let mut cur = Some(start);
        while let Some(c) = cur {
            if self.control_kind(c).is_some() {
                return Some(c);
            }
            cur = self.dom.parent(c);
        }
        None
    }

    fn find_data_drag(&self, start: NodeId) -> Option<NodeId> {
        let mut cur = Some(start);
        while let Some(c) = cur {
            let Some(el) = self.dom.element(c) else { break };
            if el.attr("data-drag").is_some() {
                return Some(c);
            }
            cur = self.dom.parent(c);
        }
        None
    }

    fn find_action(&self, start: NodeId) -> Option<(NodeId, String)> {
        let mut cur = Some(start);
        while let Some(c) = cur {
            let Some(el) = self.dom.element(c) else { break };
            if let Some(act) = el.attr("data-action") {
                return Some((c, act.to_string()));
            }
            cur = self.dom.parent(c);
        }
        None
    }

    fn find_link(&self, start: NodeId) -> Option<String> {
        let mut cur = Some(start);
        while let Some(c) = cur {
            let Some(el) = self.dom.element(c) else { break };
            if el.tag == "a"
                && let Some(href) = el.attr("href")
            {
                return Some(href.to_string());
            }
            cur = self.dom.parent(c);
        }
        None
    }

    fn is_disabled(&self, node: NodeId) -> bool {
        self.dom.element(node).is_some_and(|e| {
            e.state.contains(ElementState::DISABLED) || e.attr("disabled").is_some()
        })
    }

    fn is_activatable(&self, node: NodeId) -> bool {
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        if el.state.contains(ElementState::DISABLED) || el.attr("disabled").is_some() {
            return false;
        }
        el.tag == "button"
            || el.attr("data-action").is_some()
            || (el.tag == "a" && el.attr("href").is_some())
    }

    /// Emits `Action` for the nearest `data-action` and opens `a[href]` links (http, https, mailto).
    fn activate_element(&mut self, node: NodeId, mods: Modifiers) {
        if let Some((action_node, action)) = self.find_action(node)
            && !self.is_disabled(action_node)
        {
            self.events.push(UiEvent::Action {
                node: action_node,
                action,
                mods,
            });
        }
        if let Some(href) = self.find_link(node)
            && (href.starts_with("http://")
                || href.starts_with("https://")
                || href.starts_with("mailto:"))
        {
            self.requests.push(PlatformRequest::OpenUrl(href));
        }
    }
}
