//! Colour measures for the tests of the design tokens: WCAG 2 contrast, and
//! distance as seen with and without colour blindness.

use eframe::egui::Color32;

fn linear(value: u8) -> f64 {
    let value = f64::from(value) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// The WCAG 2 contrast ratio of two colours.
pub(crate) fn contrast(a: Color32, b: Color32) -> f64 {
    let luminance =
        |c: Color32| 0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b());
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// How colour vision is simulated: Machado, Oliveira and Fernandes (2009),
/// severity 1.0, on linear RGB, clipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Vision {
    Normal,
    Protan,
    Deutan,
    Tritan,
}

pub(crate) const VISIONS: [Vision; 4] = [
    Vision::Normal,
    Vision::Protan,
    Vision::Deutan,
    Vision::Tritan,
];

fn seen(color: Color32, vision: Vision) -> [f64; 3] {
    let rgb = [linear(color.r()), linear(color.g()), linear(color.b())];
    let matrix = match vision {
        Vision::Normal => return rgb,
        Vision::Protan => [
            [0.152286, 1.052583, -0.204868],
            [0.114503, 0.786281, 0.099216],
            [-0.003882, -0.048116, 1.051998],
        ],
        Vision::Deutan => [
            [0.367322, 0.860646, -0.227968],
            [0.280085, 0.672501, 0.047413],
            [-0.011820, 0.042940, 0.968881],
        ],
        Vision::Tritan => [
            [1.255528, -0.076749, -0.178779],
            [-0.078411, 0.930809, 0.147602],
            [0.004733, 0.691367, 0.303900],
        ],
    };
    matrix.map(|row| (0..3).map(|i| row[i] * rgb[i]).sum::<f64>().clamp(0.0, 1.0))
}

/// OKLab (Björn Ottosson, 2020) of linear RGB.
fn oklab([r, g, b]: [f64; 3]) -> [f64; 3] {
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

/// The distance of two colours as `vision` sees them, OKLab times 100.
pub(crate) fn distance(a: Color32, b: Color32, vision: Vision) -> f64 {
    let (a, b) = (oklab(seen(a, vision)), oklab(seen(b, vision)));
    100.0 * (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}
