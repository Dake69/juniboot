use juniboot_sdk::{listen, Event, Game, Level, Mod, Setting};

#[derive(Default)]
struct Valley120 {
    option: Option<Setting>,
    requested: Option<bool>,
}

impl Mod for Valley120 {
    const EVENTS: u32 = listen::ONE_SECOND | listen::SAVE_LOADED;

    fn initialize(&mut self, game: &mut Game<'_>) {
        let label = message(game, "toggle", "120 FPS rendering");
        self.option = game.toggle("high_refresh", &label, true);
        if !game.command("fps", "Show the frame and simulation rates.") {
            game.log(Level::Warn, "Could not register /fps.");
        }
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        if let Event::Command { name: "fps", .. } = event {
            let Ok(rate) = game.frame_rate() else { return };
            let status = if rate.target == 120 && rate.draws != 0 {
                message(
                    game,
                    "rate",
                    "{draws} FPS, {updates} updates/s (limit {target})",
                )
            } else if rate.target == 120 {
                message(game, "waiting", "Measuring frame rate…")
            } else {
                message(game, "off", "120 FPS is off. Change it in F8.")
            };
            game.hud(
                status
                    .replace("{draws}", &rate.draws.to_string())
                    .replace("{updates}", &rate.updates.to_string())
                    .replace("{target}", &rate.target.to_string()),
            );
            return;
        }
        let Ok(context) = game.context() else { return };
        if context.screen_id != 0 || !context.world_ready {
            return;
        }
        let enabled = self.option.and_then(|id| game.setting(id)) == Some(1);
        if self.requested == Some(enabled) {
            return;
        }
        self.requested = Some(enabled);
        if let Err(error) = game.high_refresh(enabled) {
            game.log(
                Level::Error,
                format!("Could not set the frame cap: {error}"),
            );
        }
    }
}

fn message(game: &Game<'_>, key: &str, fallback: &str) -> String {
    game.translate(key)
        .ok()
        .flatten()
        .unwrap_or_else(|| fallback.to_owned())
}

juniboot_sdk::export_mod!(Valley120);
