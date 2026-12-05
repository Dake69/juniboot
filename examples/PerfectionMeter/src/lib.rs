use std::collections::BTreeMap;

use juniboot_sdk::{listen, Event, Game, Level, Mod, Perfection, Setting};

#[derive(Default)]
struct PerfectionMeter {
    option: Option<Setting>,
    meters: BTreeMap<i32, u16>,
}

impl Mod for PerfectionMeter {
    const EVENTS: u32 = listen::SAVE_LOADED
        | listen::TIME_CHANGED
        | listen::SAVED
        | listen::ONE_SECOND
        | listen::RETURNED_TO_TITLE;

    fn initialize(&mut self, game: &mut Game<'_>) {
        let toggle = label(game, "toggle", "Show perfection meter");
        self.option = game.toggle("show_meter", &toggle, true);
        if !game.command(
            "perfection",
            "Show the farm's perfection progress and requirements.",
        ) {
            game.log(Level::Warn, "Could not register /perfection.");
        }
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        match event {
            Event::SaveLoaded | Event::TimeChanged { .. } | Event::Saved => self.refresh(game),
            Event::OneSecond(_) => {
                if let Ok(context) = game.context() {
                    let displayed = self.meters.contains_key(&context.screen_id);
                    if context.world_ready && displayed != self.visible(game) {
                        self.refresh(game);
                    }
                }
            }
            Event::ReturnedToTitle => {
                if let Ok(context) = game.context() {
                    self.meters.remove(&context.screen_id);
                    let _ = game.set_hud_meter(None);
                }
            }
            Event::Command {
                name: "perfection", ..
            } => self.report(game),
            _ => {}
        }
    }
}

impl PerfectionMeter {
    fn visible(&self, game: &Game<'_>) -> bool {
        self.option.and_then(|id| game.setting(id)) == Some(1)
    }

    fn refresh(&mut self, game: &mut Game<'_>) {
        let Ok(context) = game.context() else { return };
        if !self.visible(game) {
            if self.meters.remove(&context.screen_id).is_some() {
                let _ = game.set_hud_meter(None);
            }
            return;
        }
        match game.perfection() {
            Ok(Some(score)) => {
                let previous = self.meters.get(&context.screen_id);
                if previous == Some(&score.total) {
                    return;
                }
                let title = label(game, "label", "Perfection");
                let text = format!("{title}  {}", percentage(score.total));
                match game.set_hud_meter(Some((score.total, &text))) {
                    Ok(()) => {
                        self.meters.insert(context.screen_id, score.total);
                    }
                    Err(error) => game.log(Level::Error, format!("HUD meter: {error}")),
                }
            }
            Ok(None) => {}
            Err(error) => game.log(Level::Error, format!("Perfection tracker: {error}")),
        }
    }

    fn report(&mut self, game: &mut Game<'_>) {
        self.refresh(game);
        let Ok(Some(score)) = game.perfection() else {
            return;
        };
        let title = label(game, "label", "Perfection");
        let base = label(game, "base", "Tracker score before waivers");
        let waivers = label(game, "waivers", "Waivers");
        game.hud(format!(
            "{title} {}  |  {base} {}  |  {waivers} {}",
            percentage(score.total),
            percentage(score.before_waivers),
            score.waivers
        ));

        let rows = categories(score);
        for group in rows.chunks(3) {
            let text = group
                .iter()
                .map(|(key, fallback, progress)| {
                    let name = label(game, key, fallback);
                    format!("{name} {}", percentage(*progress))
                })
                .collect::<Vec<_>>()
                .join("   ");
            game.hud(text);
        }
    }
}

fn categories(score: Perfection) -> [(&'static str, &'static str, u16); 11] {
    [
        ("shipped", "Shipping", score.shipped),
        ("obelisks", "Obelisks", score.obelisks),
        ("gold_clock", "Gold Clock", score.gold_clock),
        ("monster_slayer", "Monster Slayer", score.monster_slayer),
        ("friendship", "Friendship", score.friendship),
        ("skills", "Skills", score.skills),
        ("stardrops", "Stardrops", score.stardrops),
        ("cooking", "Cooking", score.cooking),
        ("crafting", "Crafting", score.crafting),
        ("fish", "Fishing", score.fish),
        ("walnuts", "Walnuts", score.walnuts),
    ]
}

fn percentage(value: u16) -> String {
    format!("{}.{}%", value / 100, value % 100 / 10)
}

fn label(game: &Game<'_>, key: &str, fallback: &str) -> String {
    game.translate(key)
        .ok()
        .flatten()
        .unwrap_or_else(|| fallback.to_owned())
}

juniboot_sdk::export_mod!(PerfectionMeter);
