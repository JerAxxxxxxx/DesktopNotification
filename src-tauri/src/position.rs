use serde::{Deserialize, Serialize};
use tauri::{Monitor, PhysicalPosition, WebviewWindow};

// Offsets use logical pixels so the distance to the nearest edge survives DPI changes.
#[derive(Clone, Serialize, Deserialize)]
pub struct Placement {
    monitor: Option<String>,
    right: bool,
    bottom: bool,
    x: f64,
    y: f64,
}

impl Placement {
    pub(super) fn monitor_on<'a>(&self, monitors: &'a [Monitor]) -> Option<&'a Monitor> {
        let name = self.monitor.as_ref()?;
        monitors.iter().find(|m| m.name() == Some(name))
    }

    pub fn peek_side(&self) -> Option<&'static str> {
        (self.x <= 12.).then_some(if self.right { "right" } else { "left" })
    }

    pub fn snap(&mut self) {
        if self.peek_side().is_some() {
            self.x = 0.;
        }
    }

    pub fn snap_if_near(&mut self, w: &WebviewWindow) -> tauri::Result<()> {
        if self.peek_side().is_some() {
            self.snap();
            restore(w, Some(self), w.outer_size()?.to_logical(w.scale_factor()?))?;
        }
        Ok(())
    }
}

fn extents(m: &Monitor, size: tauri::LogicalSize<f64>) -> (f64, f64) {
    let area = m.work_area();
    let scale = m.scale_factor();
    (
        (f64::from(area.size.width) / scale - size.width).max(0.),
        (f64::from(area.size.height) / scale - size.height).max(0.),
    )
}
fn anchor(offset: f64, extent: f64) -> (bool, f64) {
    let distance = offset.clamp(0., extent);
    if distance > extent / 2. {
        (true, extent - distance)
    } else {
        (false, distance)
    }
}
fn offset(far: bool, distance: f64, extent: f64) -> f64 {
    (if far { extent - distance } else { distance }).clamp(0., extent)
}
pub fn capture(w: &WebviewWindow) -> tauri::Result<Option<Placement>> {
    let Some(m) = w.current_monitor()? else {
        return Ok(None);
    };
    Ok(Some(capture_at(
        &m,
        w.outer_position()?,
        w.outer_size()?.to_logical(w.scale_factor()?),
    )))
}

pub fn capture_at(
    m: &Monitor,
    pos: PhysicalPosition<i32>,
    size: tauri::LogicalSize<f64>,
) -> Placement {
    let origin = m.work_area().position;
    let (width, height) = extents(m, size);
    let (right, x) = anchor(f64::from(pos.x - origin.x) / m.scale_factor(), width);
    let (bottom, y) = anchor(f64::from(pos.y - origin.y) / m.scale_factor(), height);
    Placement {
        monitor: m.name().cloned(),
        right,
        bottom,
        x,
        y,
    }
}
pub fn restore(
    w: &WebviewWindow,
    saved: Option<&Placement>,
    size: tauri::LogicalSize<f64>,
) -> tauri::Result<()> {
    let monitors = w.available_monitors()?;
    let remembered = saved.and_then(|p| p.monitor_on(&monitors));
    let primary = w.primary_monitor()?;
    let Some(m) = remembered.or(primary.as_ref()).or(monitors.first()) else {
        return Ok(());
    };
    w.set_position(coordinates(m, saved, size))
}

pub fn coordinates(
    m: &Monitor,
    saved: Option<&Placement>,
    size: tauri::LogicalSize<f64>,
) -> PhysicalPosition<i32> {
    let (width, height) = extents(m, size);
    let (x, y) = saved.map_or(
        (offset(true, 20., width), offset(false, 20., height)),
        |p| (offset(p.right, p.x, width), offset(p.bottom, p.y, height)),
    );
    let origin = m.work_area().position;
    PhysicalPosition::new(
        origin.x + (x * m.scale_factor()).round() as i32,
        origin.y + (y * m.scale_factor()).round() as i32,
    )
}
pub fn recover_offscreen(w: &WebviewWindow) -> tauri::Result<()> {
    if !w.is_visible()? {
        return Ok(());
    }
    let pos = w.outer_position()?;
    let size = w.outer_size()?;
    let center = (
        i64::from(pos.x) + i64::from(size.width) / 2,
        i64::from(pos.y) + i64::from(size.height) / 2,
    );
    if !w.available_monitors()?.iter().any(|m| {
        let a = m.work_area();
        let (x, y) = (i64::from(a.position.x), i64::from(a.position.y));
        (x..x + i64::from(a.size.width)).contains(&center.0)
            && (y..y + i64::from(a.size.height)).contains(&center.1)
    }) {
        restore(w, None, size.to_logical(w.scale_factor()?))?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn peek_uses_only_the_nearest_horizontal_edge() {
        let mut p = Placement {
            monitor: None,
            right: false,
            bottom: true,
            x: 12.,
            y: 0.,
        };
        assert_eq!(p.peek_side(), Some("left"));
        p.right = true;
        assert_eq!(p.peek_side(), Some("right"));
        p.x = 12.5;
        assert_eq!(p.peek_side(), None);
    }
    #[test]
    fn remembered_edge_survives_resizing_and_clamps() {
        assert_eq!(anchor(880., 900.), (true, 20.));
        assert_eq!(offset(true, 20., 600.), 580.);
        assert_eq!(offset(false, 750., 600.), 600.);
        assert_eq!(offset(true, 50., 0.), 0.);
    }
}
