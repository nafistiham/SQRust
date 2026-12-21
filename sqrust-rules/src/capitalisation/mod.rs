pub mod functions;
pub mod keywords;
pub mod literals;
pub mod types;

use sqrust_core::FileContext;

/// Each word of the file that is one of `names`, but not in uppercase. Gives its
/// token and what it should be.
///
/// Leaves out `t.end` and the JSON path `payload:end`. Those are names of
/// columns and keys, and the case of a key matters.
pub(crate) fn lowercase_words<'a>(
    ctx: &'a FileContext,
    names: &'static [&'static str],
) -> impl Iterator<Item = (usize, &'static str)> + 'a {
    let tokens = ctx.tokens();
    tokens.iter().enumerate().filter_map(move |(i, token)| {
        let name = names.iter().find(|name| token.is_word(&ctx.source, name))?;
        let is_uppercase = token.text(&ctx.source) == *name;
        (!is_uppercase && !is_part_of_name(ctx, i)).then_some((i, *name))
    })
}

fn is_part_of_name(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let is = |i: usize, symbol| tokens[i].is_symbol(&ctx.source, symbol);
    let Some(before) = i.checked_sub(1) else {
        return false;
    };
    // `x::date` is a cast, and `{'a': null}` has a space.
    let is_path = is(before, ':')
        && tokens[before].end == tokens[i].start
        && !(before > 0 && is(before - 1, ':'));
    is(before, '.') || is_path
}

/// Parenthesis nesting depth immediately before each byte, counting only real
/// code (`skip[i] == false`).
///
/// Rules that scan for clause-level tokens need this to tell a top-level
/// construct from one nested inside a function call, window specification, or
/// subquery — for example a comma separating SELECT columns versus one
/// separating the arguments of `COALESCE(a, b)`.
///
/// The returned vector has `bytes.len() + 1` entries so the position just past
/// the end is addressable.
pub(crate) fn build_depth(bytes: &[u8], skip: &[bool]) -> Vec<u32> {
    let mut depth_at = vec![0u32; bytes.len() + 1];
    let mut depth: u32 = 0;
    for (i, &b) in bytes.iter().enumerate() {
        depth_at[i] = depth;
        if !skip.get(i).copied().unwrap_or(false) {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth = depth.saturating_sub(1);
            }
        }
    }
    depth_at[bytes.len()] = depth;
    depth_at
}
