#![no_std]
extern crate alloc;

// Each entry adapts the SDK signature to the existing ARM calling convention.
macro_rules! methods {
    ($($function:path),* $(,)?) => {
        &[$(|core, ctx| {
            alloc::boxed::Box::pin(async move {
                use wie_core_arm::{EmulatedFunction, ResultWriter};

                let (_, lr) = core.read_pc_lr()?;
                EmulatedFunction::call(&$function, core, ctx).await?.write(core, lr)
            })
        }),*]
    };
}

macro_rules! stub {
    ($function:ident, $name:expr, $args:tt) => { stub!($function, $name, $args, (), ()); };
    ($function:ident, $name:expr, $args:tt, $result:expr) => { stub!($function, $name, $args, u32, $result); };
    ($function:ident, $name:expr, ($($arg:ident),*), $ty:ty, $result:expr) => {
        #[allow(clippy::too_many_arguments)]
        async fn $function(_: &mut wie_core_arm::ArmCore, _: &mut crate::Context, $($arg: u32),*) -> wie_util::Result<$ty> {
            tracing::warn!("stub {}({:x?})", $name, &[$($arg),*] as &[u32]);
            Ok($result)
        }
    };
}

mod archive;
mod billing;
mod bitmap;
mod database;
mod db_mgr;
mod db_record;
mod display;
mod file;
mod file_mgr;
mod graphics;
mod heap;
mod helpers;
mod image;
mod ktf_system;
mod media;
mod mem_astream;
mod net_mgr;
mod sdk;
mod shell;
mod socket;
mod sound;
mod sound_player;
mod tapi;
mod text_ctl;
mod web_util;

use alloc::{boxed::Box, collections::BTreeMap, format, string::String, vec::Vec};
use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable};
use futures::future::{BoxFuture, select};
use wie_backend::{DEFAULT_PHONE_NUMBER, DefaultTaskRunner, Emulator, Event, KeyCode, NextTick, Options, Platform, StateDump, System};
use wie_core_arm::{Allocator, ArmCore, DoNothing, HEAP_BASE, SvcId};
use wie_util::{Result, WieError, read_generic, write_generic, write_null_terminated_string_bytes};

use archive::BrewArchive;
use sdk::*;
use shell::Shell;

// The base address modules are linked for. References that the module does not relocate itself stay valid there.
const IMAGE_BASE: u32 = 0x8000;
const HELPERS: u32 = 1;
const SHELL: u32 = 2;
const DISPLAY: u32 = 3;
const HEAP: u32 = 4;
const SOUND: u32 = 5;
const PLAYER: u32 = 6;
const FILEMGR: u32 = 7;
const FILE: u32 = 8;
const IMAGE: u32 = 9;
const NET: u32 = 10;
const SOCKET: u32 = 11;
const BILL: u32 = 12;
const KTF_SYSTEM: u32 = 13;
const GRAPHICS: u32 = 14;
const TEXT: u32 = 15;
const TAPI: u32 = 16;
const BITMAP: u32 = 17;
const MEMASTREAM: u32 = 18;
const DBMGR: u32 = 19;
const DATABASE: u32 = 20;
const DBRECORD: u32 = 21;
const WEBUTIL: u32 = 22;
const MEDIA: u32 = 23;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct ModulePrefix {
    version: u32,
    helpers: u32,
}

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct AppStart {
    error: i32,
    class_id: u32,
    display: u32,
    rect: [i16; 4],
}

pub struct BrewEmulator {
    core: ArmCore,
    system: System,
}

#[derive(Clone)]
struct Context {
    system: System,
    shell: u32,
}

type Method = for<'a> fn(&'a mut ArmCore, &'a mut Context) -> BoxFuture<'a, Result<()>>;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Object {
    vt: u32,
    refs: u32,
}

impl Object {
    fn retain(core: &mut ArmCore, ptr: u32) -> Result<u32> {
        let mut object: Self = read_generic(core, ptr)?;
        object.refs += 1;
        write_generic(core, ptr, object)?;
        Ok(object.refs)
    }

