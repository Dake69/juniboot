use std::ffi::c_void;
use std::fmt;

use crate::{Game, Player};

/// The line where a path crosses the boundary of an outdoor map.
#[derive(Debug, Clone, Copy)]
pub struct SeamEndpoint<'a> {
    pub map: &'a str,
    /// Boundary coordinate in tiles along the direction of travel.
    pub edge: u16,
    /// Center of the path in tiles along the perpendicular axis.
    pub anchor: u16,
}

/// Direction when walking out of the first map in a seam.
#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub enum SeamDirection {
    North = 0,
    East = 1,
    South = 2,
    West = 3,
}

/// A bidirectional connection between existing outdoor map exits.
#[derive(Debug, Clone, Copy)]
pub struct WorldSeam<'a> {
    pub from: SeamEndpoint<'a>,
    pub direction: SeamDirection,
    pub to: SeamEndpoint<'a>,
    /// Maximum distance from the anchor for a qualifying exit tile.
    pub radius: u8,
}

/// The selected frame cap and the last measured render and simulation rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameRate {
    pub target: u16,
    pub draws: u16,
    pub updates: u16,
}

/// An error returned by the host. Missing data is reported separately.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HostError {
    InvalidArgument,
    Unavailable,
    Failed,
    InvalidResponse,
}

impl fmt::Display for HostError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::InvalidArgument => "invalid argument for Juniboot",
            Self::Unavailable => "Juniboot operation is unavailable in this callback",
            Self::Failed => "Juniboot operation failed (see the game log)",
            Self::InvalidResponse => "invalid response from Juniboot",
        })
    }
}
impl std::error::Error for HostError {}

/// World and screen flags for the current callback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Context {
    pub screen_id: i32,
    pub world_ready: bool,
    pub player_free: bool,
    pub host: bool,
    pub multiplayer: bool,
    pub split_screen: bool,
}

/// A successfully loaded data-only package that targets this native mod.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentPack {
    pub id: String,
    pub version: String,
}

/// Stardew's real perfection progress, returned in basis points (0 to 10,000).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Perfection {
    pub total: u16,
    pub before_waivers: u16,
    pub waivers: u16,
    pub shipped: u16,
    pub obelisks: u16,
    pub gold_clock: u16,
    pub monster_slayer: u16,
    pub friendship: u16,
    pub skills: u16,
    pub stardrops: u16,
    pub cooking: u16,
    pub crafting: u16,
    pub fish: u16,
    pub walnuts: u16,
    pub achieved: bool,
}

/// A row in a Juniboot Control window.
#[derive(Clone, Copy, Debug)]
pub enum MenuItem<'a> {
    Text(&'a str),
    Button { action: &'a str, label: &'a str },
}

/// A screen snapshot and optional player state captured in one host call.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub context: Context,
    pub player: Option<Player>,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct RawFrame {
    screen_id: i32,
    flags: u32,
    player: Player,
}

