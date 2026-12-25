use crate::keys::{Bind, Deed, Keys};
use ash::vk;
use sdl3_sys::everything::*;
use std::ffi::{CStr, c_char, c_void};
use ui::edit::Stroke;

#[derive(Default)]
pub struct Input {
    pub quit: bool,
    pub drag: [f32; 2],
    pub wheel: f32,
    pub pan: [f32; 2],
    pub turn: f32,
    pub fast: bool,
    pub stats: bool,
    pub vsync: bool,
    pub screenshot: bool,
    pub hide: bool,
    pub fullscreen: bool,
    pub reset: bool,
    pub benchmark: bool,
    pub tilt: f32,
    pub mouse: Option<[f32; 2]>,
    pub press: Option<([f32; 2], u8)>,
    pub release: Option<[f32; 2]>,
    pub send: Option<[f32; 2]>,
    pub shift: bool,
    pub everyone: bool,
    pub halt: bool,
    pub assault: bool,
    pub hunt: bool,
    pub again: bool,
    pub chat: bool,
    pub pause: bool,
    pub menu: Option<usize>,
    pub train: Option<usize>,
    pub mute: bool,
    pub volume: i32,
    pub undo: bool,
    pub upgrade: bool,
    pub rotate: bool,
    pub out: bool,
    pub melt: bool,
    pub duty: Option<usize>,
    pub call: Option<usize>,
    pub cancel: bool,
    pub typed: String,
    pub erase: usize,
    pub group: Option<(usize, bool)>,
    pub enter: bool,
    pub keys: bool,
    pub key: Option<Bind>,
    pub plain: bool,
    pub slide: f32,
    pub strokes: Vec<(Stroke, bool, bool)>,
}

impl Input {
    pub fn perform(&mut self, deed: Deed, ctrl: bool) {
        match deed {
            Deed::Up | Deed::Down | Deed::Left | Deed::Right | Deed::TurnLeft | Deed::TurnRight | Deed::TiltUp | Deed::TiltDown => {}
            Deed::Home => self.reset = true,
            Deed::Everyone => self.everyone = true,
            Deed::Halt => self.halt = true,
            Deed::Assault => self.assault = true,
            Deed::Group(n) => self.group = Some((n, ctrl)),
            Deed::Build(n) => self.menu = Some(n),
            Deed::Train(n) => self.train = Some(n),
            Deed::Mute => self.mute = true,
            Deed::Louder => self.volume += 1,
            Deed::Quieter => self.volume -= 1,
            Deed::Undo => self.undo = true,
            Deed::Upgrade => self.upgrade = true,
            Deed::Rotate => self.rotate = true,
            Deed::Out => self.out = true,
            Deed::Melt => self.melt = true,
            Deed::Duty(n) => self.duty = Some(n),
            Deed::Call(n) => self.call = Some(n),
            Deed::Again => self.again = true,
            Deed::Chat => self.chat = true,
            Deed::Pause => self.pause = true,
            Deed::Keys => self.keys = true,
            Deed::Stats => self.stats = true,
            Deed::Vsync => self.vsync = true,
            Deed::Benchmark => self.benchmark = true,
            Deed::Full => self.fullscreen = true,
            Deed::Screenshot => self.screenshot = true,
            Deed::Hide => self.hide = true,
            Deed::Plain => self.plain = true,
        }
    }
}

pub struct Window {
    raw: *mut SDL_Window,
    full: bool,
    writing: bool,
}

type Meanwhile<'a> = &'a mut dyn FnMut((u32, u32));

unsafe extern "C" fn stir(meanwhile: *mut c_void, event: *mut SDL_Event) -> bool {
    unsafe {
        if SDL_EventType((*event).r#type) == SDL_EVENT_WINDOW_EXPOSED && (*event).window.data1 == 1 {
            let (mut w, mut h) = (0, 0);
            SDL_GetWindowSizeInPixels(SDL_GetWindowFromID((*event).window.windowID), &mut w, &mut h);
            (*meanwhile.cast::<Meanwhile>())((w.max(0) as u32, h.max(0) as u32));
        }
    }
    true
}

