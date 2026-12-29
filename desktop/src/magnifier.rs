//! Geometry of FluxDockMagnifier from DockModel.swift, in screen points.
#[derive(Debug, Clone, PartialEq)]
pub struct Magnifier {
    count: usize,
    cell: f32,
    spacing: f32,
    maximum_scale: f32,
    radius: f32,
    breaks: Vec<usize>,
    gap: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub scales: Vec<f32>,
    pub offsets: Vec<f32>,
    pub leading: f32,
    pub trailing: f32,
}

impl Magnifier {
    pub fn new(
        count: usize,
        cell: f32,
        spacing: f32,
        maximum_scale: f32,
        radius: f32,
        breaks: &[usize],
        gap: f32,
    ) -> Self {
        let mut breaks: Vec<usize> = breaks
            .iter()
            .copied()
            .filter(|&b| b > 0 && b < count)
            .collect();
        breaks.sort_unstable();
        breaks.dedup();
        Self {
            count,
            cell: cell.max(1.0),
            spacing: spacing.max(0.0),
            maximum_scale: maximum_scale.max(1.0),
            radius: radius.max(1.0),
            breaks,
            gap: gap.max(0.0),
        }
    }

    fn pitch(&self) -> f32 {
        self.cell + self.spacing
    }

    pub fn length(&self) -> f32 {
        if self.count == 0 {
            0.0
        } else {
            self.count as f32 * self.cell
                + (self.count - 1) as f32 * self.spacing
                + self.breaks.len() as f32 * self.gap
        }
    }

    pub fn start(&self, i: usize) -> f32 {
        i as f32 * self.pitch() + self.breaks.partition_point(|&b| b <= i) as f32 * self.gap
    }

    pub fn center(&self, i: usize) -> f32 {
        self.start(i) + self.cell / 2.0
    }

    pub fn divider(&self, i: usize) -> f32 {
        if i == 0 {
            return 0.;
        }
        let gap = if self.breaks.binary_search(&i).is_ok() {
            self.gap
        } else {
            0.
        };
        self.start(i) - (self.spacing + gap) / 2.0
    }

    pub fn index(&self, position: f32) -> Option<usize> {
        if self.count == 0 || !position.is_finite() {
            return None;
        }
        let mut index = (position / self.pitch())
            .floor()
            .clamp(0.0, (self.count - 1) as f32) as usize;
        while index > 0 && self.start(index) > position {
            index -= 1;
        }
        Some(index)
    }

