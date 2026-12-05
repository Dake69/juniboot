use juniboot_sdk::{listen, Event, Game, HostError, Level, Mod, Setting};

#[derive(Default)]
struct RoundTheClock {
    option: Option<Setting>,
    requested: Option<bool>,
    active: bool,
}

impl Mod for RoundTheClock {
    const EVENTS: u32 = listen::SAVE_LOADED | listen::ONE_SECOND | listen::RETURNED_TO_TITLE;

    fn initialize(&mut self, game: &mut Game<'_>) {
        let label = message(game, "toggle", "Play through the night");
        self.option = game.toggle("continuous_days", &label, true);
        if !game.command(
            "roundtheclock",
            "Show the continuous-day status. Change it in F8.",
        ) {
            game.log(Level::Warn, "Could not register /roundtheclock.");
        }
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        match event {
            Event::SaveLoaded => {
                self.requested = None;
                self.sync(game);
            }
            Event::OneSecond(_) => self.sync(game),
            Event::ReturnedToTitle => {
                let _ = game.continuous_days(false);
                self.requested = None;
                self.active = false;
            }
            Event::Command {
                name: "roundtheclock",
                ..
            } => self.report(game),
            _ => {}
        }
    }
}

impl RoundTheClock {
    fn enabled(&self, game: &Game<'_>) -> bool {
        self.option.and_then(|id| game.setting(id)) == Some(1)
    }

    fn sync(&mut self, game: &mut Game<'_>) {
        let Ok(context) = game.context() else { return };
        if !context.world_ready || context.screen_id != 0 {
            return;
        }
        let enabled = self.enabled(game) && context.host && !context.multiplayer;
        if self.requested == Some(enabled) {
            return;
        }
        self.requested = Some(enabled);
        match game.continuous_days(enabled) {
            Ok(()) => self.active = enabled,
            Err(error) => {
                self.active = false;
                game.log(
                    Level::Error,
                    format!("Could not apply continuous days: {error}"),
                );
            }
        }
    }

    fn report(&self, game: &mut Game<'_>) {
        let Ok(context) = game.context() else { return };
        let details = if !context.world_ready || !context.host || context.multiplayer {
            message(
                game,
                "unavailable",
                "Continuous days are available on a single-player farm.",
            )
        } else if self.active {
            message(game, "enabled", "Continuous days are on.")
        } else if game.player().is_some_and(|player| player.time >= 2600) {
            message(game, "pending", "This night continues until dawn.")
        } else {
            message(game, "disabled", "Continuous days are off.")
        };
        game.hud(details);
    }
}

fn message(game: &Game<'_>, key: &str, fallback: &str) -> String {
    match game.translate(key) {
        Ok(Some(text)) => text,
        Ok(None) | Err(HostError::Unavailable) => fallback.to_owned(),
        Err(error) => {
            game.log(Level::Warn, error.to_string());
            fallback.to_owned()
        }
    }
}

juniboot_sdk::export_mod!(RoundTheClock);
