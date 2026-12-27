//! A picture of a chart as the screen draws it: a screenshot of the next
//! frame, cut to the chart and its legend, then exported with its numbers.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui::{ColorImage, Context, Rect};

use crate::{ChartShot, ChartStamp, ExportedChart, Workbench};

/// The picture asked for, until it is taken.
#[derive(Default)]
pub(in crate::ui) struct PictureTaker {
    pending: Option<Pending>,
}

/// What a picture is for, and where the screenshot arrives.
struct Pending {
    chart: ExportedChart,
    stamp: ChartStamp,
    drawn: String,
    /// The chart and its legend, in points.
    part: Rect,
    destination: PathBuf,
    /// Filled by the window once it has drawn the next frame.
    image: Arc<Mutex<Option<Arc<ColorImage>>>>,
}

impl PictureTaker {
    /// Whether a picture is being taken.
    pub(in crate::ui) fn is_taking(&self) -> bool {
        self.pending.is_some()
    }

    /// Asks the window for a screenshot of the next frame, for an export of
    /// `chart` in the state `stamp` into `destination`, with `part` of the
    /// screen and the words `drawn` on how it is drawn.
    pub(in crate::ui) fn ask(
        &mut self,
        ctx: &Context,
        (chart, stamp): (ExportedChart, ChartStamp),
        drawn: String,
        part: Rect,
        destination: PathBuf,
    ) {
        let image = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&image);
        let wake = ctx.clone();
        ctx.request_screenshot(move |shot| {
            *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(shot);
            wake.request_repaint();
        });
        self.pending = Some(Pending {
            chart,
            stamp,
            drawn,
            part,
            destination,
            image,
        });
    }

    /// Forgets the picture: a screenshot that arrives later is dropped.
    pub(in crate::ui) fn cancel(&mut self) {
        self.pending = None;
    }

    /// Exports the chart with its picture once the screenshot is there.
    /// Returns why the picture could not be used, if it could not.
    pub(in crate::ui) fn deliver(
        &mut self,
        ctx: &Context,
        workbench: &mut Workbench,
    ) -> Option<String> {
        let pending = self.pending.as_ref()?;
        let image = pending
            .image
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()?;
        let pending = self.pending.take()?;
        let scale = ctx.pixels_per_point();
        let to_pixel = |at: f32| (at * scale).round().max(0.0) as usize;
        let part = (
            to_pixel(pending.part.min.x),
            to_pixel(pending.part.min.y),
            to_pixel(pending.part.max.x),
            to_pixel(pending.part.max.y),
        );
        let screen = (image.as_raw(), image.width(), image.height());
        let Some(shot) = ChartShot::cut(pending.stamp, pending.drawn, screen, part) else {
            return Some(
                "The picture of the chart could not be taken: nothing was exported.".into(),
            );
        };
        workbench.export_chart(pending.chart, pending.destination, Some(shot));
        None
    }
}
