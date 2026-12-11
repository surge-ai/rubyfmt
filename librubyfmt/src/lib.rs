#![deny(warnings, missing_copy_implementations)]

use std::io::{Cursor, Write};

#[cfg(all(feature = "use_jemalloc", not(target_env = "msvc")))]
#[global_allocator]
static ALLOC: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

mod comment_block;
mod delimiters;
mod file_comments;
mod format_prism;
mod heredoc_string;
mod intermediary;
mod line_metadata;
mod line_tokens;
mod parser_state;
mod render_queue_writer;
mod render_targets;
mod string_escape;
mod types;
mod util;

use file_comments::FileComments;
use parser_state::ParserState;

#[cfg(debug_assertions)]
use simplelog::{ColorChoice, ConfigBuilder, LevelFilter, TermLogger, TerminalMode};

use crate::{types::SourceOffset, util::BOM};

#[derive(Debug)]
pub enum RichFormatError {
    SyntaxError,
    IOError(std::io::Error),
}

impl RichFormatError {
    pub fn as_exit_code(&self) -> i32 {
        self.as_format_error() as i32
    }

    fn as_format_error(&self) -> FormatError {
        match self {
            RichFormatError::SyntaxError => FormatError::SyntaxError,
            RichFormatError::IOError(_) => FormatError::IOError,
        }
    }
}

#[derive(Debug, Copy, Clone)]
pub enum FormatError {
    OK = 0,
    SyntaxError = 1,
    RipperParseFailure = 2,
    IOError = 3,
    OtherRubyError = 4,
    // Diffs are only necessary in --check mode
    DiffDetected = 5,
}

/// The Ruby language version that formatted input must be valid for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RubyVersion {
    #[default]
    V4_0,
    // TODO(ruby 4.1): add a `V4_1` variant once 4.1 is released or we pin its preview. Ruby 4.1
    // rejects a trailing comma in `yield` arguments, so `accepts_yield_trailing_comma` must return
    // false for it.
}

impl RubyVersion {
    fn accepts_yield_trailing_comma(self) -> bool {
        match self {
            Self::V4_0 => true,
        }
    }
}

impl std::str::FromStr for RubyVersion {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "4.0" => Ok(Self::V4_0),
            _ => Err(format!("unsupported Ruby version `{s}` (supported: 4.0)")),
        }
    }
}

pub fn format_buffer(buf: &[u8], ruby_version: RubyVersion) -> Result<Vec<u8>, RichFormatError> {
    match format_source(buf, buf) {
        Err(RichFormatError::SyntaxError) if ruby_version.accepts_yield_trailing_comma() => {
            match blank_yield_trailing_commas(buf) {
                Some(source) => format_source(buf, &source),
                None => Err(RichFormatError::SyntaxError),
            }
        }
        result => result,
    }
}

fn prism_options() -> ruby_prism::ParseOptions {
    ruby_prism::Options::default()
        // `partial_script` means Prism does not check jumps (next/break/etc.) for validity
        .partial_script(true)
        .build()
}

/// Parses and formats `source`, keeping any BOM from `buf` at the start of the output.
fn format_source(buf: &[u8], source: &[u8]) -> Result<Vec<u8>, RichFormatError> {
    let out_data = Vec::with_capacity(buf.len());
    let mut output = Cursor::new(out_data);

    if buf.starts_with(BOM) {
        output
            .write_all(BOM)
            .expect("writing to a vec should never fail");
    }

    let options = prism_options();
    let parse_result = ruby_prism::parse_with_options(source, &options);
    if parse_result.errors().next().is_some() {
        return Err(RichFormatError::SyntaxError);
    }
    let end_data = parse_result.data_loc();

    toplevel_format_program_with_prism(
        &mut output,
        parse_result.node(),
        parse_result.comments(),
        source,
        parse_result.line_offsets(),
        end_data,
    )?;

    output.flush().expect("flushing to a vec should never fail");
    Ok(output.into_inner())
}

const YIELD_TRAILING_COMMA_ERROR: &[u8] = b"unexpected ')'; expected an argument";

/// Prism rejects a trailing comma in a `yield` argument list (`yield(1,)`), even though
/// Ruby 4.0 accepts it. The comma does not change the meaning of the call, so this blanks
/// out each such comma with a space (same length, so every offset stays valid) and
/// reparses until the source is clean. Returns `None` when the source has a syntax error
/// that is not this one.
fn blank_yield_trailing_commas(buf: &[u8]) -> Option<Vec<u8>> {
    let mut source = buf.to_vec();
    let mut blanked_any = false;
    loop {
        let errors: Vec<(bool, usize)> = {
            let options = prism_options();
            let parse_result = ruby_prism::parse_with_options(&source, &options);
            parse_result
                .errors()
                .map(|e| {
                    (
                        e.message() == YIELD_TRAILING_COMMA_ERROR,
                        e.location().start() as usize,
                    )
                })
                .collect()
        };
        if errors.is_empty() {
            return blanked_any.then_some(source);
        }
        if !errors.iter().all(|(known, _)| *known) {
            return None;
        }
        let mut blanked_this_round = false;
        for (_, error_offset) in errors {
            if let Some(comma) = trailing_comma_at(&source, error_offset) {
                source[comma] = b' ';
                blanked_this_round = true;
            }
        }
        if !blanked_this_round {
            return None;
        }
        blanked_any = true;
    }
}

/// The index of the comma for a `yield` error reported at `offset`. Prism reports it either
/// at the comma itself or at the `)` after it, so check the offset, then the closest
/// non-whitespace byte before it.
fn trailing_comma_at(source: &[u8], offset: usize) -> Option<usize> {
    if source.get(offset) == Some(&b',') {
        return Some(offset);
    }
    source[..offset]
        .iter()
        .rposition(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
        .filter(|&i| source[i] == b',')
}

pub fn toplevel_format_program_with_prism<W: Write>(
    writer: &mut W,
    tree: ruby_prism::Node,
    comments: ruby_prism::Comments,
    source: &[u8],
    line_offsets: &[SourceOffset],
    data: Option<ruby_prism::Location>,
) -> Result<(), RichFormatError> {
    let mut ps = ParserState::new(FileComments::from_prism_comments(
        comments,
        source,
        line_offsets,
    ));
    ps.flush_start_of_file_comments();

    format_prism::format_program(&mut ps, tree.as_program_node().unwrap(), data);

    ps.write(writer).map_err(RichFormatError::IOError)?;
    writer.flush().map_err(RichFormatError::IOError)?;
    Ok(())
}

pub fn init_logger() {
    #[cfg(debug_assertions)]
    {
        TermLogger::init(
            LevelFilter::Debug,
            ConfigBuilder::new()
                .set_time_level(LevelFilter::Off)
                .build(),
            TerminalMode::Stderr,
            ColorChoice::Auto,
        )
        .expect("making a term logger");
    }
}
