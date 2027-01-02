use super::placement::Point;

#[derive(Clone, Debug, PartialEq)]
pub struct DragPicture {
    png: Vec<u8>,
    width: f64,
    height: f64,
    grab: Point,
}

impl DragPicture {
    const LARGEST_SIDE: f64 = 400.0;
    pub const LARGEST_PNG: usize = 512 * 1024;

    pub fn new(png: Vec<u8>, width: f64, height: f64, grab: Point) -> Option<Self> {
        let side = 1.0..=Self::LARGEST_SIDE;
        let fits = side.contains(&width)
            && side.contains(&height)
            && (0.0..=width).contains(&grab.x)
            && (0.0..=height).contains(&grab.y)
            && !png.is_empty()
            && png.len() <= Self::LARGEST_PNG;
        fits.then_some(Self {
            png,
            width,
            height,
            grab,
        })
    }

    pub fn png(&self) -> &[u8] {
        &self.png
    }

    pub fn width(&self) -> f64 {
        self.width
    }

    pub fn height(&self) -> f64 {
        self.height
    }

    pub fn grab(&self) -> Point {
        self.grab
    }
}
