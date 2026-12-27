use std::ops::Range;
use std::sync::Arc;

use logsy_model::ByteOffset;
use logsy_search::{SearchMatch, SearchOutcome};

use crate::search::{Findings, SearchJob, StepFrom, WaitsFrom, read_result_text};
use crate::{
    ActiveSearch, LineStart, Marked, OpenView, OrchestratorConfig, OrchestratorError, ResultText,
    SearchInput, SearchStage, Step, TaskOutcome, UpdateKind, ViewId, Workbench,
};

/// Threads for searching: one for the search, and one for the texts of the
/// lists, of results and of bookmarks. They are not those that read the rows,
/// so a search never holds up scrolling.
const WORKERS: usize = 2;
/// Requests that can wait: a new search while the replaced one ends, and the
/// same for texts.
const WAITING_TASKS: usize = 4;
/// Answers that can wait. The matches do not go through this queue.
const WAITING_ANSWERS: usize = 8;

/// The sizes of the threads and queues for searching.
pub(super) fn workers() -> Result<OrchestratorConfig, OrchestratorError> {
    OrchestratorConfig::new(WORKERS, WAITING_TASKS, WAITING_ANSWERS)
}

/// What a task of a search or of a list ends with.
pub(super) enum SearchAnswer {
    Ended(Result<SearchOutcome, String>),
    Texts(Vec<(u64, Result<ResultText, String>)>),
    Bookmarks(Vec<(Marked, Result<LineStart, String>)>),
}

const SEARCH: ViewId = ViewId::from_raw(0);
const TEXTS: ViewId = ViewId::from_raw(1);
pub(super) const BOOKMARK_TEXTS: ViewId = ViewId::from_raw(2);

/// Searching the file of the tab that is shown. There is one search at a time;
/// a new one, also in another file, takes the place of the one before.
impl Workbench {
    /// Searches the file that is shown for `input`, and goes to the first
    /// match from the first row in view on, or from the start of the file if
    /// the view follows the newest line. If the user moves the view before
    /// that match is found, it stays where it is.
    ///
    /// Every problem, also with the pattern, is in the search's
    /// [`stage`](ActiveSearch::stage). Does nothing if no file is shown.
    pub fn search(&mut self, input: SearchInput) {
        let Some(view) = self.view() else {
            return;
        };
        let source = view.source.id();
        let now = view.now.clone();
        let generation = now.index.generation();
        let Ok(encoding) = now.index.index(generation).map(|index| index.encoding()) else {
            return;
        };
        let top = view.rows.top().offset;
        let waits_from = if view.follow.is_following() {
            WaitsFrom {
                from: ByteOffset::new(0),
                top: None,
            }
        } else {
            WaitsFrom {
                from: top,
                top: Some(top),
            }
        };
        let limits = self.config.search;
        let findings = Arc::new(Findings::new(limits.cap, now.source_len));
        let job = SearchJob {
            source,
            reader: Arc::clone(&now.reader),
            encoding,
            input: input.clone(),
            limits,
            findings: Arc::clone(&findings),
            signal: Arc::clone(&self.signal),
        };
        let mut search = ActiveSearch::new(
            source, generation, now.reader, encoding, findings, input, waits_from,
        );
        self.end_search();
        let submitted = self.searches.submit(SEARCH, move |context| {
            let ended = job.run(context.cancellation_token());
            TaskOutcome::Completed(SearchAnswer::Ended(ended))
        });
        match submitted {
            Ok(epoch) => search.started(epoch),
            Err(error) => search.ended(SearchStage::Failed(error.to_string())),
        }
        self.search = Some(search);
    }

    /// The search, running or ended.
    pub fn active_search(&self) -> Option<&ActiveSearch> {
        self.search.as_ref()
    }

    /// Stops the search. What it found stays.
    pub fn stop_search(&mut self) {
        self.searches.cancel(SEARCH);
    }

    /// Stops the search and forgets it, with its results.
    pub fn end_search(&mut self) {
        self.searches.close_view(SEARCH);
        self.searches.close_view(TEXTS);
        self.search = None;
    }

    /// Goes to the next or the previous match, from the current one or from
    /// where the user has clicked since. At the ends it goes on at the other
    /// one, if every match of the file is known;
    /// [`notice`](ActiveSearch::notice) says so, or why it stays.
    ///
    /// Does nothing if the file that is shown is not the one that was searched.
    pub fn step_match(&mut self, way: Step) {
        self.go_to_match(|view, search| {
            let from = from(view, search);
            search.step(from, way)
        });
    }

    /// Goes to the result at `index` in the list.
    pub fn go_to_result(&mut self, index: u64) {
        self.go_to_match(|_, search| search.pick(index));
    }

