//! SVG-иконки рейла: растеризуются один раз и красятся цветом темы.
//!
//! Иконки из `assets/icons` превращаются в белый силуэт с альфой, поэтому
//! работают и для белого, и для красного, и для серого состояния.

use egui::{Color32, ColorImage, TextureHandle, TextureOptions};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconKind {
    Heart,
    Comment,
    Share,
}

pub struct Icons {
    heart: TextureHandle,
    comment: TextureHandle,
    share: TextureHandle,
}

impl Icons {
    /// Растеризует встроенные SVG. Ошибки не фатальны: без иконки рейл
    /// дорисует фигуры сам.
    pub fn load(ctx: &egui::Context) -> Self {
        Self {
            heart: load(
                ctx,
                "westfolk-icon-heart",
                include_str!("../../../assets/icons/heart-angle-svgrepo-com.svg"),
            ),
            comment: load(
                ctx,
                "westfolk-icon-comment",
                include_str!("../../../assets/icons/comment-3-svgrepo-com.svg"),
            ),
            share: load(
                ctx,
                "westfolk-icon-share",
                include_str!("../../../assets/icons/share-forward-svgrepo-com.svg"),
            ),
        }
    }

    pub fn texture(&self, kind: IconKind) -> Option<&TextureHandle> {
        match kind {
            IconKind::Heart => Some(&self.heart),
            IconKind::Comment => Some(&self.comment),
            IconKind::Share => Some(&self.share),
        }
    }
}

fn load(ctx: &egui::Context, name: &str, svg: &str) -> TextureHandle {
    let image = rasterize(svg, 96)
        .unwrap_or_else(|| ColorImage::new([2, 2], vec![Color32::TRANSPARENT; 4]));
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}

/// Растеризует SVG в белый силуэт: цвет не нужен, его задаёт tint.
fn rasterize(svg: &str, size: u32) -> Option<ColorImage> {
    let options = resvg::usvg::Options::default();
    let tree =
        resvg::usvg::Tree::from_str(svg, &options, &resvg::usvg::Resolvers::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let scale = size as f32 / tree.size().width().max(1.0);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );

    let mut pixels = pixmap.take();
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[0] = 255;
        pixel[1] = 255;
        pixel[2] = 255;
    }
    Some(ColorImage::from_rgba_unmultiplied(
        [size as usize, size as usize],
        &pixels,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heart_rasterizes_with_visible_pixels() {
        let image = rasterize(
            include_str!("../../../assets/icons/heart-angle-svgrepo-com.svg"),
            64,
        )
        .expect("SVG разбирается");
        assert_eq!(image.resolution(), [64, 64]);
        let visible = image.pixels().iter().filter(|pixel| pixel.a() > 0).count();
        assert!(visible > 100, "иконка пустая: {visible} пикселей");
    }
}
