use std::time::Instant;

use gpui_kit::base::motion::{Interpolate, Timing};
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

pub struct SendAnimation {
    message_index: usize,
    source: Bounds<Pixels>,
    started_at: Instant,
    timing: Timing,
}

impl SendAnimation {
    pub fn new(message_index: usize, source: Bounds<Pixels>, cx: &App) -> Self {
        let motion = cx.theme().motion_tokens();
        Self {
            message_index,
            source,
            started_at: cx.background_executor().now(),
            timing: Timing::new(motion.duration_slow).ease(motion.easing_move.clone()),
        }
    }

    pub fn is_finished(&self, cx: &App) -> bool {
        self.progress(cx).is_none()
    }

    pub fn sample(&self, message_index: usize, cx: &App) -> Option<FlightSample> {
        if self.message_index != message_index {
            return None;
        }
        Some(FlightSample::new(self.source, self.progress(cx)?))
    }

    fn progress(&self, cx: &App) -> Option<f32> {
        if cx.reduce_motion() {
            return None;
        }
        let elapsed = cx.background_executor().now().saturating_duration_since(self.started_at);
        let sample = self.timing.sample(elapsed);
        (!sample.finished).then_some(sample.directed_progress)
    }
}

pub struct FlightSample {
    source: Bounds<Pixels>,
    progress: f32,
}

impl FlightSample {
    fn new(source: Bounds<Pixels>, progress: f32) -> Self {
        Self { source, progress }
    }

    pub fn wrap(self, bubble: AnyElement) -> AnyElement {
        BubbleFlight::new(bubble, self).into_any_element()
    }
}

struct BubbleFlight {
    bubble: Option<AnyElement>,
    sample: FlightSample,
}

impl BubbleFlight {
    fn new(bubble: AnyElement, sample: FlightSample) -> Self {
        Self { bubble: Some(bubble), sample }
    }
}

impl Element for BubbleFlight {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let bubble = self.bubble.as_mut().expect("bubble must be present before prepaint");
        (bubble.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        target: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(mut bubble) = self.bubble.take() else {
            return;
        };
        let mut mask = window.content_mask();
        let source = self.sample.source;
        if !target.intersects(&mask.bounds)
            || source.left() < mask.bounds.left()
            || source.left() >= mask.bounds.right()
            || source.top() <= target.top()
        {
            bubble.prepaint(window, cx);
            self.bubble = Some(bubble);
            return;
        }

        let origin = source.origin.interpolate(&target.origin, self.sample.progress);
        let offset = window.element_offset() + (origin - target.origin);
        mask.bounds.size.height += (source.bottom() - mask.bounds.bottom()).max(Pixels::ZERO);
        window.defer_draw(bubble, offset, 0, Some(mask));
        window.request_animation_frame();
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(bubble) = self.bubble.as_mut() {
            bubble.paint(window, cx);
        }
    }
}
