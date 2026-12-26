// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Textures of the deck, opened in X-Plane's OpenGL, so that a new picture costs X-Plane's draw call
//! no load.
//!
//! Each texture comes with a semaphore. The deck signals it when a picture is finished, and only then
//! says so, so a wait on it here never lasts. It has to be waited on once for each picture, or it
//! cannot be signalled again. A texture goes back when a fence says that the graphics processor has
//! done with it; the fence is asked, never waited for.

#![allow(unsafe_code, reason = "OpenGL and Windows are C libraries")]

use std::ffi::{c_int, c_uint, c_void};
use std::num::NonZeroU64;

use cockpit_link::Offer;
use cockpit_screen::{Offered, Ready};

use crate::gl::{self, BindSampler};
use crate::sim::Sim;

const TEXTURE_2D: c_uint = 0x0DE1;
const RGBA8: c_uint = 0x8058;
const DEDICATED_MEMORY_OBJECT: c_uint = 0x9581;
const HANDLE_TYPE_OPAQUE_WIN32: c_uint = 0x9587;
const LAYOUT_SHADER_READ_ONLY: c_uint = 0x9591;
const SYNC_GPU_COMMANDS_COMPLETE: c_uint = 0x9117;
const TIMEOUT_EXPIRED: c_uint = 0x911B;
/// More errors than OpenGL keeps.
const ERRORS: usize = 16;

/// The right to take handles from a process, and no other.
const PROCESS_DUP_HANDLE: u32 = 0x0040;
const DUPLICATE_SAME_ACCESS: u32 = 0x0002;

