use crate::app::{LoadedTitle, loaded_title};
use crate::ctr::query_memory;

/// The start of the game's wait for VBlank function.
const WAIT_VBLANK_BYTES: [u8; 0x20] = [
    0xf0, 0x41, 0x2d, 0xe9, // stmdb      sp!,{r4 r5 r6 r7 r8 lr}
    0x01, 0x1b, 0x40, 0xe2, // sub        r1,r0,#0x400
    0x02, 0x10, 0x51, 0xe2, // subs       r1,r1,#0x2
    0x98, 0x40, 0x9f, 0xe5, // ldr        r4,[pc,#0x98]
    0x54, 0x61, 0x94, 0x05, // ldreq      r6,[r4,#0x154]
    0x58, 0x71, 0x94, 0x05, // ldreq      r7,[r4,#0x158]
    0x13, 0x00, 0x00, 0x1a, // bne        one_screen
    0x00, 0xf0, 0x20, 0xe3, // nop
];

const TOP_SCREEN: u32 = 0x400;

const SKIP_VSYNC_OFFSET: u32 = 0x46;

const HEAP_START: u32 = 0x30000000;
const HEAP_END: u32 = 0x38000000;

static mut WAIT_VBLANK_ADDR: u32 = 0;
static mut GAME_MANAGER: u32 = 0;
static mut IS_GAME_MANAGER_READABLE: bool = false;

fn game_manager_ptr_addr(title: LoadedTitle) -> Option<u32> {
    match title {
        LoadedTitle::Us | LoadedTitle::Um => Some(0x6a59c4),
        LoadedTitle::S | LoadedTitle::M => Some(0x6740bc),
        _ => None,
    }
}

pub fn find_wait_vblank(base_addr: u32, code: &[u8]) {
    if !matches!(loaded_title(), Ok(title) if game_manager_ptr_addr(*title).is_some()) {
        return;
    }

    if let Ok(addr) = super::install::find_in_code(base_addr, code, &WAIT_VBLANK_BYTES) {
        unsafe { WAIT_VBLANK_ADDR = addr };
    }
}

fn is_readable(addr: u32) -> bool {
    // MemState 0-2 are free, reserved, and IO. MemPerm bit 0 is read.
    matches!(query_memory(addr), Ok((mem, _)) if mem.state > 2 && mem.perm & 1 != 0)
}

// The game manager is null until it's created, so check a new one before reading it.
fn is_game_manager_readable(game_manager: u32) -> bool {
    unsafe {
        if game_manager != GAME_MANAGER {
            GAME_MANAGER = game_manager;
            IS_GAME_MANAGER_READABLE = (HEAP_START..HEAP_END - SKIP_VSYNC_OFFSET).contains(&game_manager)
                && game_manager.is_multiple_of(4)
                && is_readable(game_manager + SKIP_VSYNC_OFFSET);
        }

        IS_GAME_MANAGER_READABLE
    }
}

/// Gen 7 skips its wait for VBlank after presenting while loading.
pub fn game_skips_vsync() -> bool {
    if unsafe { WAIT_VBLANK_ADDR } == 0 {
        return false;
    }

    let Ok(title) = loaded_title() else {
        return false;
    };

    let Some(ptr_addr) = game_manager_ptr_addr(*title) else {
        return false;
    };

    let game_manager = unsafe { (ptr_addr as *const u32).read_volatile() };
    is_game_manager_readable(game_manager)
        && unsafe { ((game_manager + SKIP_VSYNC_OFFSET) as *const u8).read_volatile() } != 0
}

pub fn wait_vblank() {
    let addr = unsafe { WAIT_VBLANK_ADDR };
    if addr != 0 {
        let wait_vblank: extern "C" fn(u32) = unsafe { core::mem::transmute(addr) };
        wait_vblank(TOP_SCREEN);
    }
}
