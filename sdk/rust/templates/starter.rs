use juniboot_sdk::{listen, Event, Game, Level, Mod};

#[derive(Default)]
struct MyMod;

impl Mod for MyMod {
    const EVENTS: u32 = listen::GAME_READY;

    fn initialize(&mut self, game: &mut Game<'_>) {
        game.log(Level::Info, "Native Rust mod initialized.");
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        if let Event::GameReady = event {
            game.log(Level::Info, "Stardew is ready.");
        }
    }
}

juniboot_sdk::export_mod!(MyMod);
