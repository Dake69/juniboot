//! Safe Rust interface to the Juniboot game host. Call it from a mod callback.
#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::c_void;
use std::marker::PhantomData;

mod services;
pub use services::{
    ContentPack, Context, Frame, FrameRate, HostError, MenuItem, Perfection, SeamDirection,
    SeamEndpoint, WorldSeam,
};

pub const ABI_VERSION: u32 = 2;

pub mod listen {
    pub const GAME_READY: u32 = 1 << 1;
    pub const SAVE_LOADED: u32 = 1 << 2;
    pub const DAY_STARTED: u32 = 1 << 3;
    pub const SAVING: u32 = 1 << 4;
    pub const TICK: u32 = 1 << 5;
    pub const RETURNED_TO_TITLE: u32 = 1 << 6;
    pub const SAVED: u32 = 1 << 8;
    pub const DAY_ENDING: u32 = 1 << 9;
    pub const TIME_CHANGED: u32 = 1 << 10;
    pub const ONE_SECOND: u32 = 1 << 11;
    pub const WARPED: u32 = 1 << 12;
    pub const MENU_CHANGED: u32 = 1 << 13;
    pub const BUTTON_PRESSED: u32 = 1 << 14;
    pub const BUTTON_RELEASED: u32 = 1 << 15;
    pub const RENDERED_WORLD: u32 = 1 << 16;
    pub const RENDERED_MENU: u32 = 1 << 17;
    pub const SAVE_CREATING: u32 = 1 << 18;
    pub const SAVE_CREATED: u32 = 1 << 19;
    pub const TICKING: u32 = 1 << 20;
    pub const MOD_MESSAGE: u32 = 1 << 21;
    pub const NETWORK_MESSAGE: u32 = 1 << 22;
}

pub trait Mod: Default {
    const EVENTS: u32 = 0;

    fn initialize(&mut self, _game: &mut Game<'_>) {}
    fn event(&mut self, _game: &mut Game<'_>, _event: Event<'_>) {}
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy)]
pub enum Event<'a> {
    GameReady,
    SaveLoaded,
    DayStarted,
    Saving,
    Tick(u32),
    ReturnedToTitle,
    Saved,
    DayEnding,
    TimeChanged {
        old: u16,
        new: u16,
    },
    OneSecond(u32),
    Warped {
        from: &'a str,
        to: &'a str,
    },
    MenuChanged {
        from: &'a str,
        to: &'a str,
    },
    ButtonPressed(&'a str),
    ButtonReleased(&'a str),
    RenderedWorld,
    RenderedMenu,
    SaveCreating,
    SaveCreated,
    Ticking(u32),
    ModMessage {
        sender: &'a str,
        topic: &'a str,
        text: &'a str,
    },
    NetworkMessage {
        player: i64,
        sender: &'a str,
        topic: &'a str,
        json: &'a str,
    },
    /// An action button in a window registered by this mod.
    MenuAction {
        menu: &'a str,
        action: &'a str,
    },
    /// Text after the command name, with leading whitespace removed.
    Command {
        name: &'a str,
        arguments: &'a str,
    },
}

#[repr(i32)]
#[derive(Debug, Clone, Copy)]
pub enum Level {
    Debug = 0,
    Info = 1,
    Warn = 2,
    Error = 3,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct Player {
    pub day: i32,
    pub year: i32,
    pub time: i32,
    pub money: i32,
    pub tile_x: i32,
    pub tile_y: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct Setting(u32);

/// A save operation is unavailable on clients, at the title screen, or if its
/// key or value is invalid. Keys use ASCII letters, digits, periods, dashes, or
/// underscores. Values can hold up to one MiB of UTF-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveError;

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("save data unavailable or invalid")
    }
}

impl std::error::Error for SaveError {}

#[doc(hidden)]
#[repr(C)]
pub struct Host {
    version: u32,
    size: u32,
    context: *mut c_void,
    message: unsafe extern "C" fn(*mut c_void, i32, *const u8, usize) -> i32,
    player: unsafe extern "C" fn(*mut c_void, *mut Player) -> i32,
    define_setting: unsafe extern "C" fn(
        *mut c_void,
        *const u8,
        usize,
        *const u8,
        usize,
        i32,
        i32,
        i32,
        i32,
    ) -> u32,
    read_setting: unsafe extern "C" fn(*mut c_void, u32, *mut i32) -> i32,
    command: unsafe extern "C" fn(*mut c_void, *const u8, usize, *const u8, usize) -> i32,
    give_item: unsafe extern "C" fn(*mut c_void, *const u8, usize, i32) -> i32,
    save: unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut u8, usize, i32) -> isize,
    service: unsafe extern "C" fn(
        *mut c_void,
        u32,
        *const u8,
        usize,
        services::Output,
        *mut c_void,
    ) -> i32,
    snapshot: unsafe extern "C" fn(*mut c_void, *mut services::RawFrame) -> i32,
}

