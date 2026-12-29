pub(crate) mod calendar;
mod desktop;
mod draw;
mod state;
mod view;

use crate::{commands, extras, windows};
pub(crate) use desktop::{notify, show, shutdown};
use tauri::Manager;
use view::Hit;

// Never hold a UI borrow across native calls: menus, windows and WebView creation
// can synchronously dispatch other window messages.
fn dispatch(app: &tauri::AppHandle, hit: Hit, index: usize) -> Result<(), String> {
    use desktop::{change, read};
    match hit {
        Hit::Save => {
            let draft = read(|v| v.form.pending())?;
            let snapshot = commands::save_settings(app.clone(), draft, app.state())?;
            change(|v| {
                v.form.draft = snapshot.settings.clone();
                v.form.accept(snapshot.settings);
                v.note("设置已保存");
            });
        }
        Hit::Pause | Hit::Temp => {
            let snap = commands::get_snapshot(app.state())?;
            let action = match hit {
                Hit::Temp
                    if snap.temporary_work_date == Some(chrono::Local::now().date_naive()) =>
                {
                    "cancel_work_today"
                }
                Hit::Temp => "work_today",
                _ if snap.paused => "resume",
                _ => "pause",
            };
            commands::change_reminder(app, action)?;
        }
        Hit::Test => commands::test_reminder(app.clone(), app.state())?,
        Hit::Switch => windows::change_countdown_visibility(app, None)?,
        Hit::Skin | Hit::Motion | Hit::Edge | Hit::Outfit | Hit::Speech => {
            let next = read(|v| v.new_look(hit, index));
            windows::apply_appearance(app.clone(), next)?;
        }
        Hit::Pay | Hit::PayRule => {
            let mut p = read(|v| v.pay);
            if hit == Hit::Pay {
                p.day = index as u32;
            } else {
                p.rule = [
                    extras::Rule::Fixed,
                    extras::Rule::Earlier,
                    extras::Rule::Later,
                ][index];
            }
            extras::update(app, |data| data.payday = Some(p))?;
            change(|v| v.note("发薪设置已保存"));
        }
        Hit::Import => {
            change(|v| v.note("正在查找旧版数据…"));
            extras::import(app)?;
        }
        Hit::Play => {
            windows::change_countdown_visibility(app, Some(true))?;
            if app.get_webview_window("countdown").is_some() {
                use tauri::Emitter;
                app.emit_to("countdown", "start-chick-challenge", ())
                    .map_err(|e| e.to_string())?;
            } else {
                crate::widget::start_game(app)?;
            }
            change(|v| v.note("球场已开启，在桌面悬浮窗按住蓄力，绿区松手"));
        }
        _ => change(|v| v.choose(hit, index)),
    }
    Ok(())
}
