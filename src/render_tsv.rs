//! The listing: a [`Selection`] as tab-separated lines, one per entity (DEC-049).
//!
//! The first column is always `rec_id`; the rest are the selected fields in the
//! order given. An incomplete result opens with the notice Markdown prints.

use crate::entity::ENTITY_ID;
use crate::id::Id;
use crate::plain::{on_one_line, plain};
use crate::render_markdown::{DEFAULT_HEADING_FIELD, completeness_notice};
use crate::select::Selection;

/// Renders `selection` as a listing: empty when there is nothing to say, and
/// otherwise ending in one newline.
pub fn render(selection: &Selection<'_>) -> String {
    let default = [DEFAULT_HEADING_FIELD.to_owned()];
    let columns = selection.fields.unwrap_or(&default);

    completeness_notice(selection)
        .into_iter()
        .chain(selection.ids.iter().map(|id| row(selection, id, columns)))
        .map(|line| line + "\n")
        .collect()
}

/// One entity's line. A field it lacks is an empty cell.
///
/// A `>` that would start the line is escaped, because a program skips the lines that
/// start with one as the notice.
fn row(selection: &Selection<'_>, id: &Id, columns: &[String]) -> String {
    let entity = selection.entity(id);
    let fields = columns
        .iter()
        .filter(|field| *field != ENTITY_ID)
        .map(|field| entity.get(field).map(plain).unwrap_or_default());

    let row = std::iter::once(id.as_str().to_owned())
        .chain(fields)
        .map(|cell| escaped(&cell))
        .collect::<Vec<_>>()
        .join("\t");

    match row.starts_with('>') {
        true => format!("\\{row}"),
        false => row,
    }
}

/// `cell` with what would end it, and the escape character itself, escaped.
fn escaped(cell: &str) -> String {
    on_one_line(&cell.replace('\\', "\\\\").replace('\t', "\\t"))
}