pub struct Game<'a> {
    host: &'a Host,
    // Calls must stay on the main game thread.
    _main_thread: PhantomData<*mut ()>,
}

impl Game<'_> {
    pub fn log(&self, level: Level, message: impl AsRef<str>) {
        self.message(level as i32, message.as_ref());
    }

    pub fn hud(&mut self, message: impl AsRef<str>) -> bool {
        self.message(4, message.as_ref())
    }

    pub fn player(&self) -> Option<Player> {
        let mut player = Player::default();
        let ok = unsafe { (self.host.player)(self.host.context, &mut player) };
        (ok == 1).then_some(player)
    }

    /// Register in initialize(). The value is editable in Juniboot Control (F8).
    pub fn toggle(&mut self, key: &str, label: &str, default: bool) -> Option<Setting> {
        self.define_setting(key, label, i32::from(default), 0, 1, 1)
    }

    /// Register in initialize(). The bounds are inclusive.
    pub fn integer(
        &mut self,
        key: &str,
        label: &str,
        default: i32,
        range: std::ops::RangeInclusive<i32>,
    ) -> Option<Setting> {
        self.define_setting(key, label, default, *range.start(), *range.end(), 0)
    }

    pub fn setting(&self, setting: Setting) -> Option<i32> {
        let mut value = 0;
        let ok = unsafe { (self.host.read_setting)(self.host.context, setting.0, &mut value) };
        (ok == 1).then_some(value)
    }

    /// Register in initialize(). The player invokes it with /name in Stardew chat.
    pub fn command(&mut self, name: &str, help: &str) -> bool {
        unsafe {
            (self.host.command)(
                self.host.context,
                name.as_ptr(),
                name.len(),
                help.as_ptr(),
                help.len(),
            ) == 1
        }
    }

    /// Give an item by Stardew's qualified ID, e.g. "(O)388" for Wood.
    /// Returns false if the world is unavailable, the ID is invalid or the inventory is full.
    pub fn give_item(&mut self, qualified_id: &str, count: i32) -> bool {
        unsafe {
            (self.host.give_item)(
                self.host.context,
                qualified_id.as_ptr(),
                qualified_id.len(),
                count,
            ) == 1
        }
    }

    /// Read a value in this mod's namespace from the active save.
    pub fn read_save(&self, key: &str) -> Result<Option<String>, SaveError> {
        let size = unsafe {
            (self.host.save)(
                self.host.context,
                key.as_ptr(),
                key.len(),
                std::ptr::null_mut(),
                0,
                0,
            )
        };
        match size {
            -1 => Ok(None),
            size if (0..=1024 * 1024).contains(&size) => {
                let mut bytes = vec![0; size as usize];
                let copied = unsafe {
                    (self.host.save)(
                        self.host.context,
                        key.as_ptr(),
                        key.len(),
                        bytes.as_mut_ptr(),
                        bytes.len(),
                        0,
                    )
                };
                if copied != size {
                    return Err(SaveError);
                }
                String::from_utf8(bytes).map(Some).map_err(|_| SaveError)
            }
            _ => Err(SaveError),
        }
    }

    /// Store a string in this mod's namespace. Stardew writes it with its normal save.
    /// Pass None to remove the key.
    pub fn write_save(&mut self, key: &str, value: Option<&str>) -> Result<(), SaveError> {
        let (bytes, length, mode) = match value {
            Some(text) => (text.as_ptr().cast_mut(), text.len(), 1),
            None => (std::ptr::null_mut(), 0, 2),
        };
        let status = unsafe {
            (self.host.save)(
                self.host.context,
                key.as_ptr(),
                key.len(),
                bytes,
                length,
                mode,
            )
        };
        if status == 0 {
            Ok(())
        } else {
            Err(SaveError)
        }
    }

    fn message(&self, kind: i32, message: &str) -> bool {
        unsafe {
            (self.host.message)(self.host.context, kind, message.as_ptr(), message.len()) == 1
        }
    }

    fn define_setting(
        &mut self,
        key: &str,
        label: &str,
        default: i32,
        min: i32,
        max: i32,
        toggle: i32,
    ) -> Option<Setting> {
        let id = unsafe {
            (self.host.define_setting)(
                self.host.context,
                key.as_ptr(),
                key.len(),
                label.as_ptr(),
                label.len(),
                default,
                min,
                max,
                toggle,
            )
        };
        (id > 0).then_some(Setting(id))
    }
}

