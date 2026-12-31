use super::calendar;
use super::{
    draw::{Area, Canvas},
    state::Form,
};
use crate::model::CountdownSkin as Skin;
use ::windows::core::Result;
use chrono::{Datelike, Local, NaiveDate, Timelike};
use std::time::{Duration, Instant};
mod month;
mod more;
use crate::{
    extras::{Extras, Payday},
    model::{CountdownAppearance, Snapshot},
    widget::render::{Action, Frame},
};

const INK: u32 = 0x24243f;
const MUTED: u32 = 0x555971;
const ACCENT: u32 = 0x6953bb;
const ACTION: u32 = 0x5944af;
const LAVENDER: u32 = 0xeeeafd;
const WHITE: u32 = 0xffffff;
const LINE: u32 = 0xe2e2ef;
const GREEN: u32 = 0x14876b;

const WEEK: [&str; 7] = ["一", "二", "三", "四", "五", "六", "日"];
const SKINS: [(Skin, &str); 5] = [
    (Skin::Chick, "鸡哥"),
    (Skin::Cat, "趴趴猫"),
    (Skin::Dog, "小狗"),
    (Skin::Dragon, "白龙"),
    (Skin::Classic, "极简时钟"),
];
const BREAKS: [u16; 4] = [0, 30, 45, 60];