    fn release(core: &mut ArmCore, ptr: u32) -> Result<u32> {
        let mut object: Self = read_generic(core, ptr)?;
        object.refs -= 1;
        write_generic(core, ptr, object)?;
        Ok(object.refs)
    }
}

fn allocate<T: Pod>(core: &mut ArmCore, record: T) -> Result<u32> {
    let ptr = Allocator::alloc(core, size_of::<T>() as u32)?;
    write_generic(core, ptr, record)?;
    Ok(ptr)
}

async fn dispatch(core: &mut ArmCore, (ctx, methods): &mut (Context, &'static [Method]), id: SvcId) -> Result<DoNothing> {
    let method = methods
        .get(id.0 as usize)
        .ok_or_else(|| WieError::FatalError(format!("Invalid BREW method slot {}", id.0)))?;
    method(core, ctx).await?;
    Ok(DoNothing)
}

fn table(core: &mut ArmCore, category: u32, methods: &'static [Method], ctx: &Context) -> Result<u32> {
    core.register_svc_handler(category, dispatch, &(ctx.clone(), methods))?;
    let ptr = Allocator::alloc(core, methods.len() as u32 * size_of::<u32>() as u32)?;
    for slot in 0..methods.len() as u32 {
        let thunk = core.make_svc_stub(category, slot)?;
        write_generic(core, ptr + slot * size_of::<u32>() as u32, thunk)?;
    }
    Ok(ptr)
}

impl BrewEmulator {
    fn new(platform: Box<dyn Platform>, archive: BrewArchive, additional_archives: Vec<BTreeMap<String, Vec<u8>>>, options: Options) -> Result<Self> {
        if archive.module.is_empty() || archive.module.len() > (HEAP_BASE - IMAGE_BASE) as usize {
            return Err(WieError::FatalError("Invalid BREW module size".into()));
        }
        let (width, height) = options.screen_size.unwrap_or((176, 220));
        platform.screen().resize(width, height)?;
        let system = System::new(platform, &archive.pid, &archive.aid, DefaultTaskRunner);
        let mut state = Shell::zeroed();
        let phone = options.phone_number.as_deref().unwrap_or(DEFAULT_PHONE_NUMBER).as_bytes();
        let count = phone.len().min(state.phone.len() - 1);
        state.phone[..count].copy_from_slice(&phone[..count]);
        state.class_id = archive.class_id;
        state.boot_ms = system.platform().now().raw();
        state.random_state = 1;
        // Handsets load the module into the heap, so it counts as memory in use.
        state.allocated_bytes = archive.module.len() as u32;
        let mut core = ArmCore::new(options)?;
        Allocator::init(&mut core)?;
        for (name, data) in archive.files.into_iter().chain(additional_archives.into_iter().flatten()) {
            system.filesystem().add_virtual(&name.to_ascii_lowercase(), data);
        }
        state.info = archive.info;
        state.info.mif_pointer = Allocator::alloc(&mut core, (archive.mif_name.len() + 1) as u32)?;
        write_null_terminated_string_bytes(&mut core, state.info.mif_pointer, archive.mif_name.as_bytes())?;
        let shell = Allocator::alloc(&mut core, size_of::<Shell>() as u32)?;
        let ctx = Context {
            system: system.clone(),
            shell,
        };
        for (category, methods) in [
            (HELPERS, helpers::METHODS),
            (SHELL, shell::METHODS),
            (DISPLAY, display::METHODS),
            (HEAP, heap::METHODS),
            (SOUND, sound::METHODS),
            (PLAYER, sound_player::METHODS),
            (FILEMGR, file_mgr::METHODS),
            (FILE, file::METHODS),
            (IMAGE, image::METHODS),
            (NET, net_mgr::METHODS),
            (SOCKET, socket::METHODS),
            (BILL, billing::METHODS),
            (KTF_SYSTEM, ktf_system::METHODS),
            (GRAPHICS, graphics::METHODS),
            (TEXT, text_ctl::METHODS),
            (TAPI, tapi::METHODS),
            (BITMAP, bitmap::METHODS),
            (MEMASTREAM, mem_astream::METHODS),
            (DBMGR, db_mgr::METHODS),
            (DATABASE, database::METHODS),
            (DBRECORD, db_record::METHODS),
            (WEBUTIL, web_util::METHODS),
            (MEDIA, media::METHODS),
        ] {
            state.tables[category as usize] = table(&mut core, category, methods, &ctx)?;
        }
        state.dns = net_mgr::register_callbacks(&mut core, &ctx)?;
        state.base = Object {
            vt: state.tables[SHELL as usize],
            refs: 1,
        };
        state.display = display::new(&mut core, &system, state.tables[DISPLAY as usize], state.tables[BITMAP as usize])?;
        write_generic(&mut core, shell, state)?;
        let prefix = ModulePrefix {
            version: AEESTDLIB_VER,
            helpers: state.tables[HELPERS as usize],
        };
        let addr = IMAGE_BASE - size_of::<ModulePrefix>() as u32;
        core.map(addr, size_of::<ModulePrefix>() as u32)?;
        write_generic(&mut core, addr, prefix)?;
        core.load(&archive.module, IMAGE_BASE, archive.module.len())?;
        let mut cpu = core.clone();
        let host = system.clone();
        let task = core.run_in_thread(move || async move {
            cpu.prepare_execution().await?;
            run(&mut cpu, &host, shell, archive.class_id).await
        })?;
        system.spawn(async move || task.await);
        Ok(Self { core, system })
    }
}

impl Drop for BrewEmulator {
    fn drop(&mut self) {
        self.system.shutdown();
    }
}

impl Emulator for BrewEmulator {
    fn is_preparing(&self) -> bool {
        self.core.is_preparing()
    }
    fn handle_event(&mut self, event: Event) {
        self.system.event_queue().push(event)
    }
    fn tick(&mut self) -> Result<NextTick> {
        self.system.tick()
    }
    fn take_state_dump(&mut self) -> Option<StateDump> {
        self.core.take_fault_dump()
    }
}

#[repr(C)]
struct BaseVtable {
    add_ref: u32,
    release: u32,
}

#[repr(C)]
struct ModuleVtable {
    base: BaseVtable,
    create_instance: u32,
}

#[repr(C)]
struct AppletVtable {
    base: BaseVtable,
    handle_event: u32,
}

#[repr(C)]
struct StreamVtable {
    base: BaseVtable,
    readable: u32,
    read: u32,
    cancel: u32,
}

async fn invoke(core: &mut ArmCore, method: &str, offset: usize, args: &[u32]) -> Result<u32> {
    tracing::debug!("{method}({args:x?})");
    let vt: u32 = read_generic(core, args[0])?;
    let target = read_generic(core, vt + offset as u32)?;
    core.run_function(target, args).await
}

async fn run(core: &mut ArmCore, system: &System, shell: u32, class_id: u32) -> Result<()> {
    let out = shell + offset_of!(Shell, module) as u32;
    tracing::debug!("AEEMod_Load({shell:#x}, 0, {out:#x})");
    let status: u32 = core.run_function(IMAGE_BASE, &[shell, 0, out]).await?;
    if status != 0 {
        return Err(WieError::FatalError(format!("AEEMod_Load returned {status}")));
    }
    let module = read_generic(core, out)?;
    let out = shell + offset_of!(Shell, applet) as u32;
    let status = invoke(
        core,
        "IMODULE_CreateInstance",
        offset_of!(ModuleVtable, create_instance),
        &[module, shell, class_id, out],
    )
    .await?;
    if status != 0 {
        return Err(WieError::FatalError(format!("IMODULE_CreateInstance({class_id:#x}) returned {status}")));
    }
    let applet = read_generic(core, out)?;
    let screen = system.platform().screen();
    let state: Shell = read_generic(core, shell)?;
    let start = Allocator::alloc(core, size_of::<AppStart>() as u32)?;
    write_generic(
        core,
        start,
        AppStart {
            error: 0,
            class_id,
            display: state.display,
            rect: [0, 0, screen.width() as i16, screen.height() as i16],
        },
    )?;
    invoke(
        core,
        "IAPPLET_HandleEvent",
        offset_of!(AppletVtable, handle_event),
        &[applet, EVT_APP_START, 0, start],
    )
    .await?;
    Allocator::free(core, start, size_of::<AppStart>() as u32)?;
    loop {
        let state: Shell = read_generic(core, shell)?;
        if state.closing != 0 {
            break;
        }
        let listener = system.event_queue().listen();
        let event = system.event_queue().pop();
        if let Some(event) = event {
            let (key, events): (_, &[u32]) = match event {
                Event::Keydown(k) => (k, &[EVT_KEY_PRESS]),
                Event::Keyup(k) => (k, &[EVT_KEY, EVT_KEY_RELEASE]),
                Event::Keyrepeat(k) => (k, &[EVT_KEY_HELD]),
                Event::TextInput { key, .. } => (key, &[EVT_KEY_PRESS, EVT_KEY, EVT_KEY_RELEASE]),
                _ => continue,
            };
            for &event in events {
                invoke(
                    core,
                    "IAPPLET_HandleEvent",
                    offset_of!(AppletVtable, handle_event),
                    &[applet, event, key_code(key), 0],
                )
                .await?;
            }
            continue;
        }
        if state.timers == 0 {
            listener.await;
            continue;
        }
        let timer: shell::Timer = read_generic(core, state.timers)?;
        let delay = timer.deadline.saturating_sub(system.platform().now().raw());
        if delay > 0 {
            select(listener, system.sleep(delay)).await;
            continue;
        }
        write_generic(core, shell + offset_of!(Shell, timers) as u32, timer.next)?;
        Allocator::free(core, state.timers, size_of::<shell::Timer>() as u32)?;
        if timer.callback == 0 {
            invoke(core, "IAPPLET_HandleEvent", offset_of!(AppletVtable, handle_event), &timer.args).await?;
        } else {
            let args = timer
                .args
                .get(..timer.argc as usize)
                .ok_or_else(|| WieError::FatalError("Invalid BREW callback record".into()))?;
            core.run_function::<()>(timer.callback, args).await?;
        }
    }
    invoke(
        core,
        "IAPPLET_HandleEvent",
        offset_of!(AppletVtable, handle_event),
        &[applet, EVT_APP_STOP, 0, 0],
    )
    .await?;
    invoke(core, "IAPPLET_Release", offset_of!(BaseVtable, release), &[applet]).await?;
    invoke(core, "IMODULE_Release", offset_of!(BaseVtable, release), &[module]).await?;
    system.exit();
    Ok(())
}

fn key_code(key: KeyCode) -> u32 {
    match key {
        KeyCode::NUM0 => AVK_0,
        KeyCode::NUM1 => AVK_1,
        KeyCode::NUM2 => AVK_2,
        KeyCode::NUM3 => AVK_3,
        KeyCode::NUM4 => AVK_4,
        KeyCode::NUM5 => AVK_5,
        KeyCode::NUM6 => AVK_6,
        KeyCode::NUM7 => AVK_7,
        KeyCode::NUM8 => AVK_8,
        KeyCode::NUM9 => AVK_9,
        KeyCode::STAR => AVK_STAR,
        KeyCode::HASH => AVK_POUND,
        KeyCode::HANGUP => AVK_END,
        KeyCode::CALL => AVK_SEND,
        KeyCode::CLEAR => AVK_CLR,
        KeyCode::UP => AVK_UP,
        KeyCode::DOWN => AVK_DOWN,
        KeyCode::LEFT => AVK_LEFT,
        KeyCode::RIGHT => AVK_RIGHT,
        KeyCode::OK => AVK_SELECT,
        KeyCode::LEFT_SOFT_KEY => AVK_SOFT1,
        KeyCode::RIGHT_SOFT_KEY => AVK_SOFT2,
        KeyCode::VOLUME_UP => AVK_VOLUME_UP,
        KeyCode::VOLUME_DOWN => AVK_VOLUME_DOWN,
    }
}
