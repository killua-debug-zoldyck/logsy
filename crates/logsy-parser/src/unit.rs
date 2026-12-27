/// The unit of a numeric field's values, from a fixed catalogue so that
/// charts can label axes and compare series consistently.
///
/// Values are not converted between units: a field's unit describes what its
/// captured numbers mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    /// `ns`
    Nanoseconds,
    /// `us`
    Microseconds,
    /// `ms`
    Milliseconds,
    /// `s`
    Seconds,
    /// `min`
    Minutes,
    /// `h`
    Hours,
    /// `B`
    Bytes,
    /// `KB` (1000 bytes)
    Kilobytes,
    /// `MB` (1000² bytes)
    Megabytes,
    /// `GB` (1000³ bytes)
    Gigabytes,
    /// `KiB` (1024 bytes)
    Kibibytes,
    /// `MiB` (1024² bytes)
    Mebibytes,
    /// `GiB` (1024³ bytes)
    Gibibytes,
    /// `%`
    Percent,
    /// `count`: a number of things, such as queued items.
    Count,
}

impl Unit {
    /// Every unit, in catalogue order.
    pub const ALL: [Self; 15] = [
        Self::Nanoseconds,
        Self::Microseconds,
        Self::Milliseconds,
        Self::Seconds,
        Self::Minutes,
        Self::Hours,
        Self::Bytes,
        Self::Kilobytes,
        Self::Megabytes,
        Self::Gigabytes,
        Self::Kibibytes,
        Self::Mebibytes,
        Self::Gibibytes,
        Self::Percent,
        Self::Count,
    ];

    /// The symbol written in profiles, such as `ms`.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Nanoseconds => "ns",
            Self::Microseconds => "us",
            Self::Milliseconds => "ms",
            Self::Seconds => "s",
            Self::Minutes => "min",
            Self::Hours => "h",
            Self::Bytes => "B",
            Self::Kilobytes => "KB",
            Self::Megabytes => "MB",
            Self::Gigabytes => "GB",
            Self::Kibibytes => "KiB",
            Self::Mebibytes => "MiB",
            Self::Gibibytes => "GiB",
            Self::Percent => "%",
            Self::Count => "count",
        }
    }

    /// The unit written as `symbol`, matched exactly (case matters: `B` is
    /// bytes).
    pub fn from_symbol(symbol: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|unit| unit.symbol() == symbol)
    }

    /// Every symbol, comma-separated, for error messages.
    pub fn catalogue() -> String {
        let symbols: Vec<_> = Self::ALL.iter().map(|unit| unit.symbol()).collect();
        symbols.join(", ")
    }
}
