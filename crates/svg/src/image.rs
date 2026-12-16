use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use resvg::tiny_skia;
use resvg::usvg;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SvgColor {
    Mono,
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SvgLimits {
    pub max_depth: u32,
    pub max_nodes: u32,
}

impl Default for SvgLimits {
    fn default() -> Self {
        SvgLimits {
            max_depth: usvg::DEFAULT_MAX_DEPTH,
            max_nodes: usvg::roxmltree::ParsingOptions::default().nodes_limit,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SvgError {
    Parse(String),
    Text,
    Image,
    EmptySize {
        w: u32,
        h: u32,
    },
    TooLarge {
        w: u32,
        h: u32,
        max_side: u32,
    },
    OverBudget {
        need: usize,
        budget: usize,
        used: usize,
    },
}

impl std::fmt::Display for SvgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SvgError::Parse(e) => write!(f, "svg parse failed: {e}"),
            SvgError::Text => write!(
                f,
                "svg has a text element: glass_bench_svg loads no fonts, convert the text to paths"
            ),
            SvgError::Image => write!(
                f,
                "svg has an image element: external files and raster decoding are off"
            ),
            SvgError::EmptySize { w, h } => write!(f, "raster size {w}x{h} has no pixels"),
            SvgError::TooLarge { w, h, max_side } => write!(
                f,
                "raster size {w}x{h} exceeds the uploader's max texture side {max_side}"
            ),
            SvgError::OverBudget { need, budget, used } => write!(
                f,
                "raster needs {need} bytes, cache budget {budget} bytes has {used} in use by this frame"
            ),
        }
    }
}

impl std::error::Error for SvgError {}

#[derive(Clone)]
pub struct SvgImage {
    tree: Arc<usvg::Tree>,
    width: f32,
    height: f32,
    inv_width: f32,
    inv_height: f32,
    color: SvgColor,
    hash: u64,
}

impl std::fmt::Debug for SvgImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SvgImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("color", &self.color)
            .field("hash", &self.hash)
            .finish()
    }
}

const SVG_NS: &str = "http://www.w3.org/2000/svg";

fn refused_element(doc: &usvg::roxmltree::Document) -> Option<SvgError> {
    doc.descendants()
        .filter(|n| n.is_element() && n.tag_name().namespace() == Some(SVG_NS))
        .find_map(|n| match n.tag_name().name() {
            "text" => Some(SvgError::Text),
            "image" => Some(SvgError::Image),
            _ => None,
        })
}

fn no_external() -> usvg::Resolvers<'static> {
    usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            resolve_string: Box::new(|_, _, _| None),
        },
    }
}

impl SvgImage {
    pub fn parse(bytes: &[u8], color: SvgColor) -> Result<SvgImage, SvgError> {
        SvgImage::parse_with(bytes, color, SvgLimits::default())
    }

    pub fn parse_with(
        bytes: &[u8],
        color: SvgColor,
        limits: SvgLimits,
    ) -> Result<SvgImage, SvgError> {
        let text = std::str::from_utf8(bytes).map_err(|e| SvgError::Parse(e.to_string()))?;
        let xml_opt = usvg::roxmltree::ParsingOptions {
            allow_dtd: true,
            nodes_limit: limits.max_nodes,
            ..Default::default()
        };
        let doc = usvg::roxmltree::Document::parse_with_options(text, xml_opt)
            .map_err(|e| SvgError::Parse(e.to_string()))?;
        if let Some(e) = refused_element(&doc) {
            log::warn!("svg refused: {e}");
            return Err(e);
        }
        let opt = usvg::Options {
            max_depth: limits.max_depth,
            ..Default::default()
        };
        let tree = usvg::Tree::from_xmltree(&doc, &opt, &no_external())
            .map_err(|e| SvgError::Parse(e.to_string()))?;
        let size = tree.size();
        let mut h = DefaultHasher::new();
        bytes.hash(&mut h);
        color.hash(&mut h);
        Ok(SvgImage {
            tree: Arc::new(tree),
            width: size.width(),
            height: size.height(),
            inv_width: 1.0 / size.width(),
            inv_height: 1.0 / size.height(),
            color,
            hash: h.finish(),
        })
    }

    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    pub fn inverse_size(&self) -> (f32, f32) {
        (self.inv_width, self.inv_height)
    }

    pub fn aspect(&self) -> f32 {
        self.width / self.height
    }

    pub fn color(&self) -> SvgColor {
        self.color
    }

    pub fn content_hash(&self) -> u64 {
        self.hash
    }

    pub fn tree(&self) -> &usvg::Tree {
        &self.tree
    }

    pub fn render_premultiplied(&self, w: u32, h: u32) -> Result<tiny_skia::Pixmap, SvgError> {
        let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or(SvgError::EmptySize { w, h })?;
        let t = tiny_skia::Transform::from_scale(w as f32 / self.width, h as f32 / self.height);
        resvg::render(&self.tree, t, &mut pixmap.as_mut());
        Ok(pixmap)
    }

    pub fn rasterise(&self, w: u32, h: u32) -> Result<Vec<u8>, SvgError> {
        let start = std::time::Instant::now();
        let pixmap = self.render_premultiplied(w, h)?;
        let rgba = straight_rgba(pixmap, self.color);
        log::debug!(
            "svg {:016x} rasterised at {w}x{h} in {:.3} ms",
            self.hash,
            start.elapsed().as_secs_f64() * 1e3
        );
        Ok(rgba)
    }
}

pub fn straight_rgba(pixmap: tiny_skia::Pixmap, color: SvgColor) -> Vec<u8> {
    match color {
        SvgColor::Own => {
            let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
            let mut px = pixmap.take_demultiplied();
            bleed_into_clear(&mut px, w, h);
            px
        }
        SvgColor::Mono => {
            let mut px = pixmap.take();
            for p in px.as_chunks_mut::<4>().0 {
                p[0] = 255;
                p[1] = 255;
                p[2] = 255;
            }
            px
        }
    }
}

fn bleed_into_clear(px: &mut [u8], w: usize, h: usize) {
    let src = px.to_vec();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            if src[i + 3] != 0 {
                continue;
            }
            let mut sum = [0u32; 3];
            let mut n = 0u32;
            for ny in y.saturating_sub(1)..(y + 2).min(h) {
                for nx in x.saturating_sub(1)..(x + 2).min(w) {
                    let j = (ny * w + nx) * 4;
                    if src[j + 3] != 0 {
                        for k in 0..3 {
                            sum[k] += src[j + k] as u32;
                        }
                        n += 1;
                    }
                }
            }
            if let Some(count) = std::num::NonZeroU32::new(n) {
                let n = count.get();
                for k in 0..3 {
                    px[i + k] = ((sum[k] + n / 2) / count) as u8;
                }
            }
        }
    }
}
