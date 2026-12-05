use juniboot_sdk::{listen, Event, Game, Level, Mod, Setting};

#[derive(Default)]
struct MorningMessage {
    enabled: Option<Setting>,
}

impl Mod for MorningMessage {
    const EVENTS: u32 = listen::DAY_STARTED;

    fn initialize(&mut self, game: &mut Game<'_>) {
        self.enabled = game.toggle("greet", "Show a morning greeting", true);
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        if matches!(event, Event::DayStarted)
            && self.enabled.and_then(|flag| game.setting(flag)) == Some(1)
        {
            if let Some(player) = game.player() {
                game.hud(format!("Good morning! It is day {}.", player.day));
                game.log(
                    Level::Info,
                    format!("Morning greeting on day {}.", player.day),
                );
            }
        }
    }
}

juniboot_sdk::export_mod!(MorningMessage);
