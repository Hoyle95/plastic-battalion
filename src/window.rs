use crate::keys::{Bind, Deed, Keys};
use ash::vk;
use sdl3_sys::everything::*;
use std::ffi::{CStr, c_char};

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
    pub fullscreen: bool,
    pub reset: bool,
    pub benchmark: bool,
    pub army: Option<usize>,
    pub tilt: f32,
    pub mouse: Option<[f32; 2]>,
    pub press: Option<([f32; 2], u8)>,
    pub release: Option<[f32; 2]>,
    pub send: Option<[f32; 2]>,
    pub shift: bool,
    pub everyone: bool,
    pub halt: bool,
    pub hunt: bool,
    pub again: bool,
    pub menu: Option<usize>,
    pub train: bool,
    pub undo: bool,
    pub host: bool,
    pub join: bool,
    pub cancel: bool,
    pub typed: String,
    pub erase: usize,
    pub group: Option<(usize, bool)>,
    pub enter: bool,
    pub keys: bool,
    pub key: Option<Bind>,
    pub plain: bool,
}

impl Input {
    pub fn perform(&mut self, deed: Deed, ctrl: bool) {
        match deed {
            Deed::Up | Deed::Down | Deed::Left | Deed::Right | Deed::TurnLeft | Deed::TurnRight | Deed::TiltUp | Deed::TiltDown => {}
            Deed::Home => self.reset = true,
            Deed::Everyone => self.everyone = true,
            Deed::Halt => self.halt = true,
            Deed::Group(n) => self.group = Some((n, ctrl)),
            Deed::Build(n) => self.menu = Some(n),
            Deed::Train => self.train = true,
            Deed::Undo => self.undo = true,
            Deed::Again => self.again = true,
            Deed::Army(n) => self.army = Some(n),
            Deed::Host => self.host = true,
            Deed::Join => self.join = true,
            Deed::Keys => self.keys = true,
            Deed::Stats => self.stats = true,
            Deed::Vsync => self.vsync = true,
            Deed::Benchmark => self.benchmark = true,
            Deed::Full => self.fullscreen = true,
            Deed::Screenshot => self.screenshot = true,
            Deed::Plain => self.plain = true,
        }
    }
}

pub struct Window {
    raw: *mut SDL_Window,
    full: bool,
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
            let mut flags = SDL_WINDOW_VULKAN | SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY;
            if hidden {
                flags |= SDL_WINDOW_HIDDEN;
            }
            let raw = SDL_CreateWindow(concat!("Plastic Battalion ", env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast(), width, height, flags);
            if raw.is_null() { Err(format!("Vulkan could not be started. Try updating your graphics driver.\n\n{}", error())) } else { Ok(Window { raw, full: false }) }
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
        unsafe { SDL_SetWindowFullscreen(self.raw, self.full) };
    }

    pub fn rest(&self) {
        unsafe { SDL_Delay(30) };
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
                "shift" => return SDL_SetModState(SDL_KMOD_LSHIFT),
                "plain" => return SDL_SetModState(SDL_KMOD_NONE),
                _ => {
                    let (code, held) = match act.split_once('+') {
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

    pub fn input(&mut self, keys: &mut Keys) -> Input {
        let mut input = Input::default();
        unsafe {
            let (mut w, mut h) = (1, 1);
            SDL_GetWindowSize(self.raw, &mut w, &mut h);
            let at = |x: f32, y: f32| [x / w.max(1) as f32, y / h.max(1) as f32];
            let mut event = SDL_Event::default();
            while SDL_PollEvent(&mut event) {
                match SDL_EventType(event.r#type) {
                    SDL_EVENT_QUIT => input.quit = true,
                    SDL_EVENT_MOUSE_WHEEL => input.wheel += event.wheel.y,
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
                        if (held & (SDL_KMOD_ALT | SDL_KMOD_GUI)).0 == 0 {
                            if Bind::usable(code) {
                                input.key = Some(Bind { code, ctrl });
                            }
                            if let Some(deed) = keys.find(code, ctrl) {
                                input.perform(deed, ctrl);
                            }
                        }
                    }
                    _ => {}
                }
            }
            let state = SDL_GetKeyboardState(std::ptr::null_mut());
            input.shift = (SDL_GetModState() & SDL_KMOD_SHIFT).0 != 0;
            input.fast = input.shift;
            input.hunt = (SDL_GetModState() & SDL_KMOD_CTRL).0 != 0;
            let held = |deed| keys.held(deed, input.hunt, |code| *state.add(code.0 as usize));
            input.pan = [held(Deed::Right) - held(Deed::Left), held(Deed::Up) - held(Deed::Down)];
            input.turn = held(Deed::TurnRight) - held(Deed::TurnLeft);
            input.tilt = held(Deed::TiltUp) - held(Deed::TiltDown);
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

pub fn alert(message: &str) {
    let text = std::ffi::CString::new(message).unwrap_or_default();
    unsafe { SDL_ShowSimpleMessageBox(SDL_MESSAGEBOX_ERROR, c"Plastic Battalion".as_ptr(), text.as_ptr(), std::ptr::null_mut()) };
}
