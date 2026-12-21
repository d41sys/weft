//! A hook around every frame a window draws (`Runtime::on_frame`): the place for state that is
//! stepped once per drawn frame, by the frame's number and not by the clock, as a benchmark or a
//! recording does.

use super::RuntimeCore;
use crate::act::Act;
use crate::el::AnyState;

/// Where in a frame the hook is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameStage {
    /// Before the frame's view is built, so what the hook changes is in the frame.
    Before,
    /// After the frame was drawn and presented.
    Drawn,
}

/// What the hook is told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameTick {
    /// Where in the frame the hook is called.
    pub stage: FrameStage,
    /// How many frames the window has drawn and presented so far: `0` before the first.
    pub drawn: u64,
    /// The window's content size in logical px, as the last resize told the runtime.
    pub size: (f32, f32),
    /// The window's physical px per logical px.
    pub scale: f32,
}

pub(crate) type FrameHook = Box<dyn FnMut(&mut AnyState, &mut Act, FrameTick) -> bool>;

impl RuntimeCore {
    /// Runs the frame hook, if there is one, and keeps its answer: whether it wants a frame
    /// after this one.
    pub(super) fn run_frame_hook(&mut self, stage: FrameStage) {
        let Some(mut hook) = self.frame_hook.take() else {
            return;
        };
        let tick = FrameTick {
            stage,
            drawn: self.frames_drawn,
            size: self.size,
            scale: self.scale,
        };
        self.hook_wants_frame = self.act(|s, a| hook(s, a, tick));
        self.frame_hook = Some(hook);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{FrameStage, FrameTick};
    use crate::{Cx, El, Runtime, col, text};

    fn view(n: &u32, _: &Cx) -> El<u32> {
        col().child(text(format!("frame {n}")))
    }

    fn drawn(rt: &mut Runtime<u32>) {
        rt.core.parts_for_window();
        rt.core.frame_drawn(weft_platform::DrawReport::default());
    }

    #[test]
    fn hook_runs_before_and_after_each_frame_and_keeps_the_loop_going() {
        let mut rt = Runtime::new(0u32, view, (200.0, 100.0), 1.0, false);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&seen);
        rt.on_frame(move |n, act, tick| {
            log.borrow_mut().push(tick);
            if tick.stage == FrameStage::Before {
                *n = tick.drawn as u32 + 1;
            } else {
                act.view_unchanged();
            }
            tick.drawn < 3
        });
        drawn(&mut rt);
        assert!(rt.is_animating());
        assert_eq!(*rt.state(), 1);
        // The frame was built after the hook ran: it shows the state the hook made.
        assert!(rt.tree().to_string().contains("frame 1"));

        drawn(&mut rt);
        assert!(rt.is_animating());
        drawn(&mut rt);
        assert!(!rt.is_animating());
        assert_eq!(*rt.state(), 3);

        let tick = |stage, drawn| FrameTick {
            stage,
            drawn,
            size: (200.0, 100.0),
            scale: 1.0,
        };
        assert_eq!(
            *seen.borrow(),
            [
                tick(FrameStage::Before, 0),
                tick(FrameStage::Drawn, 1),
                tick(FrameStage::Before, 1),
                tick(FrameStage::Drawn, 2),
                tick(FrameStage::Before, 2),
                tick(FrameStage::Drawn, 3),
            ]
        );
    }

    #[test]
    fn a_headless_frame_does_not_call_the_hook() {
        let mut rt = Runtime::new(0u32, view, (200.0, 100.0), 1.0, false);
        let calls = Rc::new(RefCell::new(0));
        let n = Rc::clone(&calls);
        rt.on_frame(move |_, _, _| {
            *n.borrow_mut() += 1;
            true
        });
        rt.frame();
        assert_eq!(*calls.borrow(), 0);
    }
}