#[link(name = "opengl32", kind = "raw-dylib")]
unsafe extern "system" {
    fn glGetError() -> c_uint;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn OpenProcess(access: u32, inherit: i32, process: u32) -> *mut c_void;
    fn DuplicateHandle(
        from: *mut c_void,
        handle: *mut c_void,
        to: *mut c_void,
        into: *mut *mut c_void,
        access: u32,
        inherit: i32,
        options: u32,
    ) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

type Create = unsafe extern "system" fn(c_int, *mut c_uint);
type Delete = unsafe extern "system" fn(c_int, *const c_uint);
type SetMemory = unsafe extern "system" fn(c_uint, c_uint, *const c_int);
type ImportMemory = unsafe extern "system" fn(c_uint, u64, c_uint, *mut c_void);
type ImportSemaphore = unsafe extern "system" fn(c_uint, c_uint, *mut c_void);
type Storage = unsafe extern "system" fn(c_uint, c_int, c_uint, c_int, c_int, c_uint, u64);
type Wait =
    unsafe extern "system" fn(c_uint, c_uint, *const c_uint, c_uint, *const c_uint, *const c_uint);
/// OpenGL's fences are pointers to nothing we may read, so they are kept as numbers.
type Fence = unsafe extern "system" fn(c_uint, c_uint) -> usize;
type AskFence = unsafe extern "system" fn(usize, c_uint, u64) -> c_uint;
type DeleteFence = unsafe extern "system" fn(usize);

#[derive(Debug, Clone, Copy)]
struct Functions {
    create_memory: Create,
    set_memory: SetMemory,
    import_memory: ImportMemory,
    delete_memory: Delete,
    storage: Storage,
    create_semaphore: Create,
    import_semaphore: ImportSemaphore,
    wait: Wait,
    delete_semaphore: Delete,
    fence: Fence,
    ask_fence: AskFence,
    delete_fence: DeleteFence,
}

macro_rules! function {
    ($name:literal as $kind:ty) => {{
        let found = gl::function($name)?;
        // SAFETY: it is the function of this name, and OpenGL gives it this type.
        unsafe { std::mem::transmute::<*mut c_void, $kind>(found) }
    }};
}

impl Functions {
    /// All of them, or `None` if this OpenGL lacks one. This is for a draw callback only.
    fn find() -> Option<Self> {
        Some(Self {
            create_memory: function!(c"glCreateMemoryObjectsEXT" as Create),
            set_memory: function!(c"glMemoryObjectParameterivEXT" as SetMemory),
            import_memory: function!(c"glImportMemoryWin32HandleEXT" as ImportMemory),
            delete_memory: function!(c"glDeleteMemoryObjectsEXT" as Delete),
            storage: function!(c"glTexStorageMem2DEXT" as Storage),
            create_semaphore: function!(c"glGenSemaphoresEXT" as Create),
            import_semaphore: function!(c"glImportSemaphoreWin32HandleEXT" as ImportSemaphore),
            wait: function!(c"glWaitSemaphoreEXT" as Wait),
            delete_semaphore: function!(c"glDeleteSemaphoresEXT" as Delete),
            fence: function!(c"glFenceSync" as Fence),
            ask_fence: function!(c"glClientWaitSync" as AskFence),
            delete_fence: function!(c"glDeleteSync" as DeleteFence),
        })
    }
}

/// A handle of this process, closed in the end.
#[derive(Debug)]
struct Handle(*mut c_void);

impl Handle {
    /// The process with this number, to take handles from.
    fn of_process(process: u32) -> Option<Self> {
        // SAFETY: it takes numbers alone.
        let handle = unsafe { OpenProcess(PROCESS_DUP_HANDLE, 0, process) };
        (!handle.is_null()).then_some(Self(handle))
    }

    /// A handle of our own for what is `theirs` in the process `self`.
    fn fetch(&self, theirs: u64) -> Option<Self> {
        let theirs = std::ptr::without_provenance_mut(usize::try_from(theirs).ok()?);
        let mut ours = std::ptr::null_mut();
        // SAFETY: it takes nothing and always succeeds.
        let here = unsafe { GetCurrentProcess() };
        // SAFETY: both processes are open, and there is room for one handle. Windows looks up
        // `theirs` in the other process and fails if there is none.
        let fetched = unsafe {
            DuplicateHandle(
                self.0,
                theirs,
                here,
                &raw mut ours,
                0,
                0,
                DUPLICATE_SAME_ACCESS,
            )
        };
        (fetched != 0 && !ours.is_null()).then_some(Self(ours))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: it is open, and nobody else closes it.
        unsafe { CloseHandle(self.0) };
    }
}

/// One texture, with 0 for what is not there yet.
#[derive(Debug, Default)]
struct Slot {
    memory: c_uint,
    semaphore: c_uint,
    number: c_int,
}

/// The textures of one link.
#[derive(Debug)]
pub(crate) struct Shared {
    sim: Sim,
    gl: Functions,
    /// The link they came in.
    link: u32,
    size: [u16; 2],
    slots: Vec<Slot>,
    /// The one with the newest picture.
    shown: Option<u8>,
    /// Those that go back once their fences are passed.
    leaving: Vec<(u8, usize)>,
    bind_sampler: Option<BindSampler>,
}

impl Shared {
    /// Opens the textures of `size` in `offer`, or says why it cannot. This is for a draw
    /// callback only.
    pub(crate) fn open(
        sim: Sim,
        Offered { link, offer }: &Offered,
        size: [u16; 2],
    ) -> Result<Self, &'static str> {
        let Offer { process, textures } = offer;
        let process = Handle::of_process(*process).ok_or("its process cannot be opened")?;
        let mut shared = Self {
            sim,
            gl: Functions::find().ok_or("OpenGL lacks a function")?,
            link: *link,
            size,
            slots: Vec::new(),
            shown: None,
            leaving: Vec::new(),
            bind_sampler: gl::bind_sampler(),
        };
        let [width, height] = size.map(u64::from);
        for texture in textures.iter() {
            if texture.bytes < width * height * 4 {
                return Err("a memory is too small");
            }
            let handles = process
                .fetch(texture.memory)
                .zip(process.fetch(texture.semaphore));
            let (memory, semaphore) = handles.ok_or("a handle cannot be fetched")?;
            // Errors of others are not ours. In what follows none may come.
            (0..ERRORS).find(|_| error() == 0);
            // It is kept even if it fails, so that what is there of it is deleted.
            let slot = shared.slot(texture.bytes, &memory, &semaphore);
            shared.slots.push(slot);
            if error() != 0 {
                return Err("OpenGL refuses a texture");
            }
        }
        Ok(shared)
    }

    /// A texture in this `memory`. OpenGL has its own hold on both once this is done, so the
    /// handles may be closed.
    fn slot(&self, bytes: u64, memory: &Handle, semaphore: &Handle) -> Slot {
        let mut slot = Slot::default();
        let dedicated = 1;
        let [width, height] = self.size.map(c_int::from);
        // SAFETY: a draw callback, so OpenGL is ready; there is room for one number.
        unsafe { (self.gl.create_memory)(1, &raw mut slot.memory) }
        // SAFETY: the memory was just made, and this parameter is one number.
        unsafe { (self.gl.set_memory)(slot.memory, DEDICATED_MEMORY_OBJECT, &raw const dedicated) }
        // SAFETY: the handle is open. If it is not of this kind or size OpenGL has an error.
        unsafe { (self.gl.import_memory)(slot.memory, bytes, HANDLE_TYPE_OPAQUE_WIN32, memory.0) }
        // SAFETY: OpenGL is ready; there is room for one number.
        unsafe { (self.gl.create_semaphore)(1, &raw mut slot.semaphore) }
        // SAFETY: the semaphore was just made, and the handle is open.
        unsafe { (self.gl.import_semaphore)(slot.semaphore, HANDLE_TYPE_OPAQUE_WIN32, semaphore.0) }
        slot.number = self.sim.texture_number();
        self.sim.draw_with_texture(slot.number);
        // SAFETY: a new texture is bound, and it lies wholly in the memory: it is as large as
        // the deck made it for, and with less OpenGL has an error.
        unsafe { (self.gl.storage)(TEXTURE_2D, 1, RGBA8, width, height, slot.memory, 0) }
        gl::smooth();
        slot
    }

    /// Whether there has been no picture in them.
    pub(crate) const fn is_empty(&self) -> bool {
        self.shown.is_none()
    }

    /// Goes on to the newest of the pictures that are `ready`, and gives its number. This is for a
    /// draw callback only.
    pub(crate) fn take(&mut self, ready: &[Ready]) -> Option<NonZeroU64> {
        let mut newest = None;
        for ready in ready {
            // One that is still here cannot have a new picture, whatever is said.
            let is_here = self.shown == Some(ready.texture)
                || self.leaving.iter().any(|(here, _)| *here == ready.texture);
            let slot = self.slots.get(usize::from(ready.texture));
            let Some(slot) = slot.filter(|_| !is_here) else {
                continue;
            };
            let texture = slot.number.cast_unsigned();
            let layout = LAYOUT_SHADER_READ_ONLY;
            // SAFETY: OpenGL is ready, and it reads one texture and one layout. The semaphore
            // is signalled already, by what the deck says with `ready`.
            unsafe {
                (self.gl.wait)(
                    slot.semaphore,
                    0,
                    std::ptr::null(),
                    1,
                    &raw const texture,
                    &raw const layout,
                )
            }
            newest = Some(ready.number);
            if let Some(before) = self.shown.replace(ready.texture) {
                // SAFETY: OpenGL is ready, and these are the only values there are.
                let fence = unsafe { (self.gl.fence)(SYNC_GPU_COMMANDS_COMPLETE, 0) };
                self.leaving.push((before, fence));
            }
        }
        newest
    }

    /// The textures nothing reads any more, each once. This is for a draw callback only.
    pub(crate) fn freed(&mut self) -> Vec<u8> {
        let gl = self.gl;
        let gone = |(_, fence): &mut (u8, usize)| {
            // SAFETY: OpenGL is ready and made this fence, and it does not wait.
            let state = unsafe { (gl.ask_fence)(*fence, 0, 0) };
            state != TIMEOUT_EXPIRED
        };
        let gone = self.leaving.extract_if(.., gone).collect::<Vec<_>>();
        let free = |(texture, fence)| {
            // SAFETY: OpenGL made this fence, and it is no longer used.
            unsafe { (gl.delete_fence)(fence) }
            texture
        };
        gone.into_iter().map(free).collect()
    }

    /// The link they came in.
    pub(crate) const fn link(&self) -> u32 {
        self.link
    }

    /// Draws the newest picture over a `screen` of so many texels. This is for a draw callback only.
    pub(crate) fn draw(&self, screen: [u16; 2]) {
        let shown = self
            .shown
            .and_then(|shown| self.slots.get(usize::from(shown)));
        if let Some(slot) = shown {
            gl::draw(self.sim, slot.number, screen, self.bind_sampler);
        }
    }
}

fn error() -> c_uint {
    // SAFETY: OpenGL is ready or says nothing.
    unsafe { glGetError() }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // Without OpenGL there is nothing left to delete.
        if !gl::is_ready() {
            return;
        }
        for (_, fence) in &self.leaving {
            // SAFETY: OpenGL is ready and made this fence.
            unsafe { (self.gl.delete_fence)(*fence) }
        }
        for slot in &self.slots {
            gl::delete(slot.number);
            // SAFETY: OpenGL is ready, and it reads one number. Zero is ignored.
            unsafe { (self.gl.delete_semaphore)(1, &raw const slot.semaphore) }
            // SAFETY: the same. OpenGL keeps the memory until nothing uses it.
            unsafe { (self.gl.delete_memory)(1, &raw const slot.memory) }
        }
    }
}