    pub fn layout(&self, pointer: Option<f32>, intensity: f32) -> Layout {
        let rest = Layout {
            scales: vec![1.0; self.count],
            offsets: vec![0.0; self.count],
            leading: 0.0,
            trailing: 0.0,
        };
        let Some(pointer) = pointer else {
            return rest;
        };
        if self.count == 0 || !pointer.is_finite() || !intensity.is_finite() || intensity <= 0.0 {
            return rest;
        }

        let strength = intensity.min(1.0) * (self.maximum_scale - 1.0);
        let scales: Vec<f32> = (0..self.count)
            .map(|i| {
                let distance = (self.center(i) - pointer).abs() / self.radius;
                let falloff = if distance >= 1.0 {
                    0.0
                } else {
                    ((distance * std::f32::consts::PI).cos() + 1.0) / 2.0
                };
                1.0 + strength * falloff
            })
            .collect();
        let growth: Vec<f32> = scales.iter().map(|s| self.cell * (s - 1.0)).collect();

        let mut before = Vec::with_capacity(self.count);
        let mut total = 0.0;
        for &value in &growth {
            before.push(total);
            total += value;
        }

        let anchor = if pointer <= 0.0 {
            0.0
        } else if pointer >= self.length() {
            total
        } else {
            let index = self.index(pointer).unwrap_or(0);
            let inside = ((pointer - self.start(index)) / self.cell).clamp(0.0, 1.0);
            before[index] + growth[index] * inside
        };
        let offsets = before
            .iter()
            .zip(&growth)
            .map(|(b, g)| b + g / 2.0 - anchor)
            .collect();

        Layout {
            scales,
            offsets,
            leading: -anchor,
            trailing: total - anchor,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(actual: f32, expected: f32) {
        assert!((actual - expected).abs() <= 1e-4, "{actual} != {expected}");
    }

    #[test]
    fn rests_without_pointer_and_peaks_under_it() {
        let m = Magnifier::new(6, 72.0, 4.0, 1.5, 170.0, &[], 0.0);
        let rest = m.layout(None, 1.0);
        assert!(rest.scales.iter().all(|&s| s == 1.0));
        assert!(rest.offsets.iter().all(|&o| o == 0.0));
        assert_eq!((rest.leading, rest.trailing), (0.0, 0.0));
        assert_eq!(m.layout(Some(100.0), 0.0), rest);

        let pointer = m.center(2);
        let layout = m.layout(Some(pointer), 1.0);
        approx(layout.scales[2], 1.5);
        approx(layout.offsets[2], 0.0);
        assert!(layout.scales[1] > 1.0 && layout.scales[1] < layout.scales[2]);
        approx(layout.scales[1], layout.scales[3]);
        approx(layout.scales[5], 1.0);
        assert!(layout.leading < 0.0 && layout.trailing > 0.0);
        approx(
            layout.trailing - layout.leading,
            layout.scales.iter().map(|s| 72.0 * (s - 1.0)).sum(),
        );
    }

    #[test]
    fn magnified_cells_never_overlap_and_follow_pointer_continuously() {
        let m = Magnifier::new(6, 72.0, 4.0, 1.6, 180.0, &[], 0.0);
        let mut previous: Option<Layout> = None;
        let mut step = -40.0;
        while step <= m.length() + 40.0 {
            let layout = m.layout(Some(step), 1.0);
            for index in 1..m.count {
                let end = m.center(index - 1)
                    + layout.offsets[index - 1]
                    + 36.0 * layout.scales[index - 1];
                let start = m.center(index) + layout.offsets[index] - 36.0 * layout.scales[index];
                approx(start - end, 4.0);
            }
            if let Some(previous) = &previous {
                for index in 0..m.count {
                    assert!((layout.offsets[index] - previous.offsets[index]).abs() < 1.5);
                    assert!((layout.scales[index] - previous.scales[index]).abs() < 0.02);
                }
            }
            previous = Some(layout);
            step += 0.5;
        }
        assert_eq!(m.index(-30.0), Some(0));
        assert_eq!(m.index(m.center(4)), Some(4));
        assert_eq!(m.index(10_000.0), Some(5));
        assert_eq!(
            Magnifier::new(0, 72.0, 4.0, 1.5, 170.0, &[], 0.0).index(10.0),
            None
        );
    }

    #[test]
    fn separators_positions_and_clamping() {
        let m = Magnifier::new(6, 72.0, 4.0, 1.5, 170.0, &[4, 2, 2, 0, 6, 9], 10.0);
        approx(m.length(), 472.0);
        approx(m.start(0), 0.0);
        approx(m.start(1), 76.0);
        approx(m.start(2), 162.0);
        approx(m.start(4), 324.0);
        approx(m.center(2), 198.0);
        approx(m.divider(2), 155.0);
        approx(m.divider(4), 317.0);
        approx(m.divider(0), 0.0);
        approx(m.divider(1), 74.0);
        approx(m.divider(3), 236.0);
        assert_eq!(m.index(161.0), Some(1));
        assert_eq!(m.index(162.0), Some(2));
        assert_eq!(m.index(75.0), Some(0));
        assert_eq!(m.index(f32::NAN), None);
        assert_eq!(m.index(f32::INFINITY), None);

        let layout = m.layout(Some(m.center(3)), 1.0);
        for index in 1..6 {
            let end =
                m.center(index - 1) + layout.offsets[index - 1] + 36.0 * layout.scales[index - 1];
            let start = m.center(index) + layout.offsets[index] - 36.0 * layout.scales[index];
            approx(start - end, if matches!(index, 2 | 4) { 14.0 } else { 4.0 });
        }

        let clamped = Magnifier::new(3, 0.5, -5.0, 0.5, 0.2, &[], -3.0);
        approx(clamped.length(), 3.0);
        approx(clamped.center(0), 0.5);
        assert!(clamped
            .layout(Some(1.0), 1.0)
            .scales
            .iter()
            .all(|&s| s == 1.0));
    }

    #[test]
    fn invalid_and_edge_pointers() {
        let m = Magnifier::new(6, 72.0, 4.0, 1.5, 170.0, &[], 0.0);
        let rest = m.layout(None, 1.0);
        assert_eq!(m.layout(Some(f32::NAN), 1.0), rest);
        assert_eq!(m.layout(Some(100.0), f32::NAN), rest);
        assert_eq!(m.layout(Some(100.0), -1.0), rest);
        assert_eq!(
            m.layout(Some(m.center(2)), 2.0),
            m.layout(Some(m.center(2)), 1.0)
        );

        let before = m.layout(Some(-10.0), 1.0);
        assert_eq!(before.leading, 0.0);
        assert!(before.trailing > 0.0);
        let after = m.layout(Some(m.length() + 10.0), 1.0);
        assert_eq!(after.trailing, 0.0);
        assert!(after.leading < 0.0);

        let empty = Magnifier::new(0, 72.0, 4.0, 1.5, 170.0, &[1], 10.0);
        assert_eq!(empty.length(), 0.0);
        let empty_layout = empty.layout(Some(10.0), 1.0);
        assert!(empty_layout.scales.is_empty() && empty_layout.offsets.is_empty());
    }
}
