// SPDX-License-Identifier: MIT
//! Software renderer of the ZeroAIComposer screens (320x170): a pixel canvas, Noto text, a few widgets, the help demo
//! and its tune. The look (Famicom frame, canvas, fonts) is the one of the ZeroStack apps.

pub mod demo;
pub mod font;
pub mod i18n;
pub mod raster;
pub mod scenery;
pub mod screens;
pub mod style;
pub mod surf;
pub mod tune;
pub mod widgets;

pub use font::Fonts;
pub use i18n::{Lang, Str};
pub use zerostack_platform::canvas::{self, Canvas, Rgb};

pub const SCREEN_W: i32 = 320;
pub const SCREEN_H: i32 = 170;