impl Canvas {
    fn section_title(&mut self, x: f32, cy: f32, text: &str) {
        // Leave room between strokes in dense Chinese headings at 96 DPI.
        self.text(x, cy, text, 17, false, INK);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    More,
    Smart,
    Wrap,
    Sound,
    Autostart,
    PayRule,
    Import,
    Motion,
    Edge,
    Outfit,
    Speech,
    Play,
    TryHat,
    Speak,
    Animate,
    Celebrate,
    OpenCalendar,
    Back,
    Date(NaiveDate),
    Holidays(usize),
    Pause,
    Temp,
    Field(usize),
    Breaks,
    Calendar,
    Undo,
    Save,
    Test,
    Pet,
    Switch,
    Skin,
    Phase(usize),
    Pay,
    Days(usize),
}
#[derive(Default)]
pub struct View {
    pub form: Form,
    pub hover: Option<Hit>,
    pub hits: Vec<(Area, Hit)>,
    pub status: Option<(Instant, String)>,
    pub phase: usize,
    pub skin: usize,
    pub hidden: bool,
    pub pay: Payday,
    pub more: bool,
    pub look: CountdownAppearance,
    reminder: String,
    finished: bool,
    sitting: String,
    sitting_progress: Option<f32>,
    hat: usize,
    action: Option<(Action, Instant)>,
    saying: Option<Instant>,
    line: usize,
    selected: Option<NaiveDate>,
    list: Option<usize>,
    drawn_day: Option<NaiveDate>,
}
fn weekday(d: NaiveDate) -> usize {
    d.weekday().num_days_from_monday() as usize
}

#[test]
fn skin_menu_receives_clicks_above_preview() {
    let v = View {
        hits: vec![
            ([526., 368., 256., 109.], Hit::Pet),
            ([655., 398., 116., 46.], Hit::Skin),
        ],
        ..Default::default()
    };
    assert!(v.hit(695., 420.) == Some(Hit::Skin));
    assert!(v.hit(580., 420.) == Some(Hit::Pet));
}

#[test]
fn reversing_the_switch_clears_unsaved_changes() {
    let mut v = View::default();
    v.choose(Hit::Calendar, 0);
    assert!(v.dirty());
    v.choose(Hit::Calendar, 0);
    assert!(!v.dirty());
}

#[test]
fn calendar_navigation_keeps_draft_and_stops_at_boundaries() {
    let mut v = View::default();
    v.choose(Hit::Calendar, 0);
    v.choose(Hit::Date(calendar::FIRST), 0);
    v.move_selection(-1);
    assert_eq!(v.selected, Some(calendar::FIRST));
    v.choose(Hit::Holidays(0), 0);
    v.move_selection(7);
    assert!(v.list.is_none());
    assert_eq!(
        v.selected,
        Some(calendar::FIRST + chrono::Duration::days(7))
    );
    v.choose(Hit::Back, 0);
    assert!(v.dirty());
    assert!(!v.browsing());
}
fn weekday_date(d: NaiveDate) -> String {
    format!("{} 月 {} 日 · 周{}", d.month(), d.day(), WEEK[weekday(d)])
}
impl View {
    pub fn sync(&mut self, s: Snapshot, prefs: std::result::Result<Extras, String>) {
        if !self.dirty() {
            self.form.draft = s.settings.clone();
        }
        self.form.accept(s.settings);
        self.form.temporary = s.temporary_work_date;
        self.form.paused = s.paused.then(|| Local::now().date_naive());
        self.hidden = !s.countdown_visible;
        if s.countdown_appearance.skin != self.look.skin {
            self.reset_preview();
        }
        self.look = s.countdown_appearance;
        self.skin = SKINS
            .iter()
            .position(|&(kind, _)| kind == self.look.skin)
            .unwrap_or(4);
        self.sitting_progress = None;
        self.sitting = if s.sedentary_idle {
            "离开中".into()
        } else if let Some(t) = s.sedentary_at {
            let left = (t - Local::now().timestamp()).max(0);
            let minutes = if s.sedentary_snoozed {
                5
            } else {
                self.form.saved.sedentary_minutes
            };
            self.sitting_progress =
                Some((1. - left as f32 / (60. * minutes.max(1) as f32)).clamp(0., 1.));
            format!(
                "{} {:02}:{:02}",
                if s.sedentary_snoozed {
                    "已推迟"
                } else {
                    "还剩"
                },
                left / 60,
                left % 60
            )
        } else {
            String::new()
        };
        self.finished = s.phase == "finished";
        self.reminder = s.warning.unwrap_or_else(|| match s.phase.as_str() {
            "paused" => "今天已暂停下班提醒".into(),
            "dayOff" => "今天休息".into(),
            "finished" => "今天的提醒已结束".into(),
            _ => s
                .next_at
                .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
                .map_or("等待提醒".into(), |t| {
                    format!("下次下班提醒 {}", t.with_timezone(&Local).format("%H:%M"))
                }),
        });
        match prefs {
            Ok(data) => self.pay = data.payday.unwrap_or_default(),
            Err(e) => self.reminder = e,
        }
    }
    pub fn new_look(&self, hit: Hit, i: usize) -> CountdownAppearance {
        let mut look = self.look;
        match hit {
            Hit::Skin => look.skin = SKINS[i].0,
            Hit::Motion => look.motion ^= true,
            Hit::Edge => look.edge_peek ^= true,
            Hit::Outfit => look.holiday_outfit ^= true,
            Hit::Speech => look.speech ^= true,
            _ => (),
        }
        look
    }
    pub fn reset_preview(&mut self) {
        self.action = None;
        self.phase = 0;
        self.hat = 0;
        self.saying = None;
    }
    pub fn animating(&self) -> bool {
        self.action
            .is_some_and(|(a, t)| t.elapsed().as_millis() < a.duration_ms() as u128)
    }
    fn play(&mut self, a: Action) {
        self.action = Some((a, Instant::now()));
        self.saying = None;
    }
    fn pet_frame(&self, left: Option<i32>) -> (Frame<'static>, Option<String>) {
        let (seconds, badge) = match self.phase {
            0 => (
                left,
                crate::widget::break_badge(&self.form.saved, crate::model::clock(), left),
            ),
            1 => (Some(3661), None),
            2 => (Some(728), None),
            3 => (Some(-4208), None),
            4 => (Some(728), Some("周五")),
            _ => (Some(728), Some("节前")),
        };
        let hat = match self.hat {
            0 if self.look.holiday_outfit => crate::widget::outfit(Local::now().date_naive()),
            0 | 1 => None,
            n => Some(n - 2),
        };
        let speech = self
            .saying
            .filter(|at| at.elapsed().as_secs() < 4)
            .map(|_| crate::widget::line(seconds, self.line, hat, badge));
        let action = self.action.and_then(|(a, start)| {
            let t = start.elapsed().as_secs_f32() * 1000. / a.duration_ms() as f32;
            (t < 1.).then_some((a, t))
        });
        (
            Frame {
                skin: self.look.skin,
                seconds,
                badge,
                hat,
                action,
                ..Default::default()
            },
            speech,
        )
    }
    pub fn browsing(&self) -> bool {
        self.selected.is_some()
    }
    pub fn needs_tick(&self) -> bool {
        !self.browsing() || self.drawn_day != Some(calendar::today())
    }
    pub fn move_selection(&mut self, offset: i64) {
        if let Some(d) = self.selected {
            let next = d + chrono::Duration::days(offset);
            if calendar::entry(next).is_some() {
                self.choose(Hit::Date(next), 0);
            }
        }
    }
    fn dirty(&self) -> bool {
        self.form.dirty()
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|([a, b, w, h], _)| x >= *a && y >= *b && x < a + w && y < b + h)
            .map(|v| v.1)
    }
    pub fn note(&mut self, s: &str) {
        self.status = Some((Instant::now(), s.into()));
    }
    pub fn choose(&mut self, hit: Hit, index: usize) {
        let d = &mut self.form;
        match hit {
            Hit::OpenCalendar => {
                self.selected = Some(calendar::today().clamp(calendar::FIRST, calendar::LAST));
                self.list = None;
            }
            Hit::Back => {
                self.more = false;
                self.reset_preview();
                self.selected = None;
                self.list = None;
            }
            Hit::Date(d) => {
                self.selected = Some(d);
                self.list = None;
            }
            Hit::Holidays(page) => self.list = Some(page),
            Hit::More => self.more = true,
            Hit::Smart => d.draft.smart_breaks ^= true,
            Hit::Wrap => d.draft.wrap_minutes = [0, 5, 10, 15][index],
            Hit::Sound => d.draft.sound ^= true,
            Hit::Autostart => d.draft.autostart ^= true,
            Hit::TryHat => self.hat = index,
            Hit::Speak => {
                self.saying = Some(Instant::now());
                self.line = self.line.wrapping_add(1);
                self.action = None;
            }
            Hit::Animate => self.play(if self.look.skin == Skin::Chick {
                Action::MOVES[index]
            } else {
                Action::Idle
            }),
            Hit::Celebrate => self.play(Action::Celebrate),
            Hit::Breaks => {
                d.draft.sedentary_minutes = BREAKS[index];
            }
            Hit::Calendar => {
                d.draft.follow_holiday_calendar ^= true;
            }
            Hit::Days(n) => {
                d.draft.days[n] ^= true;
            }
            Hit::Undo => {
                d.undo();
                self.note("已撤销修改");
            }
            Hit::Pet => {
                self.phase = (self.phase + 1) % if self.skin == 4 { 4 } else { 6 };
                self.saying = None;
            }
            Hit::Phase(n) => {
                self.phase = n;
                self.saying = None;
            }
            _ => {}
        }
    }
    pub fn options(&self, h: Hit) -> Option<(Vec<String>, usize)> {
        match h {
            Hit::PayRule => Some((
                ["按原日期", "提前至工作日", "顺延至工作日"]
                    .map(str::to_string)
                    .to_vec(),
                self.pay.rule as usize,
            )),
            Hit::Wrap => Some((
                ["关闭", "提前 5 分钟", "提前 10 分钟", "提前 15 分钟"]
                    .map(str::to_string)
                    .to_vec(),
                usize::from(self.form.draft.wrap_minutes / 5),
            )),
            Hit::TryHat => Some((
                [
                    "跟随设置",
                    "无装扮",
                    "圣诞节",
                    "春节",
                    "端午节",
                    "中秋节",
                    "万圣节",
                    "元旦",
                ]
                .map(str::to_string)
                .to_vec(),
                self.hat,
            )),
            Hit::Animate if self.look.skin == Skin::Chick => Some((
                ["胯下运球", "背带裤舞", "唱跳 Rap", "指尖转球"]
                    .map(str::to_string)
                    .to_vec(),
                usize::MAX,
            )),
            Hit::Skin => Some((
                SKINS.iter().map(|(_, s)| s.to_string()).collect(),
                self.skin,
            )),
            Hit::Breaks => Some((
                BREAKS.iter().map(|&n| breaks(n)).collect(),
                BREAKS
                    .iter()
                    .position(|&n| n == self.form.draft.sedentary_minutes)?,
            )),
            Hit::Pay => Some((
                std::iter::once("未设置".to_string())
                    .chain((1..=31).map(|n| format!("每月 {n} 日")))
                    .collect(),
                self.pay.day as usize,
            )),
            _ => None,
        }
    }
    pub fn draw(&mut self, c: &mut Canvas) -> Result<()> {
        self.hits.clear();
        if let Some(date) = self.selected {
            let today = calendar::today();
            self.drawn_day = Some(today);
            Ui {
                c,
                hover: self.hover,
                hits: &mut self.hits,
            }
            .month(date, today, self.list);
            return Ok(());
        }
        let now = Local::now();
        let day = now.date_naive();
        let second = now.num_seconds_from_midnight() as i32;
        let left = self.form.left(day, second);

        let mut hits = std::mem::take(&mut self.hits);
        let mut ui = Ui {
            c,
            hover: self.hover,
            hits: &mut hits,
        };
        if self.more {
            ui.advanced(self, left)?;
        } else {
            ui.c.city(super::draw::Scene::at(left, now.hour()))?;
            ui.header(&self.form, day, left, self.finished);
            ui.summary(&mut self.form, day, second, self.pay);
            ui.form(&self.form, &self.sitting, self.sitting_progress);
            ui.preview(self, left)?;
        }
        self.hits = hits;
        c.fill([21., 646., 7., 7.], 4., 0x5aba9c);
        let msg = self
            .status
            .as_ref()
            .filter(|(t, _)| t.elapsed() < Duration::from_secs(5))
            .map(|(_, s)| s.as_str());
        c.text(
            36.,
            649.,
            &msg.unwrap_or(&self.reminder)
                .chars()
                .take(48)
                .collect::<String>(),
            12,
            false,
            if msg.is_some() { ACCENT } else { MUTED },
        );
        c.text(
            678.,
            649.,
            concat!("OFFWORK    v", env!("CARGO_PKG_VERSION")),
            11,
            true,
            MUTED,
        );
        Ok(())
    }
}
fn breaks(n: u16) -> String {
    if n == 0 {
        "关闭".into()
    } else {
        format!("每 {n} 分钟")
    }
}
struct Ui<'a> {
    c: &'a mut Canvas,
    hover: Option<Hit>,
    hits: &'a mut Vec<(Area, Hit)>,
}
impl Ui<'_> {
    fn button(&mut self, h: Hit, area: Area, r: f32, normal: u32, hot: u32) {
        self.hits.push((area, h));
        self.c
            .fill(area, r, if self.hover == Some(h) { hot } else { normal });
    }
    fn switch(&mut self, h: Hit, x: f32, y: f32, on: bool) {
        self.button(
            h,
            [x, y, 32., 18.],
            9.,
            if on { ACCENT } else { 0xcecedd },
            if on { 0x503da6 } else { 0xb4afcc },
        );
        self.c
            .fill([x + if on { 16. } else { 2. }, y + 2., 14., 14.], 7., WHITE);
    }
    fn card(&mut self, [x, y, w, h]: Area) {
        self.c.fill([x, y, w, h], 15., LINE);
        self.c.fill([x + 1., y + 1., w - 2., h - 2.], 14., WHITE);
    }
    fn header(&mut self, d: &Form, day: NaiveDate, left: Option<i32>, finished: bool) {
        let c = &mut self.c;
        c.fill([20., 13., 32., 32.], 10., ACCENT);
        c.fill([29., 24., 14., 14.], 7., 0xffe6a2);
        c.fill([28., 31., 16., 8.], 0., ACCENT);
        for (a, b, x, y) in [
            (26., 31., 46., 31.),
            (29., 36., 43., 36.),
            (36., 18., 36., 21.),
            (25., 22., 28., 25.),
            (44., 25., 47., 22.),
        ] {
            c.line(a, b, x, y, 1.6, 0xffebae);
        }
        c.text(62., 28., "下班啦", 19, true, INK);
        c.text(128., 30., "O F F W O R K", 11, true, ACCENT);
        c.text(
            411.,
            28.,
            &format!(
                "{} 年 {} 月 {} 日    星期{}",
                day.year(),
                day.month(),
                day.day(),
                WEEK[weekday(day)]
            ),
            13,
            false,
            MUTED,
        );
        if let Some(info) = calendar::entry(day) {
            c.fill([597., 20., 1., 17.], 0., LINE);
            c.text(612., 28., info.lunar, 13, false, MUTED);
        }
        c.fill([727., 17., 73., 24.], 12., LAVENDER);
        c.text(
            738.,
            29.,
            if d.temporary == Some(day) {
                "临时上班"
            } else if d.paused == Some(day) {
                "提醒暂停"
            } else if d.saved.follow_holiday_calendar && calendar::entry(day).is_some() {
                "法定排班"
            } else {
                "个人排班"
            },
            13,
            true,
            ACCENT,
        );

        let (label, dot) = match left {
            None => ("今日安排", 0xacc9ff),
            Some(..=0) => ("已加班", 0xffc092),
            Some(1..=1800) => ("即将下班", 0xffe394),
            _ => ("距离下班", 0x91e3c6),
        };
        c.fill([44., 79., 8., 8.], 4., dot);
        c.text(61., 83., label, 14, false, WHITE);
        if left.is_some() {
            c.text(
                42.,
                119.,
                crate::widget::phase(left).1.trim_start_matches('+'),
                48,
                true,
                WHITE,
            );
        } else {
            c.text(42., 119., "休息中", 34, true, WHITE);
        }
        c.text(
            44.,
            169.,
            &format!(
                "{} {} 下班",
                if left.is_none() { "平时" } else { "今天" },
                d.saved.start_time
            ),
            13,
            false,
            WHITE,
        );
        let temporary = d.temporary == Some(day);
        if left.is_none() || temporary {
            self.button(Hit::Temp, [151., 155., 110., 28.], 8., 0x514b75, 0x696295);
            self.c.text(
                167.,
                169.,
                if temporary {
                    "取消临时上班"
                } else {
                    "今天临时上班"
                },
                13,
                false,
                WHITE,
            );
        }
        if left.is_some() && !finished {
            let x = if temporary { 269. } else { 151. };
            self.button(Hit::Pause, [x, 155., 110., 28.], 8., 0x514b75, 0x696295);
            self.c.text(
                x + 16.,
                169.,
                if d.paused == Some(day) {
                    "恢复下班提醒"
                } else {
                    "暂停下班提醒"
                },
                13,
                false,
                WHITE,
            );
        }
    }
    fn summary(&mut self, d: &mut Form, today: NaiveDate, sec: i32, pay: Payday) {
        self.card([20., 210., 780., 98.]);
        let public_day = calendar::today();
        let (title, sub) = match calendar::rest(public_day) {
            Some((next, name)) => {
                let when = match (next - public_day).num_days() {
                    0 => "今天".into(),
                    1 => "明天".into(),
                    n => format!("{n}天后"),
                };
                (format!("{when} · {name}"), weekday_date(next))
            }
            None => (
                "查看月历".to_string(),
                format!("已收录至 {} 年", calendar::LAST.year()),
            ),
        };
        self.button(
            Hit::OpenCalendar,
            [26., 219., 195., 79.],
            10.,
            WHITE,
            0xf7f6fd,
        );
        self.button(Hit::Pay, [232., 219., 195., 79.], 10., WHITE, 0xf7f6fd);
        let c = &mut self.c;
        for x in [226., 432.] {
            c.fill([x, 229., 1., 60.], 0., LINE);
        }
        c.fill([40., 241., 36., 36.], 11., LAVENDER);
        c.fill([49., 252., 18., 15.], 3., ACCENT);
        c.fill([50.5, 256., 15., 9.5], 1., LAVENDER);
        for x in [53., 61.] {
            c.fill([x, 249., 2., 6.], 1., ACCENT);
            c.fill([x, 259., 2., 2.], 1., ACCENT);
        }
        c.section_title(84., 249., &title);
        c.text(84., 271., &sub, 12, false, MUTED);
        c.line(208., 254., 212., 258., 1.4, MUTED);
        c.line(212., 258., 208., 262., 1.4, MUTED);
        c.fill([246., 241., 36., 36.], 11., 0xe0f5ef);
        c.fill([254., 252., 20., 15.], 3., GREEN);
        c.fill([255.5, 254., 17., 11.], 1., 0xe0f5ef);
        c.fill([267., 257., 7., 5.], 2., GREEN);
        c.line(255., 253., 270., 249., 1.6, GREEN);
        let (title, sub) = if let Some((date, estimate)) = pay.next(public_day) {
            let n = (date - public_day).num_days();
            (
                if n == 0 {
                    "今天发薪".into()
                } else {
                    format!("{n} 天后发薪")
                },
                format!(
                    "{}{}",
                    if estimate { "约 " } else { "" },
                    weekday_date(date)
                ),
            )
        } else {
            ("设置发薪日".into(), "选择每月几号".into())
        };
        c.section_title(294., 249., &title);
        c.text(294., 271., &sub, 12, false, MUTED);
        c.line(410., 254., 414., 258., 1.4, MUTED);
        c.line(414., 258., 410., 262., 1.4, MUTED);
        let (count, total) = d.progress(today, sec);
        let pct = count as f32 / total.max(1) as f32;
        c.section_title(452., 240., &format!("{} 年打工进度", today.year()));
        c.text(723., 240., &format!("{:.1}%", pct * 100.), 15, true, ACCENT);
        c.fill([452., 259., 328., 8.], 4., LINE);
        c.fill([452., 259., 328. * pct, 8.], 4., 0x8876dc);
        for n in 1..12 {
            c.fill([451. + 328. * n as f32 / 12., 259., 2., 8.], 0., WHITE);
        }
        c.text(
            452.,
            283.,
            &format!("已完成 {count} / {total} 个工作日"),
            12,
            false,
            MUTED,
        );
        c.text(
            703.,
            283.,
            &format!("还剩 {} 天", total - count),
            12,
            false,
            MUTED,
        );
    }
    fn save_button(&mut self, x: f32, width: f32) {
        self.button(Hit::Save, [x, 575., width, 34.], 9., ACTION, 0x49369b);
        self.c
            .text(x + (width - 64.) / 2., 592., "保存设置", 16, false, WHITE);
    }
    fn form(&mut self, form: &Form, sitting: &str, progress: Option<f32>) {
        let s = &form.draft;
        let dirty = form.dirty();
        self.card([20., 320., 476., 308.]);
        self.c.section_title(40., 346., "提醒安排");
        self.button(Hit::More, [260., 331., 94., 29.], 7., 0xf5f4fb, LAVENDER);
        self.c.text(277., 346., "更多设置", 15, false, ACTION);
        if dirty {
            self.button(Hit::Undo, [364., 331., 114., 29.], 7., WHITE, LAVENDER);
            self.c
                .text(370., 346., "未保存   ·   撤销", 12, false, ACCENT);
        }
        let minutes = form.interval_text();
        for (i, (label, value)) in [
            ("下班时间", &s.start_time),
            ("停止提醒", &s.end_time),
            ("重复间隔", &minutes),
        ]
        .iter()
        .enumerate()
        {
            let x = 39. + i as f32 * 150.;
            self.c.text(x, 381., label, 13, false, MUTED);
            self.c.fill([x, 396., 138., 36.], 8., LINE);
            self.button(
                Hit::Field(i),
                [x + 1., 397., 136., 34.],
                7.,
                0xfcfcfe,
                LAVENDER,
            );
            self.c.text(x + 12., 414., value, 15, true, INK);
            if i == 2 {
                self.c.text(x + 98., 414., "分钟", 12, false, MUTED);
            } else {
                self.c.fill([x + 110., 407., 14., 14.], 7., MUTED);
                self.c.fill([x + 111., 408., 12., 12.], 6., WHITE);
                self.c.line(x + 117., 410., x + 117., 414., 1., MUTED);
                self.c.line(x + 117., 414., x + 120., 416., 1., MUTED);
            }
        }
        self.c.text(40., 462., "久坐提醒", 14, false, INK);
        if s.sedentary_minutes != form.saved.sedentary_minutes {
            self.c.text(116., 462., "保存后生效", 12, false, MUTED);
        } else {
            self.c.text(116., 462., sitting, 12, false, GREEN);
            if let Some(p) = progress {
                self.c.fill([220., 460., 130., 4.], 2., LINE);
                self.c.fill([220., 460., 130. * p, 4.], 2., GREEN);
            }
        }
        self.button(Hit::Breaks, [372., 446., 106., 32.], 7., WHITE, LAVENDER);
        self.c
            .text(385., 462., &breaks(s.sedentary_minutes), 13, false, INK);
        self.c.line(458., 461., 462., 465., 1.5, ACCENT);
        self.c.line(462., 465., 466., 461., 1.5, ACCENT);
        self.c.text(40., 499., "跟随法定放假与调休", 14, false, INK);
        self.switch(Hit::Calendar, 445., 490., s.follow_holiday_calendar);
        self.c.text(
            40.,
            536.,
            if s.follow_holiday_calendar {
                "日历未收录时"
            } else {
                "每周提醒日"
            },
            14,
            false,
            INK,
        );
        for (i, day) in WEEK.iter().enumerate() {
            let x = 260. + i as f32 * 32.;
            self.button(
                Hit::Days(i),
                [x, 523., 26., 26.],
                7.,
                if s.days[i] { LAVENDER } else { 0xf6f6f9 },
                0xddd5fa,
            );
            self.c.text(
                x + 7.,
                536.,
                day,
                12,
                s.days[i],
                if s.days[i] { ACCENT } else { MUTED },
            );
        }
        self.c.fill([40., 561., 437., 1.], 0., LINE);
        self.button(Hit::Test, [39., 575., 109., 34.], 9., 0xf4f2fc, LAVENDER);
        self.c.text(62., 592., "测试提醒", 16, false, ACTION);
        self.save_button(368., 109.);
    }
    fn preview(&mut self, v: &View, left: Option<i32>) -> Result<()> {
        let (skin, hidden, phase) = (v.skin, v.hidden, v.phase);
        self.card([508., 320., 292., 308.]);
        self.c.section_title(527., 346., "桌面悬浮窗");
        self.switch(Hit::Switch, 750., 337., !hidden);
        self.button(Hit::More, [623., 332., 112., 28.], 7., WHITE, LAVENDER);
        self.c.text(649., 346., "桌宠设置", 15, false, ACTION);
        let (_, name) = SKINS[skin];
        self.button(Hit::Pet, [526., 368., 256., 109.], 12., 0xf5f4fb, 0xefedf9);
        self.button(Hit::Skin, [655., 398., 116., 46.], 10., 0xebe8fa, 0xded8fa);
        self.c.text(666., 420., name, 16, false, INK);
        self.c.line(747., 419., 751., 423., 1.5, ACCENT);
        self.c.line(751., 423., 755., 419., 1.5, ACCENT);
        let (frame, _) = v.pet_frame(left);
        self.c.pet(535., 371., &frame)?;
        if v.look.skin == Skin::Chick {
            self.button(Hit::Play, [672., 484., 109., 28.], 8., LAVENDER, 0xdfdbff);
            self.c
                .text(679., 498., "鸡哥罚球 · 3 球", 14, false, ACTION);
        }
        self.c.text(527., 500., "状态预览", 15, false, INK);
        for (i, title) in ["实时", "平时", "半小时内", "加班", "周五", "节前"]
            .iter()
            .enumerate()
        {
            if skin == 4 && i >= 4 {
                break;
            }
            let x = 527. + (i % 3) as f32 * 87.;
            let y = 520. + (i / 3) as f32 * 41.;
            self.button(
                Hit::Phase(i),
                [x, y, 79., 32.],
                8.,
                if phase == i { ACCENT } else { 0xf4f3f9 },
                0x8d7bd3,
            );
            self.c.text(
                x + if i == 2 { 14. } else { 27. },
                y + 16.,
                title,
                13,
                false,
                if phase == i || self.hover == Some(Hit::Phase(i)) {
                    WHITE
                } else {
                    INK
                },
            );
        }
        Ok(())
    }
}