    /// Reads the text of the results `shown`, in a task, as far as it is not
    /// there yet. [`ActiveSearch::text`] has it later. Call it in every frame
    /// with what the list shows.
    pub fn read_results(&mut self, shown: Range<u64>) {
        let limit = self.config.search.text;
        let Some(search) = &mut self.search else {
            return;
        };
        let Some(wanted) = search.want_texts(shown) else {
            return;
        };
        let (reader, encoding) = (Arc::clone(&search.reader), search.encoding);
        let submitted = self.searches.submit(TEXTS, move |context| {
            let mut texts = Vec::with_capacity(wanted.len());
            for (index, found) in &wanted {
                if context.is_cancelled() {
                    return TaskOutcome::Cancelled;
                }
                let text = read_result_text(&reader, encoding, found, limit);
                texts.push((*index, text.map_err(|error| error.to_string())));
            }
            TaskOutcome::Completed(SearchAnswer::Texts(texts))
        });
        if submitted.is_err() {
            // Ask again in the next frame.
            search.take_texts(Vec::new());
            self.signal.updated();
        }
    }

    /// Takes over what the tasks of the search found.
    pub(super) fn poll_search(&mut self) {
        for _ in 0..WAITING_ANSWERS {
            let Some(update) = self.searches.try_next_update() else {
                break;
            };
            if update.view == BOOKMARK_TEXTS {
                let texts = match update.kind {
                    UpdateKind::Finished(TaskOutcome::Completed(SearchAnswer::Bookmarks(
                        texts,
                    ))) => texts,
                    _ => Vec::new(),
                };
                self.take_bookmark_texts(texts);
                continue;
            }
            let Some(search) = &mut self.search else {
                continue;
            };
            match (update.view == TEXTS, update.kind) {
                (_, UpdateKind::Finished(TaskOutcome::Completed(SearchAnswer::Texts(texts)))) => {
                    search.take_texts(texts);
                }
                (true, UpdateKind::Finished(_)) => search.take_texts(Vec::new()),
                (false, UpdateKind::Finished(outcome)) => search.ended(stage(outcome)),
                (_, UpdateKind::Partial(_) | UpdateKind::Progress(_)) => {}
            }
        }
        self.check_search();
        self.go_to_first_match();
    }

    /// Ends the search with its file, and says so if that is another one now.
    fn check_search(&mut self) {
        let Some(search) = &mut self.search else {
            return;
        };
        if self.session.source(search.source()).is_none() {
            self.end_search();
            return;
        }
        let now = self.sources.get(&search.source());
        let generation = now.map(|now| now.index.generation());
        if !search.is_stale() && generation.is_some_and(|now| now != search.generation()) {
            search.make_stale();
            self.searches.cancel(SEARCH);
        }
    }

    fn go_to_first_match(&mut self) {
        let Some(waits) = self.search.as_ref().and_then(|search| search.waits_from) else {
            return;
        };
        self.go_to_match(|view, search| {
            let top = (!view.follow.is_following()).then(|| view.rows.top().offset);
            if top != waits.top {
                search.waits_from = None;
                return None;
            }
            search.first_match()
        });
    }

    /// Goes to the match that `choose` gives, if the searched file is shown.
    fn go_to_match(
        &mut self,
        choose: impl FnOnce(&OpenView<'_>, &mut ActiveSearch) -> Option<SearchMatch>,
    ) {
        // Out of its place, because the view borrows the rest.
        let Some(mut search) = self.search.take() else {
            return;
        };
        let source = search.source();
        if let Some(mut view) = self.view().filter(|view| view.source.id() == source)
            && let Some(found) = choose(&view, &mut search)
        {
            let matched = found.matched;
            view.reveal(matched.start(), matched.end(), found.line.start());
        }
        self.search = Some(search);
    }
}

/// Where a step starts: behind the current match while it is selected, or else
/// at what the user selected, or at the first row in view.
fn from(view: &OpenView<'_>, search: &ActiveSearch) -> StepFrom {
    let generation = view.rows.generation();
    let selection = view.selection();
    let selection = selection.filter(|selection| selection.generation() == generation);
    let Some(selection) = selection else {
        return StepFrom::Place(if view.follow.is_following() {
            view.rows.content_start()
        } else {
            view.rows.top().offset
        });
    };
    let is_current = search.current().is_some_and(|current| {
        (current.matched.start(), current.matched.end()) == (selection.start(), selection.end())
    });
    if is_current || !selection.is_empty() {
        StepFrom::Behind(selection.start())
    } else {
        StepFrom::Place(selection.start())
    }
}

fn stage(outcome: TaskOutcome<SearchAnswer>) -> SearchStage {
    match outcome {
        TaskOutcome::Completed(SearchAnswer::Ended(Ok(SearchOutcome::Complete(summary)))) => {
            SearchStage::Complete(summary)
        }
        TaskOutcome::Completed(SearchAnswer::Ended(Err(reason))) => SearchStage::Failed(reason),
        TaskOutcome::Panicked => SearchStage::Failed(
            "Logsy failed while it searched the file; the console has the details".to_owned(),
        ),
        TaskOutcome::Completed(_) | TaskOutcome::Cancelled => SearchStage::Stopped,
    }
}