/// Export the Juniboot entry points. Call once at crate root.
#[macro_export]
macro_rules! export_mod {
    ($mod:ty) => {
        std::thread_local! {
            static JUNIBOOT_MOD: std::cell::RefCell<$mod> = std::cell::RefCell::new(Default::default());
        }

        #[no_mangle]
        pub extern "C" fn juniboot_abi_version() -> u32 {
            $crate::ABI_VERSION
        }

        #[no_mangle]
        pub extern "C" fn juniboot_subscriptions() -> u32 {
            <$mod as $crate::Mod>::EVENTS
        }

        #[no_mangle]
        extern "C" fn juniboot_dispatch(
            host: *const $crate::Host, kind: u32, value: u32, text: *const u8, length: usize,
        ) -> i32 {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                JUNIBOOT_MOD.with(|state| unsafe {
                    $crate::dispatch(&mut *state.borrow_mut(), host, kind, value, text, length)
                })
            })).unwrap_or(-1)
        }
    };
}

#[doc(hidden)]
/// # Safety
/// Juniboot must supply a valid host vtable and a readable UTF-8 payload during the call.
pub unsafe fn dispatch(
    plugin: &mut impl Mod,
    host: *const Host,
    kind: u32,
    value: u32,
    payload: *const u8,
    length: usize,
) -> i32 {
    let Some(host) = (unsafe { host.as_ref() }) else {
        return -2;
    };
    if host.version != ABI_VERSION || (host.size as usize) < std::mem::size_of::<Host>() {
        return -2;
    }

    let mut game = Game {
        host,
        _main_thread: PhantomData,
    };
    let text = || {
        if length == 0 {
            return Some("");
        }
        if payload.is_null() {
            return None;
        }
        std::str::from_utf8(unsafe { std::slice::from_raw_parts(payload, length) }).ok()
    };
    let event = match kind {
        0 => {
            plugin.initialize(&mut game);
            return 0;
        }
        1 => Event::GameReady,
        2 => Event::SaveLoaded,
        3 => Event::DayStarted,
        4 => Event::Saving,
        5 => Event::Tick(value),
        6 => Event::ReturnedToTitle,
        7 | 12 | 13 | 23 => {
            let Some((first, second)) = text().and_then(|value| value.split_once('\0')) else {
                return -2;
            };
            match kind {
                7 => Event::Command {
                    name: first,
                    arguments: second,
                },
                12 => Event::Warped {
                    from: first,
                    to: second,
                },
                13 => Event::MenuChanged {
                    from: first,
                    to: second,
                },
                _ => Event::MenuAction {
                    menu: first,
                    action: second,
                },
            }
        }
        8 => Event::Saved,
        9 => Event::DayEnding,
        10 => Event::TimeChanged {
            old: (value >> 16) as u16,
            new: value as u16,
        },
        11 => Event::OneSecond(value),
        14 | 15 => {
            let Some(button) = text() else { return -2 };
            if kind == 14 {
                Event::ButtonPressed(button)
            } else {
                Event::ButtonReleased(button)
            }
        }
        16 => Event::RenderedWorld,
        17 => Event::RenderedMenu,
        18 => Event::SaveCreating,
        19 => Event::SaveCreated,
        20 => Event::Ticking(value),
        21 => {
            let Some((sender, rest)) = text().and_then(|value| value.split_once('\0')) else {
                return -2;
            };
            let Some((topic, text)) = rest.split_once('\0') else {
                return -2;
            };
            Event::ModMessage {
                sender,
                topic,
                text,
            }
        }
        22 => {
            let Some((player, rest)) = text().and_then(|value| value.split_once('\0')) else {
                return -2;
            };
            let Some((sender, rest)) = rest.split_once('\0') else {
                return -2;
            };
            let Some((topic, json)) = rest.split_once('\0') else {
                return -2;
            };
            let Ok(player) = player.parse() else {
                return -2;
            };
            Event::NetworkMessage {
                player,
                sender,
                topic,
                json,
            }
        }
        _ => return -2,
    };
    plugin.event(&mut game, event);
    0
}
