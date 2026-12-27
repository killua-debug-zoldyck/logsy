//! Contrast themes shown without changing Windows' settings.

use logsy_platform::{ContrastColours, SystemColour};

/// The colours of Windows' classic High Contrast Black theme.
pub(crate) fn high_contrast_black() -> ContrastColours {
    let rgb = |red, green, blue| SystemColour { red, green, blue };
    ContrastColours {
        background: rgb(0x00, 0x00, 0x00),
        text: rgb(0xFF, 0xFF, 0xFF),
        hyperlink: rgb(0xFF, 0xFF, 0x00),
        inactive_text: rgb(0x3F, 0xF2, 0x3F),
        selected_background: rgb(0x1A, 0xEB, 0xFF),
        selected_text: rgb(0x00, 0x00, 0x00),
    }
}

/// The colours of Windows' classic High Contrast White theme.
pub(crate) fn high_contrast_white() -> ContrastColours {
    let rgb = |red, green, blue| SystemColour { red, green, blue };
    ContrastColours {
        background: rgb(0xFF, 0xFF, 0xFF),
        text: rgb(0x00, 0x00, 0x00),
        hyperlink: rgb(0x00, 0x00, 0x9F),
        inactive_text: rgb(0x60, 0x00, 0x00),
        selected_background: rgb(0x37, 0x00, 0x6E),
        selected_text: rgb(0xFF, 0xFF, 0xFF),
    }
}
