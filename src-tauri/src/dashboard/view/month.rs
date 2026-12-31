use super::*;

const WARM: u32 = 0xb05820;
const PEACH: u32 = 0xffefe3;
const MINT: u32 = 0xe2f6ee;
const WEEKEND: u32 = 0xf4f1ff;
fn palette(kind: &str) -> (u32, u32, &'static str) {
    match kind {
        "holiday" => (MINT, GREEN, "法定放假"),
        "makeup" => (PEACH, WARM, "调休补班"),
        "weekend" => (WEEKEND, ACCENT, "普通双休"),
        _ => (WHITE, INK, "工作日"),
    }
}
impl Ui<'_> {
    pub(super) fn month(&mut self, date: NaiveDate, today: NaiveDate, list: Option<usize>) {
        self.button(Hit::Back, [20., 18., 96., 35.], 10., LAVENDER, 0xddd6ff);
        let c = &mut self.c;
        c.line(40., 30., 35., 35., 1.6, ACCENT);
        c.line(35., 35., 40., 40., 1.6, ACCENT);
        c.text(49., 35., "回到首页", 13, true, ACCENT);
        c.text(132., 35., "公共日历", 19, true, INK);
        c.text(221., 36., "北京时间", 12, false, MUTED);
        for (x, label, h, active) in [
            (608., "月历", Hit::Date(date), list.is_none()),
            (707., "假期列表", Hit::Holidays(0), list.is_some()),
        ] {
            self.button(
                h,
                [x, 18., 93., 35.],
                9.,
                if active { ACCENT } else { WHITE },
                if active { ACCENT } else { LAVENDER },
            );
            self.c.text(
                x + if x < 700. { 33. } else { 20. },
                35.,
                label,
                13,
                true,
                if active { WHITE } else { MUTED },
            );
        }
        if let Some(page) = list {
            self.list(today, page);
        } else {
            self.grid(date, today);
            self.detail(date, today);
        }
        self.c
            .text(24., 645., "公共日历与个人排班分开显示", 12, false, MUTED);
        self.c.text(
            495.,
            645.,
            "方向键选日期    ·    Home 今天    ·    Esc 返回",
            12,
            false,
            MUTED,
        );
    }
    fn arrows(&mut self, x: f32, y: f32, prev: Option<Hit>, next: Option<Hit>) {
        for (x, dir, action) in [(x, -1., prev), (x + 40., 1., next)] {
            if let Some(h) = action {
                self.button(h, [x - 16., y - 16., 32., 32.], 8., 0xf5f4fb, LAVENDER);
            }
            let color = if action.is_some() { ACCENT } else { LINE };
            for dy in [-5., 5.] {
                self.c
                    .line(x - 2.5 * dir, y + dy, x + 2.5 * dir, y, 1.6, color);
            }
        }
    }
    fn grid(&mut self, date: NaiveDate, today: NaiveDate) {
        self.card([20., 70., 492., 548.]);
        self.c.text(
            42.,
            107.,
            &format!("{} 年 {} 月", date.year(), date.month()),
            20,
            true,
            INK,
        );
        if calendar::entry(today).is_some() {
            self.button(
                Hit::OpenCalendar,
                [340., 91., 58., 32.],
                8.,
                LAVENDER,
                0xe3dcff,
            );
            self.c.text(356., 107., "今天", 13, true, ACCENT);
        }
        self.arrows(
            430.,
            107.,
            calendar::shift(date, false).map(Hit::Date),
            calendar::shift(date, true).map(Hit::Date),
        );
        for (n, day) in WEEK.iter().enumerate() {
            self.c.text(
                65. + 65. * n as f32,
                155.,
                day,
                13,
                true,
                if n < 5 { MUTED } else { ACCENT },
            );
        }
        let first = date.with_day(1).unwrap();
        let start = first - chrono::Duration::days(weekday(first) as i64);
        for (i, cell) in start.iter_days().take(42).enumerate() {
            let x = 41. + (i % 7) as f32 * 65.;
            let y = 178. + (i / 7) as f32 * 62.;
            let num = cell.day().to_string();
            let nx = x + if num.len() == 1 { 25. } else { 20. };
            let Some(info) = calendar::entry(cell) else {
                self.c.text(nx, y + 18., &num, 16, false, 0xcfcfdd);
                continue;
            };
            let (bg, fg, _) = palette(info.kind);
            let chosen = cell == date;
            let adjacent = cell.month() != date.month();
            let fill = if chosen {
                ACCENT
            } else if adjacent {
                WHITE
            } else {
                bg
            };
            self.button(
                Hit::Date(cell),
                [x, y, 60., 56.],
                10.,
                fill,
                if chosen { fill } else { 0xe5e0fd },
            );
            let ink = if chosen {
                WHITE
            } else if adjacent {
                0x80829b
            } else {
                fg
            };
            if cell == today && !chosen {
                self.c.fill([x + 8., y + 7., 5., 5.], 3., ACCENT);
            }
            self.c.text(nx, y + 17., &num, 16, true, ink);
            if !adjacent && matches!(info.kind, "holiday" | "makeup") {
                self.c.text(
                    x + 45.,
                    y + 11.,
                    if info.kind == "holiday" { "休" } else { "班" },
                    10,
                    true,
                    ink,
                );
            }
            let (label, event) = if !info.term.is_empty() {
                (info.term, true)
            } else if !info.festivals.is_empty() {
                (info.festivals.split(['（', '、']).next().unwrap(), true)
            } else {
                (info.label, false)
            };
            let color = if chosen || adjacent {
                ink
            } else if event {
                WARM
            } else {
                MUTED
            };
            let label_width = label.chars().count() as f32 * f32::from(self.c.label_size(11));
            self.c.text(
                x + (60. - label_width) / 2.,
                y + 39.,
                label,
                11,
                event,
                color,
            );
        }
        self.c.fill([42., 557., 447., 1.], 0., LINE);
        for (i, kind) in ["work", "weekend", "holiday", "makeup"].iter().enumerate() {
            let (_, color, label) = palette(kind);
            let x = 49. + i as f32 * 114.;
            self.c.fill([x, 582., 8., 8.], 4., color);
            self.c.text(x + 15., 586., label, 12, false, MUTED);
        }
    }
    fn detail(&mut self, d: NaiveDate, today: NaiveDate) {
        let Some(day) = calendar::entry(d) else {
            return;
        };
        self.card([526., 70., 274., 548.]);
        let (bg, fg, kind) = palette(day.kind);
        let c = &mut self.c;
        c.text(
            547.,
            104.,
            if d == today { "今天" } else { "所选日期" },
            13,
            true,
            ACCENT,
        );
        c.fill(
            [691., 90., 87., 28.],
            8.,
            if bg == WHITE { 0xf4f4fa } else { bg },
        );
        c.text(709., 104., kind, 13, true, fg);
        c.text(546., 152., &format!("{:02}", d.day()), 43, true, INK);
        c.text(
            619.,
            157.,
            &format!("{} 月   星期{}", d.month(), WEEK[weekday(d)]),
            16,
            true,
            INK,
        );
        c.text(
            548.,
            199.,
            &format!("农历  {}", day.lunar),
            14,
            false,
            MUTED,
        );
        let makeup;
        let event = [
            match day.kind {
                "holiday" => day.name,
                "makeup" => {
                    makeup = format!("{}调休补班", day.name);
                    &makeup
                }
                _ => "",
            },
            day.term,
            day.festivals,
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        if !event.is_empty() {
            c.text(548., 228., &event, 13, true, WARM);
        }
        c.fill([546., 251., 232., 1.], 0., LINE);
        c.section_title(548., 280., "传统黄历");
        let mut y = 319.;
        for (tag, words, fill, ink) in [
            ("宜", day.good, MINT, GREEN),
            ("忌", day.avoid, PEACH, WARM),
        ] {
            c.fill([546., y - 13., 26., 26.], 8., fill);
            c.text(552., y, tag, 14, true, ink);
            let mut row = String::new();
            for item in words.split('、') {
                if row.chars().count() + item.chars().count() >= 16 {
                    c.text(583., y, &row, 13, false, INK);
                    y += 21.;
                    row.clear();
                }
                if !row.is_empty() {
                    row.push('、');
                }
                row.push_str(item);
            }
            c.text(583., y, &row, 13, false, INK);
            y += 37.;
        }
        c.fill([546., 543., 234., 55.], 11., 0xf6f5fc);
        let (caption, text) = match calendar::rest(d) {
            Some((date, name)) if date == d => ("当天休息", name.to_string()),
            Some((date, _)) => ("下次公休", weekday_date(date)),
            None => ("下次公休", "暂无安排".into()),
        };
        c.text(558., 570., caption, 12, false, MUTED);
        c.text(628., 570., &text, 13, true, ACCENT);
    }
    fn list(&mut self, today: NaiveDate, page: usize) {
        let holidays = calendar::holidays(today);
        let pages = holidays.len().div_ceil(7).max(1);
        let page = page.min(pages - 1);
        self.card([20., 70., 780., 548.]);
        self.c.text(47., 106., "即将到来的假期", 18, true, INK);
        self.c.text(
            215.,
            107.,
            &format!("收录至 {} 年", calendar::LAST.year()),
            12,
            false,
            MUTED,
        );
        self.c.text(
            657.,
            106.,
            &format!("{} / {}", page + 1, pages),
            13,
            true,
            ACCENT,
        );
        self.arrows(
            718.,
            106.,
            page.checked_sub(1).map(Hit::Holidays),
            (page + 1 < pages).then_some(Hit::Holidays(page + 1)),
        );
        if holidays.is_empty() {
            self.c
                .text(309., 315., "暂无已收录的后续假期", 16, false, MUTED);
        }
        for (i, &(start, end, name)) in holidays.iter().skip(page * 7).take(7).enumerate() {
            let y = 140. + 65. * i as f32;
            self.button(
                Hit::Date(start.max(today)),
                [40., y, 740., 59.],
                11.,
                if i == 0 { 0xf6f5fc } else { WHITE },
                LAVENDER,
            );
            let c = &mut self.c;
            c.text(59., y + 30., name, 16, true, INK);
            let mut text = format!(
                "{} 年 {} 月 {} 日",
                start.year(),
                start.month(),
                start.day()
            );
            if start != end {
                text.push_str(&format!(" 至 {} 月 {} 日", end.month(), end.day()));
            }
            c.text(189., y + 30., &text, 13, false, MUTED);
            c.fill([470., y + 16., 82., 28.], 8., MINT);
            c.text(
                485.,
                y + 30.,
                &format!("共 {} 天", (end - start).num_days() + 1),
                13,
                true,
                GREEN,
            );
            let days = (start - today).num_days();
            let s = if days <= 0 {
                "放假中".into()
            } else {
                format!("还有 {days} 天")
            };
            c.text(626., y + 30., &s, 14, true, ACCENT);
            c.line(750., y + 25., 755., y + 30., 1.4, MUTED);
            c.line(755., y + 30., 750., y + 35., 1.4, MUTED);
        }
    }
}
