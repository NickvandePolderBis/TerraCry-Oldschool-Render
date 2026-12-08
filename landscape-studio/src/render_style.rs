//! Reversible image finishes for comparing nostalgic rendering directions.
//!
//! Applied after ray tracing and antialiasing to both preview and export. These
//! artistic interpretations do not emulate an operating system or Bryce engine.
//! Original is a byte-for-byte bypass; scene geometry and materials stay editable.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderStyle {
    #[default]
    Original,
    Bryce,
    Windows95,
    WindowsXp,
    WindowsVista,
}

impl RenderStyle {
    pub const ALL: [Self; 5] = [
        Self::Original,
        Self::Bryce,
        Self::Windows95,
        Self::WindowsXp,
        Self::WindowsVista,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Bryce => "Bryce-inspired",
            Self::Windows95 => "Windows 95",
            Self::WindowsXp => "Windows XP",
            Self::WindowsVista => "Windows Vista",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Original => "Unmodified renderer for comparison.",
            Self::Bryce => "Deep shadows, saturated color and cool highlights.",
            Self::Windows95 => "256-color RGB palette with ordered dithering.",
            Self::WindowsXp => "Bright midtones and vivid wallpaper-like greens and blues.",
            Self::WindowsVista => "Cool luminous highlights and softer contrast.",
        }
    }

    /// Finish RGB bytes once, after sampling, so dithering cannot alter AA decisions.
    pub fn apply(self, pixels: &mut [u8], width: u32) {
        if self == Self::Original || width == 0 {
            return;
        }
        const BAYER: [[f32; 4]; 4] = [
            [0., 8., 2., 10.],
            [12., 4., 14., 6.],
            [3., 11., 1., 9.],
            [15., 7., 13., 5.],
        ];
        for (index, pixel) in pixels.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let rgb = [pixel[0], pixel[1], pixel[2]].map(|v| v as f32 / 255.);
            let luminance = rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722;
            for channel in 0..3 {
                let value = rgb[channel];
                let finished = match self {
                    Self::Original => value,
                    Self::Bryce => {
                        let saturated = luminance + (value - luminance) * 1.22;
                        ((saturated - 0.5) * 1.16 + 0.5) * [0.98, 1.0, 1.06][channel]
                    }
                    Self::Windows95 => {
                        // 3:3:2 RGB is a deliberately constrained 256-color look.
                        let levels = [7., 7., 3.][channel];
                        let x = index % width as usize;
                        let y = index / width as usize;
                        let dither = (BAYER[y % 4][x % 4] + 0.5) / 16. - 0.5;
                        (value * levels + dither).round() / levels
                    }
                    Self::WindowsXp => {
                        let saturated = luminance + (value - luminance) * 1.18;
                        saturated.max(0.).powf(0.88) * [1.0, 1.04, 1.03][channel]
                    }
                    Self::WindowsVista => {
                        let lift = value * 0.90 + 0.04;
                        lift + luminance.powi(3) * [0.03, 0.07, 0.12][channel]
                    }
                };
                pixel[channel] = (finished.clamp(0., 1.) * 255.).round() as u8;
            }
        }
    }
}

#[cfg(test)]
#[path = "../Testing/unit/render_style.rs"]
mod tests;
