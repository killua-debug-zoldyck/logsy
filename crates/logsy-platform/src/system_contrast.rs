//! Whether Windows High Contrast is on, and the colours of its theme, through
//! Win32 `SystemParametersInfoW` and `GetSysColor`.
//!
//! Safe Rust is not enough here: the standard library exposes neither call,
//! so this module calls Win32 through `windows-sys`. It allows `unsafe` for
//! those two reads only (ADR 0023), and every block states why it is sound.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::io;

use windows_sys::Win32::Graphics::Gdi::{
    COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, COLOR_WINDOW,
    COLOR_WINDOWTEXT, GetSysColor, SYS_COLOR_INDEX,
};
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};

/// One colour of the system, in sRGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SystemColour {
    /// Red, 0 to 255.
    pub red: u8,
    /// Green, 0 to 255.
    pub green: u8,
    /// Blue, 0 to 255.
    pub blue: u8,
}

/// The colours of the contrast theme that is on. A theme keeps each text
/// colour readable on the background named with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContrastColours {
    /// Behind text (`COLOR_WINDOW`).
    pub background: SystemColour,
    /// Text on [`background`](Self::background) (`COLOR_WINDOWTEXT`).
    pub text: SystemColour,
    /// Hyperlinks on [`background`](Self::background) (`COLOR_HOTLIGHT`).
    pub hyperlink: SystemColour,
    /// Inactive text on [`background`](Self::background) (`COLOR_GRAYTEXT`).
    pub inactive_text: SystemColour,
    /// Behind selected text (`COLOR_HIGHLIGHT`).
    pub selected_background: SystemColour,
    /// Text on [`selected_background`](Self::selected_background)
    /// (`COLOR_HIGHLIGHTTEXT`).
    pub selected_text: SystemColour,
}

/// The colours of the contrast theme, or `None` while High Contrast is off.
///
/// # Errors
///
/// Returns the Win32 error if Windows does not answer whether High Contrast
/// is on.
pub fn system_contrast() -> io::Result<Option<ContrastColours>> {
    if !is_high_contrast_on()? {
        return Ok(None);
    }
    Ok(Some(ContrastColours {
        background: system_colour(COLOR_WINDOW),
        text: system_colour(COLOR_WINDOWTEXT),
        hyperlink: system_colour(COLOR_HOTLIGHT),
        inactive_text: system_colour(COLOR_GRAYTEXT),
        selected_background: system_colour(COLOR_HIGHLIGHT),
        selected_text: system_colour(COLOR_HIGHLIGHTTEXT),
    }))
}

fn is_high_contrast_on() -> io::Result<bool> {
    // The structure is a dozen bytes; the cast cannot truncate.
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut setting = HIGHCONTRASTW {
        cbSize: size,
        ..HIGHCONTRASTW::default()
    };
    let buffer: *mut c_void = std::ptr::from_mut(&mut setting).cast();
    // SAFETY: `buffer` points to `setting`, a live, writable, initialised
    // `HIGHCONTRASTW` whose `cbSize` and the `uiParam` argument are both its
    // exact size, as `SPI_GETHIGHCONTRAST` requires, so the call writes only
    // within it. It writes integers and a pointer to a string that the system
    // owns; the pointer is never read here. No setting is changed: the last
    // argument asks for no update.
    let succeeded = unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, buffer, 0) };
    if succeeded == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(setting.dwFlags & HCF_HIGHCONTRASTON != 0)
}

fn system_colour(index: SYS_COLOR_INDEX) -> SystemColour {
    // SAFETY: `GetSysColor` takes the index by value and touches no memory of
    // the caller. Every index passed here is a `COLOR_` constant that Windows
    // defines; an unknown one would only give 0.
    from_colorref(unsafe { GetSysColor(index) })
}

/// A colour as Win32 gives it: `0x00BBGGRR`.
fn from_colorref(colorref: u32) -> SystemColour {
    let [red, green, blue, _] = colorref.to_le_bytes();
    SystemColour { red, green, blue }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colorref_has_red_in_its_lowest_byte() {
        let colour = from_colorref(0x00_33_22_11);
        assert_eq!(
            colour,
            SystemColour {
                red: 0x11,
                green: 0x22,
                blue: 0x33
            }
        );
    }

    #[test]
    fn the_highest_byte_of_a_colorref_is_ignored() {
        assert_eq!(from_colorref(0xFF_00_00_00), from_colorref(0));
        assert_eq!(from_colorref(0xFF_FF_FF_FF), from_colorref(0x00_FF_FF_FF));
    }
}
