use alloc::string::{String, ToString};
use alloc::vec::Vec;

use glass_bench_soft::PixelFormat;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeFormat {
    Rgb,
    Bgr,
    Bitmask { red: u32, green: u32, blue: u32 },
    BltOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeInfo {
    pub index: usize,
    pub w: usize,
    pub h: usize,
    pub stride: usize,
    pub format: ModeFormat,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejected {
    pub index: usize,
    pub reason: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wanted {
    Largest,
    Size(usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Direct(PixelFormat),
    Blt,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub chosen: Option<(ModeInfo, Route)>,
    pub rejected: Vec<Rejected>,
    pub note: String,
}

pub fn parse_wanted(conf: &str) -> Wanted {
    for line in conf.lines() {
        let line = line.trim();
        let Some(v) = line.strip_prefix("mode=") else {
            continue;
        };
        let v = v.trim();
        if let Some((a, b)) = v.split_once('x')
            && let (Ok(w), Ok(h)) = (a.trim().parse(), b.trim().parse())
        {
            return Wanted::Size(w, h);
        }
    }
    Wanted::Largest
}

fn route_for(m: &ModeInfo) -> Result<Route, &'static str> {
    match m.format {
        ModeFormat::Rgb => Ok(Route::Direct(PixelFormat::Rgb)),
        ModeFormat::Bgr => Ok(Route::Direct(PixelFormat::Bgr)),
        ModeFormat::Bitmask { red, green, blue } => {
            let f = PixelFormat::Bitmask { red, green, blue };
            if f.usable() {
                Ok(Route::Direct(f))
            } else {
                Ok(Route::Blt)
            }
        }
        ModeFormat::BltOnly => Ok(Route::Blt),
    }
}

pub fn choose(modes: &[ModeInfo], wanted: &Wanted) -> Plan {
    let mut rejected = Vec::new();
    let mut best: Option<(ModeInfo, Route)> = None;
    let mut note = String::new();
    for m in modes {
        if m.w < 320 || m.h < 200 {
            rejected.push(Rejected {
                index: m.index,
                reason: "smaller than 320x200",
            });
            continue;
        }
        if m.stride < m.w {
            rejected.push(Rejected {
                index: m.index,
                reason: "stride smaller than width",
            });
            continue;
        }
        let Ok(route) = route_for(m) else { continue };
        if let Wanted::Size(w, h) = wanted {
            if m.w != *w || m.h != *h {
                rejected.push(Rejected {
                    index: m.index,
                    reason: "not the size named in the conf",
                });
                continue;
            }
        }
        let better = match &best {
            None => true,
            Some((b, br)) => {
                let direct = matches!(route, Route::Direct(_));
                let bdirect = matches!(br, Route::Direct(_));
                (direct, m.w * m.h) > (bdirect, b.w * b.h)
            }
        };
        if better {
            if let Some((b, _)) = best.take() {
                rejected.push(Rejected {
                    index: b.index,
                    reason: "a larger or direct mode exists",
                });
            }
            best = Some((*m, route));
        } else {
            rejected.push(Rejected {
                index: m.index,
                reason: "a larger or direct mode exists",
            });
        }
    }
    if best.is_none() {
        if let Wanted::Size(w, h) = wanted {
            note = alloc::format!("no mode {w}x{h}, falling back to the largest");
            return {
                let mut p = choose(modes, &Wanted::Largest);
                p.note = note;
                p
            };
        }
        note = "no usable graphics mode".to_string();
    }
    Plan {
        chosen: best,
        rejected,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn m(index: usize, w: usize, h: usize, format: ModeFormat) -> ModeInfo {
        ModeInfo {
            index,
            w,
            h,
            stride: w,
            format,
        }
    }

    #[test]
    fn picks_the_largest_direct_mode_and_never_assumes_a_size() {
        let modes = vec![
            m(0, 640, 480, ModeFormat::Bgr),
            m(1, 1920, 1080, ModeFormat::Rgb),
            m(2, 1280, 800, ModeFormat::Bgr),
            m(3, 3840, 2160, ModeFormat::BltOnly),
        ];
        let p = choose(&modes, &Wanted::Largest);
        let (c, r) = p.chosen.unwrap();
        assert_eq!((c.w, c.h), (1920, 1080));
        assert_eq!(r, Route::Direct(PixelFormat::Rgb));
        assert_eq!(p.rejected.len(), 3);
    }

    #[test]
    fn a_named_size_wins_and_a_missing_one_falls_back_with_a_note() {
        let modes = vec![
            m(0, 1024, 768, ModeFormat::Bgr),
            m(1, 1920, 1080, ModeFormat::Bgr),
        ];
        let p = choose(&modes, &Wanted::Size(1024, 768));
        assert_eq!(p.chosen.unwrap().0.index, 0);
        let p = choose(&modes, &Wanted::Size(800, 600));
        assert_eq!(p.chosen.unwrap().0.index, 1);
        assert!(p.note.contains("800x600"));
    }

    #[test]
    fn blt_only_and_broken_bitmasks_still_get_a_route() {
        let p = choose(&[m(0, 800, 600, ModeFormat::BltOnly)], &Wanted::Largest);
        assert_eq!(p.chosen.unwrap().1, Route::Blt);
        let bad = ModeFormat::Bitmask {
            red: 0xff,
            green: 0xff,
            blue: 0,
        };
        let p = choose(&[m(0, 800, 600, bad)], &Wanted::Largest);
        assert_eq!(p.chosen.unwrap().1, Route::Blt);
        let good = ModeFormat::Bitmask {
            red: 0xf800,
            green: 0x07e0,
            blue: 0x001f,
        };
        let p = choose(&[m(0, 800, 600, good)], &Wanted::Largest);
        assert!(matches!(p.chosen.unwrap().1, Route::Direct(_)));
    }

    #[test]
    fn tiny_modes_and_bad_strides_are_rejected_with_a_reason() {
        let mut bad = m(1, 800, 600, ModeFormat::Rgb);
        bad.stride = 100;
        let p = choose(&[m(0, 100, 100, ModeFormat::Rgb), bad], &Wanted::Largest);
        assert!(p.chosen.is_none());
        assert_eq!(p.rejected.len(), 2);
        assert!(!p.note.is_empty());
    }

    #[test]
    fn the_conf_names_a_size() {
        assert_eq!(parse_wanted("mode=1280x800\n"), Wanted::Size(1280, 800));
        assert_eq!(parse_wanted("x=1\nmode=auto"), Wanted::Largest);
        assert_eq!(parse_wanted(""), Wanted::Largest);
    }
}
