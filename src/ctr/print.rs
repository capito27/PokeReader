use core::fmt;

use super::framebuffer::{Color, Framebuffer, PixelFormat};

const DEFAULT_PRINT_X: usize = 8;
const DEFAULT_PRINT_Y: usize = 10;
// Includes a slot for the old C null terminator, so lines hold at most `print_max_len - 1` characters.
const DEFAULT_PRINT_MAX_LEN: usize = 30;

const MAX_LINES: usize = 18;
const MAX_LINE_LENGTH: usize = 46;

const LINE_HEIGHT: usize = 12;
const BACKGROUND_PADDING: usize = 4;

struct PrintState {
    print_x: usize,
    print_y: usize,
    print_max_len: usize,

    print_buffer: [[u8; MAX_LINE_LENGTH]; MAX_LINES],
    print_buffer_len: [u8; MAX_LINES],
    print_buffer_color: [[Color; MAX_LINE_LENGTH]; MAX_LINES],

    line_count: usize,
}

impl PrintState {
    const fn new() -> Self {
        Self {
            print_x: DEFAULT_PRINT_X,
            print_y: DEFAULT_PRINT_Y,
            print_max_len: DEFAULT_PRINT_MAX_LEN,

            print_buffer: [[0; MAX_LINE_LENGTH]; MAX_LINES],
            print_buffer_len: [0; MAX_LINES],
            print_buffer_color: [[Color::rgb(255, 255, 255); MAX_LINE_LENGTH]; MAX_LINES],

            line_count: 0,
        }
    }

    #[inline(always)]
    fn reset(&mut self) {
        self.print_x = DEFAULT_PRINT_X;
        self.print_y = DEFAULT_PRINT_Y;
        self.print_max_len = DEFAULT_PRINT_MAX_LEN;
        self.line_count = 0;
        self.print_buffer_len[0] = 0;
    }

    /// Lines to draw, including a trailing line started by `print!` but never ended.
    #[inline(always)]
    fn lines_to_draw(&self) -> usize {
        if self.line_count < MAX_LINES && self.print_buffer_len[self.line_count] != 0 {
            self.line_count + 1
        } else {
            self.line_count
        }
    }
}

static mut PRINT_STATE: PrintState = PrintState::new();

struct LineWriter<'a> {
    buffer: &'a mut [u8],
    position: usize,
}

impl<'a> LineWriter<'a> {
    #[inline(always)]
    const fn new(buffer: &'a mut [u8]) -> Self {
        Self { buffer, position: 0 }
    }

    #[inline(always)]
    const fn len(&self) -> usize {
        self.position
    }
}

impl fmt::Write for LineWriter<'_> {
    #[inline]
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let remaining = self.buffer.len() - self.position;
        let bytes = text.as_bytes();

        let count = bytes.len().min(remaining);

        self.buffer[self.position..self.position + count].copy_from_slice(&bytes[..count]);

        self.position += count;

        Ok(())
    }
}

pub fn draw_to_screen(_screen_id: u32, framebuffer: *mut u8, stride: u32, format: u32) {
    let state = unsafe { &mut PRINT_STATE };

    let line_count = state.lines_to_draw();

    if line_count == 0 {
        return;
    }

    let format: PixelFormat = (format & 0x0f).into();

    let mut fb = unsafe { Framebuffer::new(framebuffer, stride as usize, format) };

    let background_height = line_count * LINE_HEIGHT + BACKGROUND_PADDING;

    let background_width = state.print_max_len * 8 + BACKGROUND_PADDING * 2;

    fb.darken(
        state.print_y,
        state.print_x,
        background_height,
        background_width,
        1,
    );

    let text_x = state.print_x + BACKGROUND_PADDING;
    let mut text_y = state.print_y + BACKGROUND_PADDING;

    for i in 0..line_count {
        let len = state.print_buffer_len[i] as usize;
        let colors = &state.print_buffer_color[i];

        // Each character keeps its own color, so one line can mix colors (see `print!`).
        for (j, &ch) in state.print_buffer[i][..len].iter().enumerate() {
            fb.character(ch, text_y, text_x + j * 8, colors[j]);
        }

        text_y += LINE_HEIGHT;
    }

    state.reset();
}

#[inline]
pub fn set_print_max_len(max_len: usize) {
    let state = unsafe { &mut PRINT_STATE };

    state.print_max_len = (max_len + 1).min(MAX_LINE_LENGTH);
}

/// Appends text to the current line, in the given color.
fn write_impl(state: &mut PrintState, args: fmt::Arguments<'_>, color: u32) {
    let index = state.line_count;
    let start = state.print_buffer_len[index] as usize;
    let max_len = (state.print_max_len - 1).max(start);

    let mut writer = LineWriter::new(&mut state.print_buffer[index][start..max_len]);

    let _ = fmt::write(&mut writer, args);

    let end = start + writer.len();
    state.print_buffer_len[index] = end as u8;
    state.print_buffer_color[index][start..end].fill(Color::from_u32(color));
}

/// Ends the current line.
fn end_line(state: &mut PrintState) {
    state.line_count += 1;

    if state.line_count < MAX_LINES {
        state.print_buffer_len[state.line_count] = 0;
    }
}

#[inline]
pub fn println_impl(args: fmt::Arguments<'_>, color: u32) {
    let state = unsafe { &mut PRINT_STATE };

    if state.line_count >= MAX_LINES {
        return;
    }

    write_impl(state, args, color);
    end_line(state);
}

#[inline]
pub fn print_impl(args: fmt::Arguments<'_>, color: u32) {
    let state = unsafe { &mut PRINT_STATE };

    if state.line_count >= MAX_LINES {
        return;
    }

    write_impl(state, args, color);
}

/// Prints to the console screen.
///
/// # Examples
/// ```ignore
/// ctr::println!("Test: {:x}", 0xaabbccddu32);
/// ```
macro_rules! println {
    () => {
        $crate::ctr::println_impl(core::format_args!(""), 0xffffff)
    };
    (color = $color:expr, $($arg:tt)*) => {{
        $crate::ctr::println_impl(core::format_args!($($arg)*), $color);
    }};
    ($($arg:tt)*) => {{
        $crate::ctr::println_impl(core::format_args!($($arg)*), 0xffffff);
    }};
}

pub(crate) use println;

/// Prints to the console screen without ending the line,
/// so the next `print!` or `println!` continues it, possibly in another color.
///
/// # Examples
/// ```ignore
/// ctr::print!("Target: ");
/// ctr::println!(color = 0x00cc00, "{}", 1234);
/// ```
macro_rules! print {
    (color = $color:expr, $($arg:tt)*) => {{
        $crate::ctr::print_impl(core::format_args!($($arg)*), $color);
    }};
    ($($arg:tt)*) => {{
        $crate::ctr::print_impl(core::format_args!($($arg)*), 0xffffff);
    }};
}

pub(crate) use print;
