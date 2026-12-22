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
    pub click: Option<[f32; 2]>,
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

    pub fn input(&mut self) -> Input {
        let mut input = Input::default();
        unsafe {
            let mut event = SDL_Event::default();
            while SDL_PollEvent(&mut event) {
                match SDL_EventType(event.r#type) {
                    SDL_EVENT_QUIT => input.quit = true,
                    SDL_EVENT_MOUSE_WHEEL => input.wheel += event.wheel.y,
                    SDL_EVENT_MOUSE_MOTION if (event.motion.state & (SDL_BUTTON_MMASK | SDL_BUTTON_RMASK)).0 != 0 => {
                        input.drag[0] += event.motion.xrel;
                        input.drag[1] += event.motion.yrel;
                    }
                    SDL_EVENT_MOUSE_BUTTON_DOWN if event.button.button as i32 == SDL_BUTTON_LEFT as i32 => {
                        let (mut w, mut h) = (1, 1);
                        SDL_GetWindowSize(self.raw, &mut w, &mut h);
                        input.click = Some([event.button.x / w.max(1) as f32, event.button.y / h.max(1) as f32]);
                    }
                    SDL_EVENT_KEY_DOWN if !event.key.repeat => match event.key.scancode {
                        SDL_SCANCODE_ESCAPE => input.quit = true,
                        SDL_SCANCODE_F1 => input.stats = true,
                        SDL_SCANCODE_F2 => input.vsync = true,
                        SDL_SCANCODE_F3 => input.benchmark = true,
                        SDL_SCANCODE_1 => input.army = Some(0),
                        SDL_SCANCODE_2 => input.army = Some(1),
                        SDL_SCANCODE_3 => input.army = Some(2),
                        SDL_SCANCODE_4 => input.army = Some(3),
                        SDL_SCANCODE_F11 => input.fullscreen = true,
                        SDL_SCANCODE_F12 => input.screenshot = true,
                        SDL_SCANCODE_HOME => input.reset = true,
                        _ => {}
                    },
                    _ => {}
                }
            }
            let keys = SDL_GetKeyboardState(std::ptr::null_mut());
            let held = |a: SDL_Scancode, b: SDL_Scancode| (*keys.add(a.0 as usize) || *keys.add(b.0 as usize)) as i32 as f32;
            input.pan[0] = held(SDL_SCANCODE_D, SDL_SCANCODE_RIGHT) - held(SDL_SCANCODE_A, SDL_SCANCODE_LEFT);
            input.pan[1] = held(SDL_SCANCODE_W, SDL_SCANCODE_UP) - held(SDL_SCANCODE_S, SDL_SCANCODE_DOWN);
            input.turn = held(SDL_SCANCODE_E, SDL_SCANCODE_E) - held(SDL_SCANCODE_Q, SDL_SCANCODE_Q);
            input.fast = held(SDL_SCANCODE_LSHIFT, SDL_SCANCODE_RSHIFT) > 0.0;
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
