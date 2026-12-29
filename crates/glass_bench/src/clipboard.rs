use anyhow::Result;

use crate::window::WindowApp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Standard,
    Primary,
}

pub trait Clipboard {
    fn read(&mut self, from: Selection) -> Result<String>;
    fn write(&mut self, text: String) -> Result<()>;
}

pub fn pump<'a, A: WindowApp + ?Sized>(
    app: &mut A,
    board: Option<&mut (dyn Clipboard + 'a)>,
) -> bool {
    let copied = app.copied();
    let standard = app.paste_requested().then_some(Selection::Standard);
    let primary = app.primary_paste_requested().then_some(Selection::Primary);
    let from = standard.or(primary);
    let Some(board) = board else {
        if copied.is_some() || from.is_some() {
            log::warn!("there is no clipboard here");
        }
        return false;
    };
    if let Some(text) = copied {
        let bytes = text.len();
        match board.write(text) {
            Ok(()) => log::info!("copied {bytes} bytes"),
            Err(e) => log::warn!("could not copy: {e:#}"),
        }
    }
    let Some(from) = from else {
        return false;
    };
    match board.read(from) {
        Ok(text) => {
            log::info!("pasting {} bytes from {from:?}", text.len());
            app.paste(&text);
            true
        }
        Err(e) => {
            log::warn!("nothing to paste from {from:?}: {e:#}");
            false
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
impl Clipboard for smithay_clipboard::Clipboard {
    fn read(&mut self, from: Selection) -> Result<String> {
        Ok(match from {
            Selection::Standard => self.load()?,
            Selection::Primary => self.load_primary()?,
        })
    }

    fn write(&mut self, text: String) -> Result<()> {
        self.store(text);
        Ok(())
    }
}

#[cfg(all(feature = "winit", not(any(target_os = "android", target_os = "ios"))))]
impl Clipboard for arboard::Clipboard {
    fn read(&mut self, from: Selection) -> Result<String> {
        match from {
            Selection::Standard => Ok(self.get_text()?),
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            Selection::Primary => {
                use arboard::{GetExtLinux, LinuxClipboardKind};
                Ok(self.get().clipboard(LinuxClipboardKind::Primary).text()?)
            }
            #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
            Selection::Primary => anyhow::bail!("this platform has no primary selection"),
        }
    }

    fn write(&mut self, text: String) -> Result<()> {
        Ok(self.set_text(text)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glass_bench_render::{Painter, Renderer};

    #[derive(Default)]
    struct App {
        out: Option<String>,
        want: bool,
        want_primary: bool,
        got: Vec<String>,
    }

    impl WindowApp for App {
        fn copied(&mut self) -> Option<String> {
            self.out.take()
        }
        fn paste_requested(&mut self) -> bool {
            std::mem::take(&mut self.want)
        }
        fn primary_paste_requested(&mut self) -> bool {
            std::mem::take(&mut self.want_primary)
        }
        fn paste(&mut self, text: &str) {
            self.got.push(text.to_string());
        }
        fn frame(&mut self, _: &mut Renderer, _: f32, _: f32, _: f32) -> Painter {
            Painter::new(1.0, 1.0)
        }
    }

    #[derive(Default)]
    struct Board {
        standard: String,
        primary: Option<String>,
    }

    impl Clipboard for Board {
        fn read(&mut self, from: Selection) -> Result<String> {
            match from {
                Selection::Standard => Ok(self.standard.clone()),
                Selection::Primary => self
                    .primary
                    .clone()
                    .ok_or_else(|| anyhow::anyhow!("no primary selection")),
            }
        }
        fn write(&mut self, text: String) -> Result<()> {
            self.standard = text;
            Ok(())
        }
    }

    #[test]
    fn copied_text_is_written_and_a_paste_request_reads_it_back() {
        let mut board = Board::default();
        let mut app = App {
            out: Some("abc".into()),
            want: true,
            ..App::default()
        };
        assert!(pump(&mut app, Some(&mut board)));
        assert_eq!(board.standard, "abc");
        assert_eq!(app.got, ["abc"]);
        assert!(!pump(&mut app, Some(&mut board)));
    }

    #[test]
    fn a_primary_paste_reads_the_primary_selection_and_a_missing_one_pastes_nothing() {
        let mut board = Board {
            standard: "no".into(),
            primary: Some("middle".into()),
        };
        let mut app = App {
            want_primary: true,
            ..App::default()
        };
        assert!(pump(&mut app, Some(&mut board)));
        assert_eq!(app.got, ["middle"]);
        board.primary = None;
        app.want_primary = true;
        assert!(!pump(&mut app, Some(&mut board)));
        app.want = true;
        assert!(!pump(&mut app, None));
        assert!(!app.want);
    }
}
