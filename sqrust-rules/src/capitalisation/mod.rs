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
