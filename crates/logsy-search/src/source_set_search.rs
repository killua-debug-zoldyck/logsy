use std::path::PathBuf;

use logsy_model::{CancellationToken, SourceId};
use rayon::prelude::{IntoParallelRefIterator, ParallelIterator};

use crate::{
    Query, SearchConfig, SearchError, SearchOutcome, SearchSink, SearchSummary, search_path,
};

/// One source of a multi-source search: its identity and where it is.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SearchSource {
    /// The source's identity; results are ordered by it.
    pub id: SourceId,
    /// Its path.
    pub path: PathBuf,
}

/// How searching one source of a multi-source search ended.
#[derive(Debug)]
pub struct SourceReport {
    /// The source.
    pub id: SourceId,
    /// Its path.
    pub path: PathBuf,
    /// The outcome, or why the source could not be searched (for example
    /// an `OpenFailure` such as access denied). One source's failure never
    /// stops the others.
    pub result: Result<SearchOutcome, SearchError>,
}

/// Searches every source in `sources` for `query`, in parallel on Rayon's
/// global pool (ADR 0002), and reports each exactly once. Each source is
/// itself searched in parallel segments on the same pool, by
/// [`search_source`](crate::search_source), whose waiting runs other work of
/// the pool, so the sources share the pool's threads without blocking each
/// other.
///
/// For each source, `open_sink` makes the sink that receives its matches and
/// progress on the worker thread, and `on_done` then receives the source's
/// report and that sink, for example to merge its matches into
/// [`SearchResults`](crate::SearchResults), which keeps the same results
/// whatever order sources finish in. Both callbacks may run on several
/// threads at once. Sources are searched by path with [`search_path`];
/// cancelling `cancel` stops running sources at their next check and reports
/// sources not yet started as cancelled.
pub fn search_sources<S: SearchSink>(
    sources: &[SearchSource],
    query: &Query,
    config: &SearchConfig,
    cancel: &CancellationToken,
    open_sink: impl Fn(&SearchSource) -> S + Sync,
    on_done: impl Fn(SourceReport, S) + Sync,
) {
    sources.par_iter().for_each(|source| {
        let mut sink = open_sink(source);
        let result = if cancel.is_cancelled() {
            Ok(SearchOutcome::Cancelled(SearchSummary::default()))
        } else {
            search_path(&source.path, query, config, cancel, &mut sink)
        };
        on_done(
            SourceReport {
                id: source.id,
                path: source.path.clone(),
                result,
            },
            sink,
        );
    });
}
