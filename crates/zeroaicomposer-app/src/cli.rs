// SPDX-License-Identifier: MIT
//! The command line. APPLaunch gives no argument; the others are for captures and measures, and a mistyped one is said
//! rather than taken for a plain launch.

use std::path::PathBuf;

use zeroaicomposer_core::music::{Form, FORMS};
use zeroaicomposer_core::network::STYLE_COUNT;
use zeroaicomposer_ui::Lang;

pub const USAGE: &str = "\
usage: zeroaicomposer [OPTIONS]

Without an option the app runs on the CardputerZero's screen.

  --png OUT.png        draw one screen into a file and leave (no screen, no keyboard)
    --scene NAME       studio, writing, player, library or surf
    --menu             with the player: the export menu open
    --at SECONDS       with the player or the surf: this far into the melody
    --help-at SECONDS  the help, this far into its demo
  --style N            start on style 0 to 15
  --form N             start on length 0 (short) to 4 (epic)
  --lang CODE          fr, en, ja or zh
  --seed N             the same melodies each time
  --demo-wav OUT.wav   write the tune of the help and leave
  --bench              measure what matters on a small processor and leave
  -h, --help           this text
  -V, --version        the version
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shot {
    #[default]
    Studio,
    Writing,
    Player,
    Library,
    Surf,
}

#[derive(Debug, Default, PartialEq)]
pub struct Options {
    pub png: Option<PathBuf>,
    pub scene: Shot,
    pub menu: bool,
    pub at: Option<f32>,
    pub help_at: Option<f32>,
    pub style: Option<u8>,
    pub form: Option<Form>,
    pub lang: Option<Lang>,
    pub seed: Option<u64>,
    pub bench: bool,
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    DemoWav(PathBuf),
    Run(Box<Options>),
}

/// Seconds: a number that a clock can count to.
fn seconds(value: &str) -> Option<f32> {
    value.parse().ok().filter(|s| (0.0..=86_400.0).contains(s))
}

/// The arguments after the name of the program.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut o = Options::default();
    let mut demo = None;
    // options that only say something about a picture
    let mut picture_only = None;
    while let Some(name) = args.next() {
        let mut value = || args.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("{name} needs a value"));
        let bad = |v: &str| format!("{name}: {v:?} is not one of the values it takes");
        match name.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "--png" => o.png = Some(value()?.into()),
            "--demo-wav" => demo = Some(PathBuf::from(value()?)),
            "--bench" => o.bench = true,
            "--menu" => (o.menu, picture_only) = (true, Some("--menu")),
            "--scene" => {
                let v = value()?;
                o.scene = match v.as_str() {
                    "studio" => Shot::Studio,
                    "writing" => Shot::Writing,
                    "player" => Shot::Player,
                    "library" => Shot::Library,
                    "surf" => Shot::Surf,
                    _ => return Err(bad(&v)),
                };
                picture_only = Some("--scene");
            }
            "--at" => {
                let v = value()?;
                (o.at, picture_only) = (Some(seconds(&v).ok_or_else(|| bad(&v))?), Some("--at"));
            }
            "--help-at" => {
                let v = value()?;
                (o.help_at, picture_only) = (Some(seconds(&v).ok_or_else(|| bad(&v))?), Some("--help-at"));
            }
            "--style" => {
                let v = value()?;
                o.style = Some(v.parse().ok().filter(|s| usize::from(*s) < STYLE_COUNT).ok_or_else(|| bad(&v))?);
            }
            "--form" => {
                let v = value()?;
                o.form = Some(v.parse().ok().and_then(|i: usize| FORMS.get(i).copied()).ok_or_else(|| bad(&v))?);
            }
            "--lang" => {
                let v = value()?;
                let lang = Lang::from_code(&v);
                if lang.code() != v {
                    return Err(bad(&v));
                }
                o.lang = Some(lang);
            }
            "--seed" => {
                let v = value()?;
                o.seed = Some(v.parse().map_err(|_| bad(&v))?);
            }
            _ => return Err(format!("unknown argument {name:?}")),
        }
    }
    if let (Some(option), None) = (picture_only, &o.png) {
        return Err(format!("{option} goes with --png"));
    }
    Ok(demo.map_or_else(|| Command::Run(Box::new(o)), Command::DemoWav))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(line: &str) -> Result<Command, String> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_plain_launch_and_a_full_capture() {
        assert_eq!(of(""), Ok(Command::Run(Box::default())));
        let Ok(Command::Run(o)) = of("--png a.png --scene surf --at 2.5 --style 15 --form 4 --lang ja --seed 7 --menu --help-at 1") else {
            panic!("refused")
        };
        assert_eq!((o.scene, o.at, o.help_at, o.menu), (Shot::Surf, Some(2.5), Some(1.0), true));
        assert_eq!((o.style, o.form, o.lang, o.seed), (Some(15), Some(Form::Epic), Some(Lang::Ja), Some(7)));
        assert_eq!(of("--help"), Ok(Command::Help));
        assert_eq!(of("-V"), Ok(Command::Version));
        assert_eq!(of("--demo-wav d.wav"), Ok(Command::DemoWav("d.wav".into())));
    }

    #[test]
    fn mistakes_are_refused_rather_than_ignored() {
        for line in [
            "--pgn out.png",
            "--png",
            "--png --bench",
            "out.png",
            "--png a --scene sruf",
            "--png a --at soon",
            "--png a --at -1",
            "--png a --at inf",
            "--style 16",
            "--form 5",
            "--lang de",
            "--seed x",
            "--scene surf",
            "--menu",
        ] {
            assert!(of(line).is_err(), "{line}");
        }
    }
}
