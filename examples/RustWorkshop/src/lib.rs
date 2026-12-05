use juniboot_sdk::{listen, Event, Game, Level, MenuItem, Mod, Setting};

const COMMAND: &str = "farm_ledger";
const COUNTER: &str = "documented_days";
const LAST_DAY: &str = "last_day";

#[derive(Default)]
struct FarmLedger {
    greet_on_arrival: Option<Setting>,
}

impl Mod for FarmLedger {
    const EVENTS: u32 = listen::DAY_STARTED | listen::WARPED;

    fn initialize(&mut self, game: &mut Game<'_>) {
        self.greet_on_arrival = game.toggle("greet", "Greet me in Pelican Town", true);
        if let Err(error) = game.register_menu(
            "ledger",
            "Farm Ledger",
            Some("Read the record for this farm"),
            &[
                MenuItem::Text("Farm Ledger records each day once."),
                MenuItem::Button {
                    action: "progress",
                    label: "Show number of recorded days",
                },
            ],
        ) {
            game.log(Level::Warn, error.to_string());
        }
        if !game.command(COMMAND, "Show how many farm days the ledger has recorded.") {
            game.log(Level::Warn, "Could not register the Farm Ledger command.");
        }
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        match event {
            Event::DayStarted => self.record_day(game),
            Event::Warped { to: "Town", .. }
                if self.greet_on_arrival.and_then(|id| game.setting(id)) == Some(1) =>
            {
                if let Ok(Some(message)) = game.translate("town") {
                    game.hud(message);
                }
            }
            Event::Command { name: COMMAND, .. }
            | Event::MenuAction {
                menu: "ledger",
                action: "progress",
            } => self.report(game),
            _ => {}
        }
    }
}

impl FarmLedger {
    fn record_day(&self, game: &mut Game<'_>) {
        let Ok(frame) = game.snapshot() else { return };
        let Some(player) = frame.player.filter(|_| frame.context.host) else {
            return;
        };
        // Include season in the key because Stardew repeats day numbers every season.
        let Ok(Some(season)) = game.season() else {
            return;
        };
        let day = format!("{}-{season}-{}", player.year, player.day);
        if game.read_save(LAST_DAY).ok().flatten().as_deref() == Some(&day) {
            return;
        }
        let count = self.count(game).saturating_add(1);
        if game.write_save(COUNTER, Some(&count.to_string())).is_ok() {
            let _ = game.write_save(LAST_DAY, Some(&day));
        }
    }

    fn count(&self, game: &Game<'_>) -> u32 {
        game.read_save(COUNTER)
            .ok()
            .flatten()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0)
    }

    fn report(&self, game: &mut Game<'_>) {
        let label = game
            .translate("summary")
            .ok()
            .flatten()
            .unwrap_or_else(|| "Days recorded".to_owned());
        game.hud(format!("{label}: {}", self.count(game)));
    }
}

juniboot_sdk::export_mod!(FarmLedger);