impl Game<'_> {
    /// Capture the current screen and player without text encoding or heap allocation.
    pub fn snapshot(&self) -> Result<Frame, HostError> {
        let mut frame = RawFrame::default();
        if unsafe { (self.host.snapshot)(self.host.context, &mut frame) } != 1 {
            return Err(HostError::Unavailable);
        }
        let world_ready = frame.flags & 1 != 0;
        Ok(Frame {
            context: Context {
                screen_id: frame.screen_id,
                world_ready,
                player_free: frame.flags & 2 != 0,
                host: frame.flags & 4 != 0,
                multiplayer: frame.flags & 8 != 0,
                split_screen: frame.flags & 16 != 0,
            },
            player: world_ready.then_some(frame.player),
        })
    }

    /// World and screen flags for the current callback.
    pub fn context(&self) -> Result<Context, HostError> {
        Ok(self.snapshot()?.context)
    }

    /// The local player's current location, using Stardew's unique location name.
    pub fn location(&self) -> Result<Option<String>, HostError> {
        self.text(2, &[])
    }

    /// The active farm season (spring, summer, fall, or winter).
    pub fn season(&self) -> Result<Option<String>, HostError> {
        self.text(25, &[])
    }

    /// Warp the local player to a named location and tile.
    pub fn warp(&mut self, location: &str, x: i32, y: i32) -> Result<(), HostError> {
        self.action(3, &[location, &x.to_string(), &y.to_string()])
    }

    /// Read a binary file of at most 1 MiB from this mod's packaged assets folder.
    pub fn asset_bytes(&self, relative: &str) -> Result<Option<Vec<u8>>, HostError> {
        self.query(23, &[relative])
    }

    /// Read a UTF-8 file inside this mod's packaged assets folder.
    pub fn asset_text(&self, relative: &str) -> Result<Option<String>, HostError> {
        self.text(4, &[relative])
    }

    /// Read this profile's config, falling back to the packaged assets/config.json.
    pub fn read_config(&self) -> Result<Option<String>, HostError> {
        self.text(5, &[])
    }

    /// Persist a JSON object in this mod's profile-specific config.
    pub fn write_config(&mut self, json: &str) -> Result<(), HostError> {
        self.action(6, &[json])
    }

    /// Read a value saved by the mod's former SMAPI implementation.
    /// Copy the result into this mod's own save data after validating it.
    pub fn read_smapi_save(
        &self,
        old_mod_id: &str,
        key: &str,
    ) -> Result<Option<String>, HostError> {
        self.text(30, &[old_mod_id, key])
    }

    /// Owned data packs. Call from GameReady or later, after dependencies initialize.
    pub fn content_packs(&self) -> Result<Vec<ContentPack>, HostError> {
        let data = self.text(26, &[])?.ok_or(HostError::InvalidResponse)?;
        if data.is_empty() {
            return Ok(Vec::new());
        }
        let mut fields = data.split('\0');
        let mut packs = Vec::new();
        while let Some(id) = fields.next() {
            let version = fields.next().ok_or(HostError::InvalidResponse)?;
            packs.push(ContentPack {
                id: id.to_owned(),
                version: version.to_owned(),
            });
        }
        Ok(packs)
    }

    /// Read a file from an owned data pack. Paths are relative to its assets folder.
    pub fn pack_bytes(&self, id: &str, path: &str) -> Result<Option<Vec<u8>>, HostError> {
        self.query(27, &[id, path])
    }

    /// Read a setting shared by all farms in the current Juniboot profile.
    pub fn read_global(&self, key: &str) -> Result<Option<String>, HostError> {
        self.text(7, &[key])
    }

    /// Store UTF-8 profile data. Pass None to delete the key.
    pub fn write_global(&mut self, key: &str, value: Option<&str>) -> Result<(), HostError> {
        match value {
            Some(value) => self.action(8, &[key, value]),
            None => self.action(8, &[key]),
        }
    }

    /// Read a key from assets/i18n for the active locale, falling back to default.json.
    pub fn translate(&self, key: &str) -> Result<Option<String>, HostError> {
        self.text(9, &[key])
    }

    /// Check if the given package initialized successfully in the same game.
    pub fn is_loaded(&self, id: &str) -> Result<bool, HostError> {
        Ok(self.query(10, &[id])?.is_some())
    }

    /// Invalidate a game asset. Stardew reloads it when next requested.
    pub fn invalidate_asset(&mut self, name: &str) -> Result<bool, HostError> {
        Ok(self.query(11, &[name])?.is_some())
    }

    /// Register changes to a string dictionary such as Data/Mail during initialize.
    /// Later operations with the same priority run in mod load order.
    /// Use None to remove the entry.
    pub fn edit_string_asset(
        &mut self,
        name: &str,
        key: &str,
        value: Option<&str>,
        priority: i32,
    ) -> Result<(), HostError> {
        let priority = priority.to_string();
        match value {
            Some(value) => self.action(12, &[name, key, &priority, value]),
            None => self.action(12, &[name, key, &priority]),
        }
    }

    /// Read a string from a loaded string dictionary asset such as Data/Mail.
    pub fn asset_string(&self, name: &str, key: &str) -> Result<Option<String>, HostError> {
        self.text(13, &[name, key])
    }

    /// Register a named game texture replacement from a PNG in assets during initialize.
    pub fn replace_texture(
        &mut self,
        name: &str,
        path: &str,
        priority: i32,
    ) -> Result<(), HostError> {
        self.action(14, &[name, path, &priority.to_string()])
    }

    /// Register a named map replacement from a packaged TMX or tBIN during initialize.
    pub fn replace_map(&mut self, name: &str, path: &str, priority: i32) -> Result<(), HostError> {
        self.action(19, &[name, path, &priority.to_string()])
    }

    /// Send JSON to the same mod on other Juniboot peers. Pass None to broadcast.
    /// Both sides subscribe to listen::NETWORK_MESSAGE.
    pub fn send_multiplayer(
        &mut self,
        topic: &str,
        json: &str,
        player: Option<i64>,
    ) -> Result<(), HostError> {
        let target = player.map(|id| id.to_string()).unwrap_or_default();
        self.action(20, &[topic, json, &target])
    }

    /// Return the IDs of all online farmers, including the local farmer.
    pub fn online_players(&self) -> Result<Vec<i64>, HostError> {
        let Some(data) = self.query(21, &[])? else {
            return Ok(Vec::new());
        };
        let chunks = data.chunks_exact(8);
        if !chunks.remainder().is_empty() {
            return Err(HostError::InvalidResponse);
        }
        Ok(chunks
            .map(|chunk| i64::from_le_bytes(chunk.try_into().unwrap()))
            .collect())
    }

    /// Replace or remove a typed record in a supported game-data dictionary during initialize.
    /// See the SDK guide for supported names and Stardew's JSON record shape.
    pub fn edit_record(
        &mut self,
        asset: &str,
        key: &str,
        json: Option<&str>,
        priority: i32,
    ) -> Result<(), HostError> {
        let priority = priority.to_string();
        match json {
            Some(data) => self.action(24, &[asset, key, &priority, data]),
            None => self.action(24, &[asset, key, &priority]),
        }
    }

    /// Check if a game button is physically held, using the name from ButtonPressed.
    pub fn button_down(&self, button: &str) -> Result<bool, HostError> {
        Ok(self.query(15, &[button])?.is_some())
    }

    /// Suppress a button for the current frame. Use from a button or tick callback.
    pub fn suppress_button(&mut self, button: &str) -> Result<(), HostError> {
        self.action(16, &[button])
    }

    /// Draw small white text during RenderedWorld or RenderedMenu.
    pub fn draw_text(&mut self, x: i32, y: i32, text: &str) -> Result<(), HostError> {
        self.action(17, &[&x.to_string(), &y.to_string(), text])
    }

    /// Register a game-themed window in this mod's F8 page during initialize.
    /// Button clicks produce Event::MenuAction.
    pub fn register_menu(
        &mut self,
        id: &str,
        title: &str,
        subtitle: Option<&str>,
        items: &[MenuItem<'_>],
    ) -> Result<(), HostError> {
        if items.len() > 32 {
            return Err(HostError::InvalidArgument);
        }
        let mut fields = Vec::with_capacity(3 + 3 * items.len());
        fields.extend([id, title, subtitle.unwrap_or_default()]);
        for item in items {
            match item {
                MenuItem::Text(label) => fields.extend(["text", "", label]),
                MenuItem::Button { action, label } => fields.extend(["button", action, label]),
            }
        }
        self.action(28, &fields)
    }

    /// Show a menu registered by this mod when Stardew accepts a new window.
    pub fn open_menu(&mut self, id: &str) -> Result<(), HostError> {
        self.action(29, &[id])
    }

    /// Send a deferred UTF-8 message to a native mod in the same game process.
    /// The recipient must subscribe to listen::MOD_MESSAGE.
    pub fn send_message(
        &mut self,
        recipient: &str,
        topic: &str,
        text: &str,
    ) -> Result<(), HostError> {
        self.action(18, &[recipient, topic, text])
    }

    /// Reads the same progress used by Qi's tracker, including current waivers.
    /// Call on load, on demand, or when the game's clock changes.
    pub fn perfection(&self) -> Result<Option<Perfection>, HostError> {
        let Some(data) = self.query(31, &[])? else {
            return Ok(None);
        };
        let mut words = data.chunks_exact(2);
        if words.len() != 15 || !words.remainder().is_empty() {
            return Err(HostError::InvalidResponse);
        }
        let mut next = || {
            let pair = words.next().unwrap();
            u16::from_le_bytes([pair[0], pair[1]])
        };
        Ok(Some(Perfection {
            total: next(),
            before_waivers: next(),
            waivers: next(),
            shipped: next(),
            obelisks: next(),
            gold_clock: next(),
            monster_slayer: next(),
            friendship: next(),
            skills: next(),
            stardrops: next(),
            cooking: next(),
            crafting: next(),
            fish: next(),
            walnuts: next(),
            achieved: next() == 1,
        }))
    }

    /// Set a cached meter in the native game HUD for the current screen.
    /// The host draws it until it is replaced or cleared. Progress uses basis points.
    pub fn set_hud_meter(&mut self, meter: Option<(u16, &str)>) -> Result<(), HostError> {
        match meter {
            Some((value, label)) if value <= 10_000 && !label.is_empty() => {
                self.action(32, &[&value.to_string(), label])
            }
            None => self.action(32, &[]),
            _ => Err(HostError::InvalidArgument),
        }
    }

    /// Enable or disable continuous days in single-player. A request to turn
    /// the feature off after 2 AM takes effect at the next dawn.
    pub fn continuous_days(&mut self, enabled: bool) -> Result<(), HostError> {
        self.action(33, &[if enabled { "1" } else { "0" }])
    }

    /// Replace the single-player outdoor seams. An empty slice disables them.
    pub fn seamless_world(&mut self, seams: &[WorldSeam<'_>]) -> Result<(), HostError> {
        use std::fmt::Write as _;
        if seams.is_empty() {
            return self.action(34, &[]);
        }
        let mut json = String::from("[");
        for (index, seam) in seams.iter().enumerate() {
            if [seam.from.map, seam.to.map].iter().any(|name| {
                name.is_empty()
                    || !name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
            }) {
                return Err(HostError::InvalidArgument);
            }
            if index != 0 {
                json.push(',');
            }
            write!(
                json,
                r#"{{"From":"{}","Direction":{},"FromEdge":{},"FromAnchor":{},"To":"{}","ToEdge":{},"ToAnchor":{},"Radius":{}}}"#,
                seam.from.map, seam.direction as u8, seam.from.edge, seam.from.anchor,
                seam.to.map, seam.to.edge, seam.to.anchor, seam.radius
            )
            .expect("writing to a String");
        }
        json.push(']');
        self.action(34, &[&json])
    }

    /// Enable 120 FPS rendering with Stardew's normal simulation step.
    pub fn high_refresh(&mut self, enabled: bool) -> Result<(), HostError> {
        self.action(35, &[if enabled { "1" } else { "0" }])
    }

    /// Read the target and the latest measured draw and simulation rates.
    pub fn frame_rate(&self) -> Result<FrameRate, HostError> {
        let reply = self.text(35, &[])?.ok_or(HostError::Unavailable)?;
        let mut fields = reply.split('\0');
        let mut next = || {
            fields
                .next()
                .and_then(|value| value.parse().ok())
                .ok_or(HostError::InvalidResponse)
        };
        Ok(FrameRate {
            target: next()?,
            draws: next()?,
            updates: next()?,
        })
    }

    fn text(&self, operation: u32, parts: &[&str]) -> Result<Option<String>, HostError> {
        self.query(operation, parts)?
            .map(|data| String::from_utf8(data).map_err(|_| HostError::InvalidResponse))
            .transpose()
    }

    fn action(&self, operation: u32, parts: &[&str]) -> Result<(), HostError> {
        self.query(operation, parts)?
            .ok_or(HostError::Unavailable)?;
        Ok(())
    }

    fn query(&self, operation: u32, parts: &[&str]) -> Result<Option<Vec<u8>>, HostError> {
        if parts.iter().any(|part| part.contains('\0')) {
            return Err(HostError::InvalidArgument);
        }
        let joined;
        let input = match parts {
            [] => "",
            [only] => only,
            _ => {
                joined = parts.join("\0");
                &joined
            }
        };
        if input.len() > LIMIT {
            return Err(HostError::InvalidArgument);
        }
        let mut output = Vec::new();
        let status = unsafe {
            (self.host.service)(
                self.host.context,
                operation,
                input.as_ptr(),
                input.len(),
                collect,
                (&mut output as *mut Vec<u8>).cast(),
            )
        };
        match status {
            1 => Ok(Some(output)),
            0 => Ok(None),
            -1 => Err(HostError::InvalidArgument),
            -2 => Err(HostError::Unavailable),
            -3 => Err(HostError::Failed),
            _ => Err(HostError::InvalidResponse),
        }
    }
}

const LIMIT: usize = 1024 * 1024;

pub(crate) type Output = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32;

unsafe extern "C" fn collect(out: *mut c_void, data: *const u8, length: usize) -> i32 {
    if length == 0 {
        return 1;
    }
    if data.is_null() || out.is_null() || length > LIMIT {
        return 0;
    }
    let output = unsafe { &mut *out.cast::<Vec<u8>>() };
    if output.try_reserve_exact(length).is_err() {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data, length) };
    output.extend_from_slice(bytes);
    1
}
