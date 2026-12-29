use super::*;

impl Ui<'_> {
    fn pill(&mut self, h: Hit, x: f32, y: f32, w: f32, label: &str) {
        self.button(h, [x, y - 15., w, 30.], 8., 0xf5f4fb, LAVENDER);
        self.c.text(x + 12., y, label, 13, true, ACCENT);
    }
    fn select(&mut self, v: &View, h: Hit, x: f32, y: f32, w: f32) {
        if let Some((options, index)) = v.options(h) {
            self.pill(h, x, y, w, &options[index]);
            self.c
                .line(x + w - 19., y - 2., x + w - 15., y + 2., 1.5, ACCENT);
            self.c
                .line(x + w - 15., y + 2., x + w - 11., y - 2., 1.5, ACCENT);
        }
    }
    pub(super) fn advanced(&mut self, v: &View, left: Option<i32>) -> Result<()> {
        self.pill(Hit::Back, 20., 39., 80., "‹  返回");
        self.c.text(119., 39., "更多设置", 20, true, INK);
        self.card([20., 74., 370., 554.]);
        self.card([405., 74., 395., 554.]);
        let s = &v.form.draft;
        self.c.text(42., 105., "提醒设置", 16, true, INK);
        self.c.text(280., 105., "保存后生效", 12, false, MUTED);
        self.c.text(42., 148., "智能久坐提醒", 14, true, INK);
        let enabled = s.sedentary_minutes != 0;
        self.c.text(
            42.,
            171.,
            if enabled {
                "无操作满 5 分钟，回来后重新计时"
            } else {
                "先在首页开启久坐提醒"
            },
            12,
            false,
            MUTED,
        );
        if enabled {
            self.switch(Hit::Smart, 333., 141., s.smart_breaks);
        }
        self.c.text(42., 211., "下班前提醒收尾", 14, false, INK);
        self.select(v, Hit::Wrap, 239., 211., 126.);
        self.c.text(42., 256., "提醒音效", 14, false, INK);
        self.switch(Hit::Sound, 333., 247., s.sound);
        self.c.text(42., 299., "开机自动启动", 14, false, INK);
        self.switch(Hit::Autostart, 333., 290., s.autostart);
        self.c.text(42., 344., "下班提示语", 14, false, INK);
        self.button(
            Hit::Field(3),
            [41., 364., 325., 39.],
            8.,
            0xf6f6fb,
            LAVENDER,
        );
        let mut text: String = s.message.chars().take(20).collect();
        if text.len() < s.message.len() {
            text.push('…');
        }
        self.c.text(52., 383., &text, 13, false, INK);
        self.c.fill([42., 426., 324., 1.], 0., LINE);
        self.c.text(42., 459., "发薪日遇休息日", 14, true, INK);
        self.select(v, Hit::PayRule, 227., 459., 138.);
        self.pill(Hit::Import, 42., 508., 202., "导入旧版发薪日和罚球纪录");
        self.c.text(
            42.,
            543.,
            "仅补齐未设置的数据，导入时会短暂启动 WebView2",
            12,
            false,
            MUTED,
        );
        if v.dirty() {
            self.pill(Hit::Undo, 42., 592., 120., "未保存  ·  撤销");
        }
        self.button(Hit::Save, [256., 575., 110., 34.], 9., ACCENT, 0x503ea5);
        self.c.text(282., 592., "保存设置", 14, true, WHITE);
        self.c.text(428., 105., "桌面悬浮窗", 16, true, INK);
        self.c.text(671., 105., "即时生效", 12, false, MUTED);
        self.switch(Hit::Switch, 745., 96., !v.hidden);
        let pet = v.look.skin != Skin::Classic;
        self.button(Hit::Pet, [427., 135., 350., 136.], 12., 0xf6f5fc, 0xefedf9);
        let (frame, speech) = v.pet_frame(left);
        self.c.pet(
            456.,
            171.,
            &Frame {
                speech: speech.as_deref(),
                ..frame
            },
        )?;
        self.select(v, Hit::Skin, 604., 184., 142.);
        self.c
            .text(613., 227., "点击预览切换状态", 12, false, MUTED);
        self.c.text(428., 307., "悬浮窗动效", 14, false, INK);
        self.switch(Hit::Motion, 745., 298., v.look.motion);
        if !pet {
            self.c.text(
                428.,
                405.,
                "换成桌宠皮肤，就能预览节日装扮和气泡。",
                13,
                false,
                MUTED,
            );
            return Ok(());
        }
        self.c.text(428., 348., "靠边探头", 14, false, INK);
        self.switch(Hit::Edge, 745., 339., v.look.edge_peek);
        self.c.text(428., 389., "节日限定装扮", 14, false, INK);
        self.switch(Hit::Outfit, 745., 380., v.look.holiday_outfit);
        self.c.text(428., 430., "桌宠对话气泡", 14, false, INK);
        self.switch(Hit::Speech, 745., 421., v.look.speech);
        self.c.fill([428., 461., 349., 1.], 0., LINE);
        self.c.text(428., 493., "试穿装扮", 14, true, INK);
        self.c.text(498., 493., "仅预览", 12, false, MUTED);
        self.select(v, Hit::TryHat, 641., 493., 136.);
        self.pill(Hit::Speak, 428., 542., 101., "说句话");
        self.pill(Hit::Animate, 541., 542., 110., "动作预览");
        self.pill(Hit::Celebrate, 663., 542., 114., "下班彩蛋");
        if v.look.skin == Skin::Chick {
            self.pill(Hit::Play, 428., 592., 136., "鸡哥罚球 · 3 球");
            self.c
                .text(580., 592., "在悬浮窗按住蓄力，松手投篮", 12, false, MUTED);
        }
        Ok(())
    }
}
