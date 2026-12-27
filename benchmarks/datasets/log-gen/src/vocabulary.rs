//! Fixed word lists for generated records. Changing any list changes every
//! generated dataset (see `Rng`).

/// Severities and their weights out of 100.
pub(crate) const SEVERITIES: [(&str, u64); 6] = [
    ("TRACE", 5),
    ("DEBUG", 15),
    ("INFO", 60),
    ("WARN", 12),
    ("ERROR", 7),
    ("FATAL", 1),
];

/// Messages. Some contain non-ASCII text so that every encoding carries
/// multi-byte characters.
pub(crate) const MESSAGES: [&str; 16] = [
    "Request completed",
    "Request started",
    "Cache hit",
    "Cache miss",
    "Retrying operation",
    "Connection opened",
    "Connection closed",
    "Queue depth sampled",
    "Configuration reloaded",
    "Batch flushed",
    "Report uploaded for Zürich",
    "Heartbeat from 東京 region",
    "User session renewed",
    "Payment authorised",
    "Timeout waiting for lock",
    "Scheduled job finished",
];

pub(crate) const EXCEPTIONS: [&str; 5] = [
    "InvalidOperationException: Sequence contains no elements",
    "NullReferenceException: Object reference not set to an instance of an object",
    "TimeoutException: The operation has timed out",
    "IO.IOException: The process cannot access the file because it is being used by another process",
    "ArgumentOutOfRangeException: Index was out of range",
];

pub(crate) const CLASSES: [&str; 6] = [
    "OrderService",
    "PaymentGateway",
    "SessionStore",
    "ReportWriter",
    "QueueConsumer",
    "CacheClient",
];

pub(crate) const METHODS: [&str; 6] = [
    "Process",
    "HandleAsync",
    "Flush",
    "Load",
    "Execute",
    "TryDequeue",
];

/// Repeated to pad long lines.
pub(crate) const PADDING: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