#[test]
fn previews_do_not_change_live_pet_or_draft() {
    let mut v = View::default();
    v.look.skin = Skin::Chick;
    v.look.holiday_outfit = false;
    v.choose(Hit::More, 0);
    v.choose(Hit::TryHat, 3);
    v.choose(Hit::Phase(3), 0);
    v.choose(Hit::Speak, 0);
    let (f, line) = v.pet_frame(Some(9000));
    assert_eq!(f.seconds, Some(-4208));
    assert_eq!(f.hat, Some(1));
    assert!(line.is_some());
    assert!(!v.look.holiday_outfit && !v.dirty());
    v.choose(Hit::Wrap, 2);
    v.choose(Hit::Back, 0);
    assert!(v.dirty());
    assert_eq!(v.form.draft.wrap_minutes, 10);
    assert_eq!(v.form.saved.wrap_minutes, 0);
    let (f, line) = v.pet_frame(Some(9000));
    assert_eq!(f.seconds, Some(9000));
    assert!(f.hat.is_none() && line.is_none());
}
#[test]
fn scene_changes_on_half_hour_and_overtime() {
    use super::draw::Scene::*;
    assert!(super::draw::Scene::at(None, 15) == Morning);
    assert!(super::draw::Scene::at(Some(1801), 11) == Morning);
    assert!(super::draw::Scene::at(Some(1801), 12) == Sunset);
    assert!(super::draw::Scene::at(Some(1800), 17) == Soon);
    assert!(super::draw::Scene::at(Some(1), 17) == Soon);
    assert!(super::draw::Scene::at(Some(0), 18) == Night);
}
