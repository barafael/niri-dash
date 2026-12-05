//! The planner without a screen: a software-rendered window of a fixed size, for pictures of the
//! floor and for tests.

use slint::{
    PhysicalSize, Rgb8Pixel,
    platform::{
        Platform, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};
use std::{path::Path, rc::Rc, time::Duration};

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    start: std::time::Instant,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }
}

/// Make Slint draw into a `width` x `height` window in memory. Once per process, before any UI.
pub fn install(width: u32, height: u32) -> Result<Rc<MinimalSoftwareWindow>, crate::Error> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    window.set_size(PhysicalSize::new(width, height));
    slint::platform::set_platform(Box::new(Headless {
        window: window.clone(),
        start: std::time::Instant::now(),
    }))?;
    Ok(window)
}

/// What the window shows now, as a PNG at `path`.
pub fn picture(window: &MinimalSoftwareWindow, path: &Path) -> Result<(), crate::Error> {
    let size = window.size();
    let (w, h) = (size.width as usize, size.height as usize);
    let mut pixels = vec![Rgb8Pixel::default(); w * h];
    slint::platform::update_timers_and_animations();
    window.request_redraw();
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, w);
    });
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut png = png::Encoder::new(file, w as u32, h as u32);
    png.set_color(png::ColorType::Rgb);
    let mut out = png.write_header()?;
    let bytes: Vec<u8> = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    out.write_image_data(&bytes)?;
    Ok(())
}