fn error() -> String {
    unsafe { CStr::from_ptr(SDL_GetError()) }.to_string_lossy().into_owned()
}

impl Window {
    pub fn new(width: i32, height: i32, hidden: bool) -> Result<Window, String> {
        unsafe {
            if !SDL_Init(SDL_INIT_VIDEO) {
                return Err(error());
            }
            crate::log::note(&screens());
            let mut flags = SDL_WINDOW_VULKAN | SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY;
            if hidden {
                flags |= SDL_WINDOW_HIDDEN;
            }
            let raw = SDL_CreateWindow(concat!("Plastic Battalion ", env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast(), width, height, flags);
            if raw.is_null() { Err(format!("Vulkan could not be started. Try updating your graphics driver.\n\n{}", error())) } else { Ok(Window { raw, full: false, writing: false }) }
        }
    }

    pub fn loader(&self) -> ash::Entry {
        unsafe {
            let get = SDL_Vulkan_GetVkGetInstanceProcAddr();
            ash::Entry::from_static_fn(ash::StaticFn { get_instance_proc_addr: std::mem::transmute::<_, vk::PFN_vkGetInstanceProcAddr>(get) })
        }
    }

    pub fn extensions(&self) -> Vec<*const c_char> {
        unsafe {
            let mut count = 0;
            let list = SDL_Vulkan_GetInstanceExtensions(&mut count);
            if list.is_null() { Vec::new() } else { std::slice::from_raw_parts(list, count as usize).to_vec() }
        }
    }

    pub fn surface(&self, instance: vk::Instance) -> Result<vk::SurfaceKHR, String> {
        unsafe {
            let mut surface = vk::SurfaceKHR::null();
            if SDL_Vulkan_CreateSurface(self.raw, instance, std::ptr::null(), &mut surface) { Ok(surface) } else { Err(error()) }
        }
    }

    pub fn show(&self) {
        unsafe {
            if (SDL_GetWindowFlags(self.raw) & SDL_WINDOW_MINIMIZED).0 != 0 {
                SDL_RestoreWindow(self.raw);
            }
            SDL_RaiseWindow(self.raw);
        }
    }

    pub fn pixels(&self) -> (u32, u32) {
        let (mut w, mut h) = (0, 0);
        unsafe {
            if (SDL_GetWindowFlags(self.raw) & SDL_WINDOW_MINIMIZED).0 != 0 {
                return (0, 0);
            }
            SDL_GetWindowSizeInPixels(self.raw, &mut w, &mut h);
        }
        (w.max(0) as u32, h.max(0) as u32)
    }

    pub fn toggle_fullscreen(&mut self) {
        self.full = !self.full;
        crate::log::note(if self.full { "Full screen" } else { "In a window" });
        unsafe { SDL_SetWindowFullscreen(self.raw, self.full) };
    }

    pub fn rest(&self) {
        unsafe { SDL_Delay(30) };
    }

    pub fn write(&mut self, on: bool) {
        if on != self.writing {
            self.writing = on;
            unsafe { if on { SDL_StartTextInput(self.raw) } else { SDL_StopTextInput(self.raw) } };
        }
    }

    unsafe fn scribe(key: &SDL_KeyboardEvent, strokes: &mut Vec<(Stroke, bool, bool)>) -> bool {
        let shift = (key.r#mod & SDL_KMOD_SHIFT).0 != 0;
        let ctrl = (key.r#mod & SDL_KMOD_CTRL).0 != 0 && (key.r#mod & SDL_KMOD_ALT).0 == 0;
        let stroke = match key.scancode {
            c if (SDL_SCANCODE_F1.0..=SDL_SCANCODE_F12.0).contains(&c.0) => return false,
            SDL_SCANCODE_LEFT => Stroke::Left,
            SDL_SCANCODE_RIGHT => Stroke::Right,
            SDL_SCANCODE_UP => Stroke::Up,
            SDL_SCANCODE_DOWN => Stroke::Down,
            SDL_SCANCODE_HOME => Stroke::Home,
            SDL_SCANCODE_END => Stroke::End,
            SDL_SCANCODE_BACKSPACE => Stroke::Back,
            SDL_SCANCODE_DELETE => Stroke::Delete,
            SDL_SCANCODE_TAB => Stroke::Tab,
            SDL_SCANCODE_RETURN | SDL_SCANCODE_KP_ENTER => Stroke::Enter,
            SDL_SCANCODE_ESCAPE => Stroke::Escape,
            _ if ctrl => match key.key {
                SDLK_A => Stroke::All,
                SDLK_C => Stroke::Copy,
                SDLK_X => Stroke::Cut,
                SDLK_V => unsafe {
                    let text = SDL_GetClipboardText();
                    if !text.is_null() {
                        let words = CStr::from_ptr(text).to_string_lossy();
                        strokes.extend(words.trim_end().chars().take(400).map(|c| (Stroke::Type(if c.is_whitespace() { ' ' } else { c }), false, false)));
                        SDL_free(text.cast());
                    }
                    return true;
                },
                _ => return true,
            },
            _ => return true,
        };
        strokes.push((stroke, shift, ctrl));
        true
    }

    unsafe fn typing(key: &SDL_KeyboardEvent, typed: &mut String) {
        if key.scancode == SDL_SCANCODE_V && (key.r#mod & SDL_KMOD_CTRL).0 != 0 {
            unsafe {
                let text = SDL_GetClipboardText();
                if !text.is_null() {
                    typed.extend(CStr::from_ptr(text).to_string_lossy().chars().take(60).filter(|c| c.is_ascii_graphic()));
                    SDL_free(text.cast());
                }
            }
            return;
        }
        let pad = [
            SDL_SCANCODE_KP_0, SDL_SCANCODE_KP_1, SDL_SCANCODE_KP_2, SDL_SCANCODE_KP_3, SDL_SCANCODE_KP_4,
            SDL_SCANCODE_KP_5, SDL_SCANCODE_KP_6, SDL_SCANCODE_KP_7, SDL_SCANCODE_KP_8, SDL_SCANCODE_KP_9,
        ];
        if let Some(n) = pad.iter().position(|p| *p == key.scancode) {
            typed.push((b'0' + n as u8) as char);
        } else if key.scancode == SDL_SCANCODE_KP_PERIOD {
            typed.push('.');
        } else if let Some(c) = char::from_u32(key.key.0).filter(|c| c.is_ascii_digit() || *c == '.') {
            typed.push(c);
        }
    }

    pub fn pretend(&self, act: &str, x: f32, y: f32) {
        unsafe {
            let (mut w, mut h) = (1, 1);
            SDL_GetWindowSize(self.raw, &mut w, &mut h);
            let (x, y) = (x * w as f32, y * h as f32);
            let mut event = SDL_Event::default();
            let mut button = |kind: SDL_EventType, which: i32, clicks: u8| {
                event.button.r#type = kind;
                event.button.button = which as u8;
                event.button.clicks = clicks;
                event.button.x = x;
                event.button.y = y;
            };
            match act {
                "press" => button(SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_BUTTON_LEFT as i32, 1),
                "double" => button(SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_BUTTON_LEFT as i32, 2),
                "release" => button(SDL_EVENT_MOUSE_BUTTON_UP, SDL_BUTTON_LEFT as i32, 1),
                "send" => button(SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_BUTTON_RIGHT as i32, 1),
                "move" => {
                    event.motion.r#type = SDL_EVENT_MOUSE_MOTION;
                    event.motion.x = x;
                    event.motion.y = y;
                }
                "wheel-up" | "wheel-down" => {
                    event.wheel.r#type = SDL_EVENT_MOUSE_WHEEL;
                    event.wheel.y = if act == "wheel-up" { 1.0 } else { -1.0 };
                }
                _ if act.starts_with("type:") => {
                    event.text.r#type = SDL_EVENT_TEXT_INPUT;
                    event.text.text = std::ffi::CString::new(act[5..].replace('_', " ")).unwrap_or_default().into_raw();
                }
                "shift" => return SDL_SetModState(SDL_KMOD_LSHIFT),
                "plain" => return SDL_SetModState(SDL_KMOD_NONE),
                _ => {
                    let (code, held) = match act.split_once('+') {
                        Some(("Shift", key)) => (key, SDL_KMOD_LSHIFT),
                        Some(("Alt", key)) => (key, SDL_KMOD_LALT),
                        Some((_, key)) => (key, SDL_KMOD_LCTRL),
                        None => (act, SDL_KMOD_NONE),
                    };
                    let name = std::ffi::CString::new(code).unwrap_or_default();
                    event.key.r#type = SDL_EVENT_KEY_DOWN;
                    event.key.scancode = SDL_GetScancodeFromName(name.as_ptr());
                    event.key.key = SDL_GetKeyFromScancode(event.key.scancode, SDL_KMOD_NONE, false);
                    event.key.r#mod = held;
                }
            }
            SDL_PushEvent(&mut event);
        }
    }

    pub fn input(&mut self, keys: &mut Keys, mut meanwhile: Meanwhile) -> Input {
        let mut input = Input::default();
        unsafe {
            let beside = (&raw mut meanwhile).cast::<c_void>();
            SDL_AddEventWatch(Some(stir), beside);
            let (mut w, mut h) = (1, 1);
            SDL_GetWindowSize(self.raw, &mut w, &mut h);
            let at = |x: f32, y: f32| [x / w.max(1) as f32, y / h.max(1) as f32];
            let mut event = SDL_Event::default();
            while SDL_PollEvent(&mut event) {
                match SDL_EventType(event.r#type) {
                    SDL_EVENT_QUIT => input.quit = true,
                    SDL_EVENT_MOUSE_WHEEL => {
                        input.wheel += event.wheel.y;
                        input.slide += event.wheel.x;
                    }
                    SDL_EVENT_TEXT_INPUT if self.writing && !event.text.text.is_null() => {
                        let words = CStr::from_ptr(event.text.text).to_string_lossy();
                        input.strokes.extend(words.chars().map(|c| (Stroke::Type(c), false, false)));
                    }
                    SDL_EVENT_KEY_DOWN if self.writing && Self::scribe(&event.key, &mut input.strokes) => {}
                    SDL_EVENT_MOUSE_MOTION => {
                        input.mouse = Some(at(event.motion.x, event.motion.y));
                        if (event.motion.state & SDL_BUTTON_MMASK).0 != 0 {
                            input.drag[0] += event.motion.xrel;
                            input.drag[1] += event.motion.yrel;
                        }
                    }
                    SDL_EVENT_MOUSE_BUTTON_DOWN => {
                        let place = at(event.button.x, event.button.y);
                        match event.button.button as i32 {
                            b if b == SDL_BUTTON_LEFT as i32 => input.press = Some((place, event.button.clicks)),
                            b if b == SDL_BUTTON_RIGHT as i32 => input.send = Some(place),
                            _ => {}
                        }
                    }
                    SDL_EVENT_MOUSE_BUTTON_UP if event.button.button as i32 == SDL_BUTTON_LEFT as i32 => {
                        input.release = Some(at(event.button.x, event.button.y));
                    }
                    SDL_EVENT_KEYMAP_CHANGED => keys.refresh(),
                    SDL_EVENT_KEY_DOWN if event.key.scancode == SDL_SCANCODE_BACKSPACE => input.erase += 1,
                    SDL_EVENT_KEY_DOWN if !event.key.repeat => {
                        Self::typing(&event.key, &mut input.typed);
                        let (code, held) = (event.key.scancode, event.key.r#mod);
                        let ctrl = (held & SDL_KMOD_CTRL).0 != 0;
                        input.cancel |= code == SDL_SCANCODE_ESCAPE;
                        input.enter |= code == SDL_SCANCODE_RETURN || code == SDL_SCANCODE_KP_ENTER;
                        let alt = (held & SDL_KMOD_ALT).0 != 0;
                        let taken = alt && (ctrl || code == SDL_SCANCODE_F4 || code == SDL_SCANCODE_TAB || code == SDL_SCANCODE_SPACE);
                        if (held & SDL_KMOD_GUI).0 == 0 && !taken {
                            if Bind::usable(code) {
                                input.key = Some(Bind { code, ctrl, alt });
                            }
                            input.rotate |= keys.rotates(code, ctrl, alt);
                            if let Some(deed) = keys.find(code, ctrl, alt) {
                                input.perform(deed, ctrl);
                            }
                        }
                    }
                    _ => {}
                }
            }
            SDL_RemoveEventWatch(Some(stir), beside);
            let state = SDL_GetKeyboardState(std::ptr::null_mut());
            input.shift = (SDL_GetModState() & SDL_KMOD_SHIFT).0 != 0;
            input.fast = input.shift;
            input.hunt = (SDL_GetModState() & SDL_KMOD_CTRL).0 != 0;
            let held = |deed| keys.held(deed, input.hunt, |code| *state.add(code.0 as usize));
            input.pan = [held(Deed::Right) - held(Deed::Left), held(Deed::Up) - held(Deed::Down)];
            input.turn = held(Deed::TurnRight) - held(Deed::TurnLeft);
            input.tilt = held(Deed::TiltUp) - held(Deed::TiltDown);
            if self.writing {
                (input.pan, input.turn, input.tilt) = ([0.0; 2], 0.0, 0.0);
            }
        }
        input
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            SDL_DestroyWindow(self.raw);
            SDL_Quit();
        }
    }
}

pub fn date() -> (String, String) {
    let mut now = SDL_DateTime::default();
    unsafe {
        let mut ticks = 0;
        SDL_GetCurrentTime(&mut ticks);
        SDL_TimeToDateTime(ticks, &mut now, true);
    }
    let away = now.utc_offset.abs() / 60;
    let zone = format!("UTC{}{}:{:02}", if now.utc_offset < 0 { '-' } else { '+' }, away / 60, away % 60);
    (format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", now.year, now.month, now.day, now.hour, now.minute, now.second), zone)
}

pub fn machine() -> String {
    let (memory, mut percent) = (unsafe { SDL_GetSystemRAM() }, 0);
    let power = match unsafe { SDL_GetPowerInfo(std::ptr::null_mut(), &mut percent) } {
        SDL_POWERSTATE_ON_BATTERY => format!("on battery, {percent}%"),
        SDL_POWERSTATE_NO_BATTERY => "no battery".into(),
        SDL_POWERSTATE_CHARGING | SDL_POWERSTATE_CHARGED => "plugged in".into(),
        _ => "power unknown".into(),
    };
    format!("{memory} MB memory, {power}")
}

fn screens() -> String {
    let mut text = String::new();
    unsafe {
        let driver = SDL_GetCurrentVideoDriver();
        if !driver.is_null() {
            text += &format!("Screens through {}", CStr::from_ptr(driver).to_string_lossy());
        }
        let mut count = 0;
        let screens = SDL_GetDisplays(&mut count);
        for n in 0..if screens.is_null() { 0 } else { count } {
            let id = *screens.add(n as usize);
            if let Some(mode) = SDL_GetCurrentDisplayMode(id).as_ref() {
                text += &format!(", {}x{} at {:.0} Hz scaled {:.0}%", mode.w, mode.h, mode.refresh_rate, SDL_GetDisplayContentScale(id) * 100.0);
            }
        }
        SDL_free(screens.cast());
    }
    text
}

pub fn picture() -> Result<std::path::PathBuf, String> {
    let folder = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("screenshots");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let name = date().0;
    let paths = (1..100).map(|n| folder.join(if n == 1 { format!("{name}.png") } else { format!("{name} {n}.png") }));
    paths.into_iter().find(|p| !p.exists()).ok_or_else(|| "too many at once".into())
}

pub fn copy(text: &str) {
    let text = std::ffi::CString::new(text).unwrap_or_default();
    unsafe { SDL_SetClipboardText(text.as_ptr()) };
}

pub fn alert(message: &str) {
    let text = std::ffi::CString::new(message).unwrap_or_default();
    unsafe { SDL_ShowSimpleMessageBox(SDL_MESSAGEBOX_ERROR, c"Plastic Battalion".as_ptr(), text.as_ptr(), std::ptr::null_mut()) };
}
