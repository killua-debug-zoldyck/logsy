//! What a profile makes of one source, before the user decides to read it
//! that way: the request, the task that reads and its answer.

mod invalid_texts;
mod preview_request;
mod preview_state;
mod preview_task;

pub use invalid_texts::InvalidTexts;
pub use preview_request::PreviewFrom;
pub use preview_state::{ActivePreview, PreviewReport, PreviewStage, ProfileFault};
pub(crate) use preview_task::PreviewFailure;
pub(crate) use preview_task::PreviewJob;
