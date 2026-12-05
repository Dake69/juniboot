use juniboot_sdk::{Event, Game, Level, Mod, Setting};

#[derive(Default)]
struct WoodCommand {
    quantity: Option<Setting>,
}

impl Mod for WoodCommand {
    fn initialize(&mut self, game: &mut Game<'_>) {
        self.quantity = game.integer("wood", "Wood per command", 5, 1..=99);
        if !game.command("__COMMAND__", "Give the player a stack of Wood.") {
            game.log(Level::Error, "Could not register the chat command.");
        }
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        if let Event::Command {
            name: "__COMMAND__",
            ..
        } = event
        {
            let count = self.quantity.and_then(|id| game.setting(id)).unwrap_or(5);
            if game.give_item("(O)388", count) {
                game.hud(format!("Received {count} Wood."));
                game.log(Level::Info, format!("Gave {count} Wood."));
            } else {
                game.hud("Make room in your inventory first.");
            }
        }
    }
}

juniboot_sdk::export_mod!(WoodCommand);
