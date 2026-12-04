// SPDX-License-Identifier: MIT
//! Palette (dark only) and layout constants: the ZeroStack family look with ZeroAIComposer's pink as the accent.

use crate::canvas::Rgb;

pub const BACKGROUND: Rgb = 0x101016;
pub const SURFACE: Rgb = 0x1b1520;
pub const BAR: Rgb = 0x0b0b10;
pub const BORDER: Rgb = 0x473a52;
pub const TEXT: Rgb = 0xf1ebd8;
pub const CREAM: Rgb = 0xece6d3;
pub const ACCENT: Rgb = 0xb8286f;
pub const PRIMARY: Rgb = 0xff8fc8;
pub const SECOND: Rgb = 0x6fe3ff;
pub const OK: Rgb = 0x7fd48a;
pub const ERROR: Rgb = 0xe88080;
pub const DIM: Rgb = 0xa79f9a;
pub const SELECTED_ROW: Rgb = 0x35182c;

pub const INSET: i32 = 4;
pub const BAR_H: i32 = 18;
pub const FOOT_H: i32 = 18;
pub const INNER_W: i32 = crate::SCREEN_W - 2 * INSET;
pub const CONTENT_TOP: i32 = INSET + BAR_H; // 22
pub const FOOT_TOP: i32 = crate::SCREEN_H - INSET - FOOT_H; // 148
