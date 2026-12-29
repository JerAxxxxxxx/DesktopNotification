use super::*;
use windows_numerics::{Matrix3x2 as Matrix, Vector2};

type BoxF = [f32; 4];
fn rect([x, y, width, height]: BoxF) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    }
}
fn center(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn pose(skin: Skin, phase: &str) -> (&'static str, f32, f32) {
    let poses = match skin {
        Skin::Cat => [
            ("cat", 28., 51.),
            ("cat-alert", 45., 54.),
            ("cat-sleeping", 36., 49.),
        ],
        Skin::Dog => [
            ("dog-sitting", 44., 55.),
            ("dog-standing", 39., 55.),
            ("dog-sleeping", 37., 40.),
        ],
        Skin::Chick => [
            ("chick-sitting", 52., 56.),
            ("chick-alert", 48., 56.),
            ("chick-sleeping", 43., 49.),
        ],
        Skin::Dragon => [
            ("dragon-reading", 52., 52.),
            ("dragon-alert", 50., 54.),
            ("dragon-sleeping", 48., 43.),
        ],
        Skin::Classic => unreachable!(),
    };
    poses[match phase {
        "counting" => 0,
        "soon" => 1,
        _ => 2,
    }]
}

// Coordinates are DIPs. A transform never leaks into the next sprite or the clock.
impl Surface {
    fn fill(&self, area: BoxF, r: f32, rgb: u32) {
        // SAFETY: all drawing helpers run inside the surface's BeginDraw/EndDraw pair.
        unsafe {
            self.brush.SetColor(&color(rgb));
            self.target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: rect(area),
                    radiusX: r,
                    radiusY: r,
                },
                &self.brush,
            );
        }
    }
    fn label(&self, value: &str, font: &IDWriteTextFormat, area: BoxF, rgb: u32) {
        // SAFETY: DirectWrite reads the UTF-16 slice synchronously.
        unsafe {
            self.brush.SetColor(&color(rgb));
            self.target.DrawText(
                &value.encode_utf16().collect::<Vec<_>>(),
                font,
                &rect(area),
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    fn sprite(
        &mut self,
        key: &'static str,
        area: BoxF,
        crop: Option<BoxF>,
        transform: Matrix,
    ) -> Result<()> {
        let image = self.image(key)?;
        let src = crop.map(rect);
        // SAFETY: the cached bitmap belongs to this render target.
        unsafe {
            self.target.SetTransform(&transform);
            self.target.DrawBitmap(
                &image,
                Some(&rect(area)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                src.as_ref().map(std::ptr::from_ref),
            );
            self.target.SetTransform(&Matrix::identity());
        }
        Ok(())
    }
    pub(super) fn content(&mut self, f: &Frame) -> Result<()> {
        let (phase, text) = crate::widget::phase(f.seconds);
        let tint = match phase {
            "soon" => 0x438a78,
            "overtime" => 0xb07147,
            _ => 0x838e94,
        };
        let edge = 96. / self.dpi as f32;
        let w = self.width as f32 * edge;
        let h = self.height as f32 * edge;
        if let Some(side) = f.peek.filter(|_| f.game.is_none()) {
            return self.peek(f.skin, side == "right", &text, w, h, tint);
        }
        let y = h - 27.;
        self.fill([0., y, w, 27.], 5., 0xc6cbcc);
        self.fill(
            [edge, y + edge, w - 2. * edge, 27. - 2. * edge],
            5. - edge,
            0xf6f7f7,
        );
        if let Some(g) = f.game {
            self.court(g)?;
        } else if f.skin != Skin::Classic {
            let base = h - 22. - edge;
            if let Some((action, t)) = f.action.filter(|(a, _)| *a != Action::Idle) {
                self.animate(f.skin, action, t, w / 2., base)?;
            } else {
                // Tilt around the feet. The outfit moves with its wearer; the clock stays fixed.
                let tilt = if let Some((Action::Idle, t)) = f.action {
                    let wave = (t * std::f32::consts::PI).sin();
                    Matrix::rotation_around(
                        6. * wave * (t * std::f32::consts::TAU).sin(),
                        center(w / 2., base),
                    )
                } else {
                    Matrix::identity()
                };
                let (image, cx, brim) = pose(f.skin, phase);
                let height = if f.pressed {
                    38.
                } else if f.hover && f.motion {
                    41.
                } else {
                    40.
                };
                let width = if image == "cat" {
                    40. * 368. / 164.
                } else {
                    92.
                };
                self.sprite(
                    image,
                    [(w - width) / 2., base - height, width, height],
                    None,
                    tilt,
                )?;
                if let Some(index) = f.hat {
                    let pin = matches!(index, 2 | 3);
                    let size = if pin { 16. } else { 24. };
                    let x = cx + edge + if pin { 7. } else { 0. };
                    let top = h - edge - brim - size;
                    self.sprite(
                        "festivals",
                        [x - size / 2., top, size, size],
                        Some([index as f32 * 96., 0., 96., 96.]),
                        Matrix::rotation_around(-7., center(x, top + size / 2.)) * tilt,
                    )?;
                }
                if let Some(badge) = f.badge {
                    let x = w - edge - 29.;
                    let top = h - edge - 62.;
                    self.fill([x + 4., top + 13., 6., 6.], 3., 0xb86d32);
                    self.fill([x, top, 29., 16.], 6., 0xb86d32);
                    self.fill([x + 5., top + 13., 4., 5.], 2., 0xffe6a3);
                    self.fill([x + 1., top + 1., 27., 14.], 5., 0xffe6a3);
                    self.label(badge, &self.bubble, [x + 3.5, top, 24., 16.], 0x713819);
                    if phase == "soon" {
                        self.fill([x + 20., top + 20., 7., 2.], 1., 0xffc052);
                        self.fill([x + 22.5, top + 17.5, 2., 7.], 1., 0xffc052);
                        self.fill([x + 14., top + 24., 2., 2.], 1., 0xed883c);
                    }
                }
                if let Some(line) = f.speech {
                    let width = (line.chars().count() as f32 * 11. + 16.).min(w);
                    let x = (w - width) / 2.;
                    let y = (h
                        - edge
                        - 22.
                        - (brim + if f.hat.is_some() { 22. } else { 12. }).max(64.))
                    .max(0.);
                    self.fill([x, y, width, 22.], 9., 0xd7d3de);
                    self.fill(
                        [x + edge, y + edge, width - 2. * edge, 22. - 2. * edge],
                        8.,
                        0xfffdf9,
                    );
                    self.fill([w / 2. - 3., y + 19., 6., 5.], 2., 0xfffdf9);
                    self.label(line, &self.bubble, [x + 8., y, width - 8., 22.], 0x463d50);
                }
            }
        }
        self.fill([4. + edge, y + 7., 3., 13.], 1.5, tint);
        self.label(
            &text,
            if f.seconds.is_some() {
                &self.text
            } else {
                &self.chinese
            },
            [12. + edge, y - edge, w - 13., 27.],
            0x343e44,
        );
        if f.hover {
            self.label("×", &self.text, [w - 13., y, 13., 27.], 0x56636b);
        }
        Ok(())
    }

    fn peek(
        &mut self,
        skin: Skin,
        right: bool,
        text: &str,
        w: f32,
        h: f32,
        tint: u32,
    ) -> Result<()> {
        let width = if text == "休息日" {
            70.
        } else {
            31. + text.len() as f32 * 6.6
        };
        let x = if right { w - width } else { 0. };
        self.fill([x, h - 20., width, 20.], 5., tint);
        self.fill([x, h - 20., width, 18.], 4., 0xf6f7f7);
        let (key, u, v) = match skin {
            Skin::Cat => ("cat", 10., 5.),
            Skin::Dog => ("dog-sitting", 26., 1.),
            Skin::Dragon => ("dragon-reading", 34., 4.),
            _ => ("chick-alert", 29., 3.),
        };
        let left = if right { w - 23. } else { 1. };
        let flip = right != (skin == Skin::Dog);
        let factor = if key == "cat" || self.dpi > 192 {
            368. / 84.
        } else {
            184. / 84.
        };
        self.sprite(
            key,
            [left, h - 20., 22., 18.],
            Some([u * factor, v * factor, 22. * factor, 18. * factor]),
            Matrix::scale_around(if flip { -1. } else { 1. }, 1., center(left + 11., h - 10.)),
        )?;
        self.label(
            text,
            &self.small,
            [x + if right { 4. } else { 26. }, h - 20., width - 25., 18.],
            0x343e44,
        );
        Ok(())
    }
}

// Normalized keyframes from ChickMove and CountdownCelebration. Only active
// actions request sub-second paints.
fn tween(t: f32, keys: &[(f32, f32)]) -> f32 {
    let mut prev = keys[0];
    for &(end, value) in &keys[1..] {
        if t <= end {
            return prev.1 + (value - prev.1) * ((t - prev.0) / (end - prev.0)).clamp(0., 1.);
        }
        prev = (end, value);
    }
    prev.1
}
impl Surface {
    fn ball(&mut self, x: f32, y: f32, d: f32, angle: f32) -> Result<()> {
        self.sprite(
            "basketball",
            [x - d / 2., y - d / 2., d, d],
            None,
            Matrix::rotation_around(angle, center(x, y)),
        )
    }
    fn animate(&mut self, skin: Skin, action: Action, t: f32, cx: f32, base: f32) -> Result<()> {
        use Action::*;
        let area = [cx - 46., base - 40., 92., 40.];
        let origin = center(cx, base);
        if action == Celebrate {
            return match skin {
                Skin::Classic => Ok(()),
                Skin::Cat => {
                    let r = tween(t, &[(0., 0.), (0.42, 1.), (0.70, 1.), (1., 0.)]);
                    self.sprite(
                        "cat-stretch",
                        area,
                        None,
                        Matrix::scale_around(0.85 + 0.21 * r, 0.96 + 0.04 * r, origin),
                    )
                }
                Skin::Dog => {
                    self.sprite(
                        "tail",
                        area,
                        None,
                        Matrix::rotation_around(
                            -14. * (t * std::f32::consts::TAU * 4.).sin(),
                            center(cx + 16.56, base - 22.8),
                        ),
                    )?;
                    self.sprite("body", area, None, Matrix::identity())
                }
                Skin::Chick => {
                    let r = 0.04 * (1. - ((t - 0.21) / 0.2).abs()).max(0.);
                    self.sprite(
                        "chick-bounce",
                        area,
                        None,
                        Matrix::scale_around(1.08 + r, 1.08 - r, origin),
                    )?;
                    self.ball(
                        cx + 19.5,
                        base - 6.5 - tween(t, &[(0., 8.), (0.25, 0.), (0.53, 7.), (0.87, 0.)]),
                        13.,
                        t * 64. - 16.,
                    )
                }
                Skin::Dragon => self.sprite(
                    if t < 0.28 {
                        "dragon-alert"
                    } else if t < 0.60 {
                        "dragon-closing"
                    } else {
                        "dragon-reading"
                    },
                    area,
                    None,
                    Matrix::identity(),
                ),
            };
        }
        let beat = (t * 2.).fract();
        let pose = |s: &mut Self, frame: usize, scale: f32, dx: f32, dy: f32, flip: bool| {
            let x = cx + dx * scale;
            s.sprite(
                if matches!(action, Rap | Spin) {
                    "chick-encore"
                } else {
                    "chick-moves"
                },
                [
                    x - 24. * scale,
                    base + (dy - 40.) * scale,
                    48. * scale,
                    40. * scale,
                ],
                Some([frame as f32 * 144., 0., 144., 120.]),
                Matrix::scale_around(if flip { -1. } else { 1. }, 1., center(x, base)),
            )
        };
        match action {
            Dribble => {
                let x = tween(
                    beat,
                    &[
                        (0.07, -20.),
                        (0.25, 0.),
                        (0.46, 20.),
                        (0.57, 20.),
                        (0.75, 0.),
                        (0.96, -20.),
                    ],
                );
                let draw = |s: &mut Self| {
                    s.ball(
                        cx + x * 1.18,
                        base - (4. + x.abs() / 5.) * 1.18,
                        9.44,
                        180. + 9. * x,
                    )
                };
                let behind = (0.25..0.46).contains(&beat) || (0.75..0.96).contains(&beat);
                if behind {
                    draw(self)?
                }
                let idx = [0, 1, 2, 0, 1, 2, 0]
                    [[0.11, 0.22, 0.41, 0.61, 0.72, 0.91].partition_point(|&v| v <= beat)];
                pose(self, idx, 1.18, 0., 0., (0.41..0.72).contains(&beat))?;
                if !behind {
                    draw(self)?
                }
            }
            Dance => {
                let r = beat % 0.5;
                let dx = tween(
                    r,
                    &[
                        (0., 0.),
                        (0.12, -2.),
                        (0.25, 6.),
                        (0.31, 3.),
                        (0.35, 6.),
                        (0.45, 0.),
                    ],
                );
                let dy = tween(r, &[(0., 0.), (0.12, -2.), (0.25, 0.)]);
                let idx = [3, 4, 5, 4, 3][[0.14, 0.24, 0.37, 0.45].partition_point(|&v| v <= r)];
                pose(
                    self,
                    idx,
                    1.31,
                    if beat >= 0.5 { -dx } else { dx },
                    dy,
                    (0.64..0.95).contains(&beat),
                )?;
            }
            Rap => {
                let idx = [0, 1, 2, 1, 2, 1, 2, 1, 2, 1, 0][[
                    0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.78, 0.84, 0.92,
                ]
                .partition_point(|&v| v <= t)];
                pose(self, idx, 1.29, 0., 0., false)?;
                for (delay, side, note, ink) in
                    [(0.1, -1., "♫", 0xebad22), (0.2, 1., "♪", 0xd568af)]
                {
                    if (delay..delay + 0.8).contains(&t) {
                        let r = ((t - delay) * 5.).fract();
                        self.label(
                            note,
                            &self.chinese,
                            [
                                cx + side * (30. + r * 6.) - 6.,
                                base - 35. - r * 14.,
                                15.,
                                16.,
                            ],
                            ink,
                        );
                    }
                }
            }
            Spin => {
                let x = tween(
                    t,
                    &[
                        (0.09, 2.),
                        (0.19, 3.),
                        (0.26, 0.),
                        (0.71, 0.),
                        (0.76, 3.),
                        (0.85, 3.),
                        (0.91, 1.),
                    ],
                );
                let y = tween(
                    t,
                    &[
                        (0.09, 8.),
                        (0.19, -2.5),
                        (0.26, 0.),
                        (0.71, 0.),
                        (0.76, -1.5),
                        (0.85, 8.),
                        (0.91, 19.),
                    ],
                );
                let draw = |s: &mut Self| {
                    s.ball(
                        cx + (10. + x) * 1.52,
                        base - (30.75 - y) * 1.52,
                        12.92,
                        tween(t, &[(0.09, 0.), (0.71, 1440.), (0.91, 1710.)]),
                    )
                };
                if t >= 0.87 {
                    draw(self)?
                }
                pose(
                    self,
                    if t >= 0.87 {
                        5
                    } else if (0.19..0.76).contains(&t) {
                        4
                    } else {
                        3
                    },
                    1.52,
                    0.,
                    0.,
                    false,
                )?;
                if t < 0.87 {
                    draw(self)?
                }
            }
            Celebrate | Idle => unreachable!(),
        }
        Ok(())
    }
}

impl Surface {
    fn court(&mut self, g: &crate::court::Game) -> Result<()> {
        let h = self.logical_height as f32 - 27.;
        let compact = h < 60.;
        self.fill([0., 0., 102., h], 9., 0x292643);
        self.label("×", &self.chinese, [86., 0., 16., 17.], 0xffffff);
        let hits = g.shots.iter().filter(|s| **s).count();
        if g.shots.len() == 3 {
            let best = if g.record.date == Some(chrono::Local::now().date_naive()) {
                g.record.best
            } else {
                0
            };
            self.label(
                &if hits == 3 {
                    "三球全中!".into()
                } else {
                    format!("命中 {hits} / 3")
                },
                &self.chinese,
                [12., 1., 79., 17.],
                0xffdea5,
            );
            let text = if g.unsaved {
                "纪录未保存".into()
            } else {
                format!("今日连中最高 {best}")
            };
            self.label(&text, &self.bubble, [10., h / 2. - 10., 90., 16.], 0xffffff);
            self.fill([16., h - 20., 70., 18.], 7., 0x7761ca);
            self.label("再来一局", &self.bubble, [29., h - 20., 60., 17.], 0xffffff);
            return Ok(());
        }
        for i in 0..3 {
            let tint = match g.shots.get(i) {
                Some(true) => 0x72e5bb,
                Some(false) => 0xff9487,
                None => 0x928eb4,
            };
            self.fill([8. + 10. * i as f32, 6., 6., 6.], 3., tint);
        }
        let rim = g.rim();
        self.fill([rim + 7., 18., 2., 21.], 1., 0xc2b9eb);
        for n in -2..=2 {
            self.fill([rim + n as f32 * 3., 33., 1., 9.], 0., 0xc3c0d8);
        }
        self.fill([rim - 6., 40., 12., 1.], 0., 0xc3c0d8);
        self.fill([rim - 8., 31., 17., 2.], 1., 0xff9162);
        self.fill([5., 45., 92., 1.], 0., 0x625889);
        let (x, y, angle, label) = g.ball();
        let pose = if g.flight.is_some() {
            2.
        } else if g.charging.is_some() {
            1.
        } else {
            0.
        };
        self.sprite(
            "chick-moves",
            [1., 12., 40., 34.],
            Some([144. * pose, 0., 144., 120.]),
            Matrix::identity(),
        )?;
        self.ball(x, y.min(42.), 9., angle)?;
        self.fill([8., 48., 86., 5.], 2., 0x666082);
        self.fill(
            [8. + 86. * (rim - 54.) / 44., 48., 86. * 8. / 44., 5.],
            2.,
            0x5fe1ac,
        );
        self.fill([7. + 86. * g.strength(), 46., 3., 9.], 1., 0xffffff);
        let text = if !label.is_empty() {
            label
        } else if g.busy() {
            "绿区松手"
        } else {
            "按住蓄力"
        };
        if compact {
            if g.flight.is_none() || !label.is_empty() {
                self.label(text, &self.bubble, [36., 0., 50., 15.], 0xffdfaa);
            }
        } else {
            self.label(text, &self.bubble, [29., 55., 65., 17.], 0xffdfaa);
        }
        Ok(())
    }
}
