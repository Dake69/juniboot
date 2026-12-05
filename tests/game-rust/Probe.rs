use juniboot_sdk::{listen, Event, Game, Level, Mod};

#[derive(Default)]
struct Probe {
    drew: bool,
    updated: bool,
}

impl Mod for Probe {
    const EVENTS: u32 = listen::GAME_READY
        | listen::SAVE_LOADED
        | listen::WARPED
        | listen::TICK
        | listen::RENDERED_WORLD
        | listen::BUTTON_PRESSED
        | listen::SAVING
        | listen::MOD_MESSAGE;

    fn initialize(&mut self, game: &mut Game<'_>) {
        assert_eq!(
            game.asset_bytes("example.bin").unwrap().unwrap(),
            b"\0\x01\xff"
        );
        assert!(game.asset_text("../juniboot.json").is_err());
        assert_eq!(
            game.translate("probe").unwrap().as_deref(),
            Some("Native probe")
        );
        assert!(!game.context().unwrap().world_ready);

        let defaults = game.read_config().unwrap().unwrap();
        assert!(defaults.contains("configured"));
        game.write_config(r#"{"configured":2}"#).unwrap();
        assert_eq!(
            game.read_config().unwrap().as_deref(),
            Some(r#"{"configured":2}"#)
        );
        game.write_global("word", Some("Farm 🌱")).unwrap();
        assert_eq!(game.read_global("word").unwrap().as_deref(), Some("Farm 🌱"));

        game.edit_string_asset("Data/Mail", "Juniboot.NativeProbe", Some("Rust mail"), 0)
            .unwrap();
        game.edit_record(
            "Data/Objects",
            "Juniboot.NativeProbe",
            Some(r#"{"Name":"Rust Probe","DisplayName":"Rust Probe","Description":"Integration specimen","Type":"Basic","Category":-300,"Price":0,"Texture":"LooseSprites/JunibootNativeProbe","SpriteIndex":0}"#),
            0,
        ).unwrap();
        game.replace_texture("LooseSprites/JunibootNativeProbe", "probe.png", 0)
            .unwrap();
        game.replace_map("Maps/JunibootNativeProbe", "probe.tmx", 0)
            .unwrap();
        assert!(game.command(
            "juniboot_native_probe",
            "Warp to town after testing the native SDK."
        ));
    }

    fn event(&mut self, game: &mut Game<'_>, event: Event<'_>) {
        match event {
            Event::GameReady => {
                let packs = game.content_packs().unwrap();
                assert_eq!(packs.len(), 1);
                assert_eq!(packs[0].id, "test.owned-pack");
                assert_eq!(
                    game.pack_bytes(&packs[0].id, "message.txt")
                        .unwrap()
                        .as_deref(),
                    Some(&b"Owned content"[..])
                );
                assert_eq!(
                    game.pack_bytes("juniboot.farm-ledger", "i18n/default.json")
                        .unwrap(),
                    None
                );
                game.log(Level::Info, "NATIVE-SDK owned package verified");
            }
            Event::SaveLoaded => {
                let frame = game.snapshot().unwrap();
                assert!(
                    frame.context.world_ready && frame.context.host && frame.context.screen_id == 0
                );
                assert!(frame.player.unwrap().day >= 1);
                assert!(game.is_loaded("juniboot.farm-ledger").unwrap());
                assert!(game.season().unwrap().is_some());
                assert_eq!(game.online_players().unwrap().len(), 1);
                assert_eq!(
                    game.asset_string("Data/Mail", "Juniboot.NativeProbe")
                        .unwrap()
                        .as_deref(),
                    Some("Rust mail")
                );
                assert!(game.invalidate_asset("Data/Mail").unwrap());
                assert_eq!(
                    game.asset_string("Data/Mail", "Juniboot.NativeProbe")
                        .unwrap()
                        .as_deref(),
                    Some("Rust mail")
                );
                game.send_message("test.native-probe", "ping", "Rust payload")
                    .unwrap();
                if let Some(data) = game.read_save("persisted").unwrap() {
                    assert_eq!(data, "Oak 🌳");
                    game.log(Level::Info, "NATIVE-SDK reloaded data");
                }
            }
            Event::ModMessage {
                sender: "test.native-probe",
                topic: "ping",
                text: "Rust payload",
            } => {
                game.write_save("ready", Some("true")).unwrap();
                game.log(Level::Info, "NATIVE-SDK deferred message");
            }
            Event::RenderedWorld if !self.drew => {
                game.draw_text(20, 20, "Rust SDK").unwrap();
                self.drew = true;
                game.log(Level::Info, "NATIVE-SDK world overlay");
            }
            Event::Tick(_) if !self.updated && game.context().unwrap().world_ready => {
                let _ = game.button_down("F9").unwrap();
                self.updated = true;
                game.log(Level::Info, "NATIVE-SDK input state");
            }
            Event::Command {
                name: "juniboot_native_probe",
                ..
            } => {
                game.warp("Town", 48, 23).unwrap();
            }
            Event::Warped { to: "Town", .. } => {
                assert_eq!(game.location().unwrap().as_deref(), Some("Town"));
                game.write_save("warped", Some("true")).unwrap();
                game.log(Level::Info, "NATIVE-SDK warped to town");
            }
            Event::Saving => {
                game.write_save("persisted", Some("Oak 🌳")).unwrap();
                game.log(Level::Info, "NATIVE-SDK saving");
            }
            _ => {}
        }
    }
}

juniboot_sdk::export_mod!(Probe);
