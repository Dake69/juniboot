use juniboot_sdk::{
    listen, Event, Game, Level, Mod, SeamDirection, SeamEndpoint, Setting, WorldSeam,
};
use SeamDirection::{East, North, South};

const SEAMS: &[WorldSeam<'_>] = &[
    seam(("Farm", 80, 17), East, ("BusStop", 10, 23), 3),
    seam(("BusStop", 44, 24), East, ("Town", 0, 54), 2),
    seam(("Farm", 65, 41), South, ("Forest", 0, 68), 4),
    seam(("Farm", 0, 40), North, ("Backwoods", 40, 14), 2),
    seam(("Backwoods", 50, 13), East, ("Mountain", 0, 13), 4),
    seam(("Forest", 120, 25), East, ("Town", 0, 91), 3),
    seam(("Woods", 60, 15), East, ("Forest", 0, 7), 2),
    seam(("Town", 110, 54), South, ("Beach", 0, 39), 2),
    seam(("Town", 110, 94), South, ("Beach", 0, 67), 0),
    seam(("Town", 0, 81), North, ("Mountain", 41, 15), 2),
    seam(("Town", 0, 90), North, ("Mountain", 41, 57), 0),
    seam(("Town", 0, 98), North, ("Mountain", 41, 85), 0),
    seam(("Mountain", 0, 9), North, ("Railroad", 62, 29), 2),
    seam(("IslandSouth", 36, 12), East, ("IslandEast", 0, 46), 2),
    seam(("IslandWest", 106, 41), East, ("IslandSouth", 0, 11), 2),
    seam(("IslandSouth", 0, 18), North, ("IslandNorth", 90, 36), 1),
    seam(("IslandSouth", 0, 27), North, ("IslandNorth", 90, 43), 1),
    seam(("IslandSouth", 43, 29), East, ("IslandSouthEast", 0, 29), 1),
];

const fn seam<'a>(
    from: (&'a str, u16, u16),
    direction: SeamDirection,
    to: (&'a str, u16, u16),
    radius: u8,
) -> WorldSeam<'a> {
    WorldSeam {
        from: SeamEndpoint {
            map: from.0,
            edge: from.1,
            anchor: from.2,
        },
        direction,
        to: SeamEndpoint {
            map: to.0,
            edge: to.1,
            anchor: to.2,
        },
        radius,
    }
}

#[derive(Default)]
struct SeamlessValley {
    option: Option<Setting>,
    requested: Option<bool>,
}

impl Mod for SeamlessValley {
    const EVENTS: u32 = listen::SAVE_LOADED | listen::ONE_SECOND | listen::RETURNED_TO_TITLE;

    fn initialize(&mut self, game: &mut Game<'_>) {
        let label = game
            .translate("toggle")
            .ok()
            .flatten()
            .unwrap_or_else(|| "Connect outdoor maps".to_owned());
        self.option = game.toggle("seamless", &label, true);
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        if matches!(event, Event::ReturnedToTitle) {
            let _ = game.seamless_world(&[]);
            self.requested = None;
            return;
        }
        let Ok(context) = game.context() else { return };
        if !context.world_ready || context.screen_id != 0 {
            return;
        }
        let enabled =
            !context.multiplayer && self.option.and_then(|id| game.setting(id)) == Some(1);
        if self.requested == Some(enabled) {
            return;
        }
        self.requested = Some(enabled);
        if let Err(error) = game.seamless_world(if enabled { SEAMS } else { &[] }) {
            game.log(
                Level::Error,
                format!("Could not connect outdoor maps: {error}"),
            );
        }
    }
}

juniboot_sdk::export_mod!(SeamlessValley);
