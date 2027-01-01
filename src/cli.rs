//! The 0.1 command grammar (DEC-008), and each command's contribution to
//! DEC-004's order.
//!
//! Everything here happens in DEC-004's step 1: the argument line is parsed,
//! the JSON input is read and strictly parsed, and every flag is validated —
//! before any [`Store`] exists, let alone is locked. Steps 2–11 are
//! [`crate::store::Store::run`]'s, and each command supplies only what it alone
//! knows: whether it may create a store, how to compute against a snapshot, and
//! what bytes to write.

use std::cell::OnceCell;
use std::ffi::OsString;
use std::io::Read;
use std::path::PathBuf;
use std::time::SystemTime;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{CommandFactory, Parser, Subcommand};
use serde_json::{Value, json};

use crate::append::{self, Addition};
use crate::census;
use crate::conventions;
use crate::declare::{self, Batch};
use crate::dsl::{self, BareWord, Flags, Line};
use crate::entity::{Entities, Form, require_entity};
use crate::error::{Error, Reject};
use crate::help;
use crate::id::{HYPHEN_FREE, Id, IdSource, Occupied};
use crate::input::{self, Action};
use crate::learn;
use crate::plain::plain;
use crate::render_markdown::{self, Options};
use crate::render_tsv;
use crate::replace;
use crate::select;
use crate::spec::{self, Spec};
use crate::store::{Command, Computed, Snapshot, Store};
use crate::timestamp::{CommandTime, OutOfRange};

/// A parsed command line: where it runs, and what it asks for.
pub struct CommandLine {
    /// `-C`'s directory, as typed: the one receptacle acts as if it was started in.
    /// Resolving it is the binary's, which alone knows the current directory.
    pub directory: Option<PathBuf>,
    /// What the command line asks for.
    pub invocation: Invocation,
}

/// What one invocation asks for, decided entirely in step 1.
// `Request` carries a whole `Spec`, and PHASE-03's `where` predicate made that
// the largest variant. Boxing it would allocate once per process to satisfy a
// size lint, and would change the shape every caller constructs and matches, so
// the size difference stands.
#[allow(clippy::large_enum_variant)]
pub enum Invocation {
    /// Usage text for stdout, answered without a store.
    Help(String),
    /// Version text for stdout, answered without a store.
    Version(String),
    /// The embedded guide or one section of it, answered without a store.
    Learn(String),
    /// The conventions sets, answered without a store: the listing, one set's
    /// prose, or one set's declaration. The ask is the question — the name the
    /// caller typed — answered against the layers, so nothing here has read a
    /// filesystem (§9.1).
    Conventions(conventions::Ask),
    /// This many fresh ids, answered without a store by [`mint`].
    Mint(u16),
    /// A command that runs the pipeline against the store.
    Request(Request),
}

/// One validated command, ready to run.
pub enum Request {
    /// Record or amend entities. The only command that may create a store.
    Declare(Declare),
    /// Extend one field of one entity.
    Append(Append),
    /// Change part of one text field of one entity.
    Replace(Replace),
    /// Select entities with a query specification.
    Query(Query),
    /// Render a selection as Markdown.
    Render(Render),
    /// Search, and answer with hits.
    Find(Find),
    /// Fetch entities by id.
    Get(Get),
    /// Print one field of one entity.
    GetField(GetField),
    /// Report the names the store uses.
    Census(Census),
    /// Remove entities in one batch.
    Delete(Delete),
}

impl Request {
    /// DEC-004's steps 2–11: everything after the request was validated. `now`
    /// is the clock, which only a writer reads.
    ///
    /// A read, an append, a replace or a delete against an absent store is store-not-found, exit 1,
    /// and creates nothing; only [`Declare`] answers `creates_store`.
    pub fn run(self, store: &Store, now: &dyn Fn() -> SystemTime) -> Result<String, Error> {
        match self {
            Request::Declare(command) => store.run(&mut Stamped::new(command, now)),
            Request::Append(command) => store.run(&mut Stamped::new(command, now)),
            Request::Replace(command) => store.run(&mut Stamped::new(command, now)),
            Request::Query(command) => store.run(&mut ReadOnly(command)),
            Request::Render(command) => store.run(&mut ReadOnly(command)),
            Request::Find(command) => store.run(&mut ReadOnly(command)),
            Request::Get(command) => store.run(&mut ReadOnly(command)),
            Request::GetField(command) => store.run(&mut ReadOnly(command)),
            Request::Census(command) => store.run(&mut ReadOnly(command)),
            Request::Delete(mut command) => store.run(&mut command),
        }
    }
}

/// What one writer adds to [`Stamped`]: the batch it amounts to against a
/// snapshot, and how to report it.
trait Writer {
    /// Whether the command may create a store.
    const CREATES_STORE: bool = false;

    /// The batch to apply to `entities`.
    fn batch(&mut self, entities: &Entities) -> Result<Batch, Reject>;

    /// Whether `previous` is omitted from the receipt.
    fn compact(&self) -> bool;
}

/// A writer run at one reading of the clock, taken on first evaluation and
/// reused by any later one (DEC-053, DEC-056).
struct Stamped<'a, W> {
    writer: W,
    now: &'a dyn Fn() -> SystemTime,
    reading: OnceCell<SystemTime>,
}

impl<'a, W> Stamped<'a, W> {
    fn new(writer: W, now: &'a dyn Fn() -> SystemTime) -> Self {
        Self {
            writer,
            now,
            reading: OnceCell::new(),
        }
    }
}

impl<W: Writer> Command for Stamped<'_, W> {
    type Value = Value;

    fn creates_store(&self) -> bool {
        W::CREATES_STORE
    }

    /// Applies the writer's batch and answers with its receipt (DEC-047).
    fn recompute(&mut self, snapshot: &Snapshot) -> Result<Computed<Value>, Error> {
        let reading = *self.reading.get_or_init(self.now);
        let at = CommandTime::try_from(reading).map_err(|OutOfRange| Error::Clock)?;
        let batch = self.writer.batch(snapshot.entities())?;
        let outcome = declare::apply(snapshot.entities(), batch, &at)?;

        Ok(Computed {
            write_set: outcome.write_set,
            value: outcome.response.to_json(self.writer.compact()),
        })
    }

    fn prepare_output(&self, value: Self::Value) -> String {
        serialise(&value)
    }
}

/// `declare`: normalize the request, fold it against the snapshot, and report.
pub struct Declare {
    /// The declaration, parsed before any store access.
    pub input: Value,
    /// Whether `previous` is omitted from the receipt (`--compact`).
    pub compact: bool,
    /// The batch's only entropy.
    ids: Generated,
}

impl Writer for Declare {
    const CREATES_STORE: bool = true;

    fn batch(&mut self, entities: &Entities) -> Result<Batch, Reject> {
        declare::normalize(entities, &self.input, &mut self.ids)
    }

    fn compact(&self) -> bool {
        self.compact
    }
}

/// `append`: the declaration the append amounts to, applied and reported as
/// `declare` does (DEC-048).
pub struct Append {
    /// The append, validated before any store access.
    pub append: append::Append,
    /// Whether `previous` is omitted from the receipt (`--compact`).
    pub compact: bool,
}

impl Writer for Append {
    fn batch(&mut self, entities: &Entities) -> Result<Batch, Reject> {
        self.append.declaration(entities)
    }

    fn compact(&self) -> bool {
        self.compact
    }
}

/// `replace`: the declaration the replacements amount to, applied and reported as
/// `declare` does (DEC-050).
pub struct Replace {
    /// The replace, validated before any store access.
    pub replace: replace::Replace,
    /// Whether `previous` is omitted from the receipt (`--compact`).
    pub compact: bool,
}

impl Writer for Replace {
    fn batch(&mut self, entities: &Entities) -> Result<Batch, Reject> {
        self.replace.declaration(entities)
    }

    fn compact(&self) -> bool {
        self.compact
    }
}

/// What one read command adds to [`ReadOnly`]: its answer. It is given the entities
/// alone, so it has no way to write.
trait Reader {
    /// The bytes to print for `entities`, final newline included.
    fn answer(&self, entities: &Entities) -> Result<String, Reject>;
}

/// A reader run against a store that must exist, writing nothing.
struct ReadOnly<R>(R);

impl<R: Reader> Command for ReadOnly<R> {
    type Value = String;

    fn creates_store(&self) -> bool {
        false
    }

    fn recompute(&mut self, snapshot: &Snapshot) -> Result<Computed<String>, Error> {
        Ok(Computed {
            write_set: declare::WriteSet::default(),
            value: self.0.answer(snapshot.entities())?,
        })
    }

    fn prepare_output(&self, value: Self::Value) -> String {
        value
    }
}

/// `query`: the selection pipeline, then the envelope.
pub struct Query {
    /// The specification, parsed before any store access.
    pub spec: Spec,
}

impl Reader for Query {
    fn answer(&self, entities: &Entities) -> Result<String, Reject> {
        let selection = select::select(entities, &self.spec)?;

        Ok(serialise(&select::envelope(&selection)))
    }
}

/// What `render` writes, with the choices that format has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Format {
    /// Headings and bodies, shaped by the display flags.
    Markdown(Options),
    /// One tab-separated line per entity (DEC-049).
    Tsv,
}

/// `render`: the same selection, rendered as text instead of JSON.
pub struct Render {
    /// The specification, parsed before any store access.
    pub spec: Spec,
    /// The format the flags ask for, validated before any store access.
    pub format: Format,
}

impl Reader for Render {
    fn answer(&self, entities: &Entities) -> Result<String, Reject> {
        let selection = select::select(entities, &self.spec)?;

        Ok(match &self.format {
            Format::Markdown(options) => render_markdown::render(&selection, options),
            Format::Tsv => render_tsv::render(&selection),
        })
    }
}

/// `find` and `f`: the same selection, answered as hits.
pub struct Find {
    /// The specification: it holds a `search`, and `find`'s defaults are applied.
    spec: Spec,
}

impl Find {
    /// The one way to a `find`, so that `f` cannot differ from it: refuses a
    /// specification without `search`, and fills in what was not given.
    fn new(mut spec: Spec) -> Result<Self, Reject> {
        if spec.search.is_none() {
            return Err(Reject::MissingSearch);
        }

        spec.limit = spec.limit.or(spec::FIND_LIMIT);
        spec.select
            .get_or_insert_with(|| spec::FIND_SELECT.map(str::to_owned).to_vec());

        Ok(Self { spec })
    }
}

impl Reader for Find {
    fn answer(&self, entities: &Entities) -> Result<String, Reject> {
        let selection = select::select(entities, &self.spec)?;

        Ok(serialise(&select::hits(&selection)))
    }
}

/// `get`: selection with explicit roots, no projection and no cap (DEC-001).
pub struct Get {
    /// The requested ids, in the order given.
    pub ids: Vec<Id>,
}

impl Reader for Get {
    fn answer(&self, entities: &Entities) -> Result<String, Reject> {
        let selection = select::get(entities, &self.ids);

        Ok(serialise(&select::envelope(&selection)))
    }
}

/// `get --field`: one stored value as text, and nothing around it (DEC-049).
pub struct GetField {
    /// The entity.
    pub id: Id,
    /// The field.
    pub field: String,
}

impl Reader for GetField {
    /// Refuses an absent entity or field: bare text has nowhere to report one.
    fn answer(&self, entities: &Entities) -> Result<String, Reject> {
        let entity = require_entity(entities, &self.id)?;
        let value = entity.get(&self.field).ok_or_else(|| Reject::NoSuchField {
            id: self.id.to_string(),
            field: self.field.clone(),
        })?;

        Ok(plain(value) + "\n")
    }
}

/// `census`: what the whole store uses, which nothing on the line narrows (DEC-060).
pub struct Census;

impl Reader for Census {
    fn answer(&self, entities: &Entities) -> Result<String, Reject> {
        Ok(serialise(&census::census(entities)))
    }
}

/// `delete`: one batch covering every removal, and nothing else (EX-5).
pub struct Delete {
    /// The requested ids, deduped in first-occurrence order by `plan_delete`.
    pub ids: Vec<Id>,
}

impl Command for Delete {
    type Value = Value;

    fn creates_store(&self) -> bool {
        false
    }

    fn recompute(&mut self, snapshot: &Snapshot) -> Result<Computed<Value>, Error> {
        let (response, write_set) = declare::plan_delete(snapshot.entities(), &self.ids);

        Ok(Computed {
            write_set,
            value: response.to_json(),
        })
    }

    fn prepare_output(&self, value: Self::Value) -> String {
        serialise(&value)
    }
}

/// The command line, as clap parses it.
#[derive(Debug, Parser)]
#[command(
    name = "receptacle",
    version,
    about = "A permissive notebook for an agent's mutable entity graph"
)]
struct Cli {
    /// Run as if receptacle was started in DIR: its store, and the checkout whose
    /// conventions it reads
    // Not `global`: after the verb, a `q` line's bare tokens are its own (DEC-037).
    #[arg(short = 'C', value_name = "DIR")]
    directory: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Sub>,
}

// The selection line q, r and f share: tokens, q's flags, and `-j` (DEC-043, DEC-044).
#[derive(Debug, clap::Args)]
pub struct SelectionArgs {
    // The positional carries no attribute, on purpose: `trailing_var_arg` and
    // `allow_hyphen_values` swallow every flag after the first token (the second
    // also leaks a literal `--` into the list), `last` hides the tokens behind
    // one `--`, and `value_terminator` stops `--` ending flags. Bare, flags parse
    // on either side of a token and no `--` reaches the list. `--` reaches a
    // hyphen-led id, and nothing else does: without it a `-j…` word is `-j`'s
    // value, on `r` a cluster of `-s`/`-i` optionally ending in `-t<value>` is
    // silently display flags, and only a word led by a letter the verb does not
    // own stays clap's usage error that teaches `--` (DEC-037, SL-011 C6).
    /// The line: see Tokens below. `--` ends flags, so a token may begin with `-`.
    tokens: Vec<String>,
    #[command(flatten)]
    flags: Flags,
    /// One JSON specification in place of the line; `-` reads stdin.
    #[arg(long, short = 'j')]
    json: Option<String>,
}

// The display flags render and r share (DEC-009, IMP-007).
#[derive(Debug, clap::Args)]
pub struct DisplayArgs {
    /// The output format: `markdown` (default), or `tsv` for one line per entity.
    #[arg(long, short = 'f')]
    format: Option<String>,
    #[arg(long, short = 't', help = format!("The field the heading comes from (default `{}`)", render_markdown::DEFAULT_HEADING_FIELD))]
    heading_field: Option<String>,
    #[arg(long, short = 'l', help = format!("The heading's level, 1 to 6 (default {})", render_markdown::DEFAULT_HEADING_LEVEL), allow_hyphen_values = true)]
    heading_level: Option<String>,
    /// Show identity even when the entity has visible content.
    #[arg(long, short = 'i')]
    show_ids: bool,
    /// Show the other selected fields.
    #[arg(long, short = 's')]
    show_fields: bool,
}

/// The 0.1 subcommands.
#[derive(Debug, Subcommand)]
enum Sub {
    /// Record or amend entities from one JSON declaration.
    #[command(after_help = help::guided("declare", help::DECLARE))]
    Declare {
        /// One object or an array of objects; `-` reads stdin.
        json: Option<String>,
        /// Omit `previous` from the reply.
        #[arg(long, short = 'c')]
        compact: bool,
    },
    /// Print new ids to declare entities under; nothing is stored or reserved.
    #[command(after_help = help::guided("mint", help::MINT))]
    Mint {
        #[arg(
            help = format!("How many, from 1 to {MINT_LIMIT}"),
            default_value_t = 1,
            value_parser = clap::value_parser!(u16).range(1..=MINT_LIMIT),
            allow_negative_numbers = true
        )]
        count: u16,
    },
    /// Extend one field of a stored entity, with text or with references.
    #[command(after_help = help::guided("append", help::APPEND))]
    Append {
        /// The entity, which must exist; `--` ends flags, so an id may begin with `-`.
        id: String,
        /// The field to extend; an absent one is created.
        field: String,
        /// The text, joined by one blank line; `-` reads stdin.
        #[arg(conflicts_with = "refs")]
        text: Option<String>,
        /// Add references to these ids instead of text; one already there is kept once.
        #[arg(long, value_name = "ID[,ID]")]
        refs: Option<String>,
        /// Omit `previous` from the reply.
        #[arg(long, short = 'c')]
        compact: bool,
    },
    /// Change part of one text field of a stored entity.
    #[command(after_help = help::guided("replace", help::REPLACE))]
    Replace {
        /// The entity, which must exist; `--` ends flags, so an id may begin with `-`.
        id: String,
        /// The field, which must hold text.
        field: String,
        /// `{"old": TEXT, "new": TEXT}` or an array of them; `-` reads stdin.
        json: Option<String>,
        /// Omit `previous` from the reply.
        #[arg(long, short = 'c')]
        compact: bool,
    },
    /// Fetch entities by id, in the order given.
    #[command(after_help = help::guided("get", help::GET))]
    Get {
        /// The ids to fetch; `--` ends flags, so an id may begin with `-`.
        #[arg(required = true, value_name = "ID")]
        ids: Vec<String>,
        /// Print this field of the one entity named, as text instead of JSON.
        #[arg(long, value_name = "FIELD")]
        field: Option<String>,
    },
    /// Count the store's types, fields, relations and common values.
    #[command(after_help = help::guided("census", help::CENSUS))]
    Census,
    /// Remove entities in one batch; incoming references are left untouched.
    #[command(after_help = help::guided("delete", help::DELETE))]
    Delete {
        /// The ids to remove; `--` ends flags, so an id may begin with `-`.
        #[arg(required = true, value_name = "ID")]
        ids: Vec<String>,
    },
    /// Select entities with one JSON query specification.
    #[command(after_help = help::guided("query", &help::query()))]
    Query {
        /// One specification object; `-` reads stdin.
        json: Option<String>,
    },
    /// Query with a line of words: `field=value` filters, bare words are roots.
    #[command(after_help = help::guided("q", &help::q()))]
    Q {
        #[command(flatten)]
        selection: SelectionArgs,
    },
    /// Search with one JSON query specification: hits, each with a snippet.
    #[command(after_help = help::guided("find", &help::find()))]
    Find {
        /// One specification object with a `search`; `-` reads stdin.
        json: Option<String>,
    },
    /// Search with a line of words: bare words are searched for, `--from` is a root.
    #[command(after_help = help::guided("f", &help::f()))]
    F {
        #[command(flatten)]
        selection: SelectionArgs,
    },
    /// Render a selection as Markdown, or list it one line per entity.
    #[command(after_help = help::guided("render", help::RENDER))]
    Render {
        /// One specification object; `-` reads stdin.
        json: Option<String>,
        #[command(flatten)]
        display: DisplayArgs,
    },
    /// Render a line of words as Markdown: `q`'s line, `render`'s display flags.
    #[command(after_help = help::guided("r", &help::r()))]
    R {
        #[command(flatten)]
        selection: SelectionArgs,
        #[command(flatten)]
        display: DisplayArgs,
    },
    /// Print the quick start, one guide section, or the full guide.
    #[command(after_help = format!("Sections:\n{}", learn::index()))]
    Learn {
        /// A command's name, a section below or its first words, or `all` for the full guide.
        section: Option<String>,
    },
    /// Print the conventions sets: the listing, one set's prose, or its
    /// declaration. A set comes from the project, then the user config home,
    /// then the binary.
    #[command(after_help = help::guided("conventions", help::CONVENTIONS))]
    Conventions {
        /// The set to print; omit it for the listing.
        name: Option<String>,
        /// `text` (default) prints prose, `json` prints one declaration.
        #[arg(long, short = 'f')]
        format: Option<String>,
    },
}

/// Parses and validates one command line: DEC-004's step 1, in full.
pub fn parse(
    arguments: &[OsString],
    stdin_is_terminal: bool,
    stdin: &mut dyn Read,
) -> Result<CommandLine, Error> {
    let program = std::iter::once(OsString::from("receptacle"));

    let cli = match Cli::try_parse_from(program.chain(arguments.iter().cloned())) {
        Ok(cli) => cli,
        Err(error) => {
            return answer(error).map(|invocation| CommandLine {
                directory: None,
                invocation,
            });
        }
    };

    let Some(subcommand) = cli.command else {
        return Err(Reject::MissingCommand.into());
    };

    Ok(CommandLine {
        directory: cli.directory,
        invocation: invocation(subcommand, stdin_is_terminal, stdin)?,
    })
}

/// The subcommand, validated into what it asks for.
fn invocation(
    subcommand: Sub,
    stdin_is_terminal: bool,
    stdin: &mut dyn Read,
) -> Result<Invocation, Error> {
    match subcommand {
        Sub::Learn { section } => Ok(Invocation::Learn(match section {
            Some(name) if name.eq_ignore_ascii_case("all") => learn::GUIDE.to_owned(),
            Some(name) => learn::section(&name)?.to_owned(),
            None => learn::start(),
        })),
        Sub::Conventions { name, format } => Ok(Invocation::Conventions(conventions::resolve(
            name.as_deref(),
            format.as_deref(),
        )?)),
        Sub::Declare { json, compact } => {
            let input = operand(json.as_deref(), stdin_is_terminal, stdin)?;

            Ok(Invocation::Request(Request::Declare(Declare {
                input,
                compact,
                ids: Generated,
            })))
        }
        Sub::Mint { count } => Ok(Invocation::Mint(count)),
        Sub::Append {
            id,
            field,
            text,
            refs,
            compact,
        } => {
            let id = Id::parse(id)?;
            let addition = match refs {
                Some(raw) => Addition::References(
                    dsl::flag_ids("--refs", &raw)?
                        .into_iter()
                        .map(Id::new)
                        .collect(),
                ),
                None => Addition::Text(text_operand(text.as_deref(), stdin_is_terminal, stdin)?),
            };

            Ok(Invocation::Request(Request::Append(Append {
                append: append::Append::new(id, field, addition)?,
                compact,
            })))
        }
        Sub::Replace {
            id,
            field,
            json,
            compact,
        } => {
            let id = Id::parse(id)?;
            let input = operand(json.as_deref(), stdin_is_terminal, stdin)?;

            Ok(Invocation::Request(Request::Replace(Replace {
                replace: replace::Replace::new(id, field, input)?,
                compact,
            })))
        }
        Sub::Query { json } => {
            let input = operand(json.as_deref(), stdin_is_terminal, stdin)?;

            Ok(Invocation::Request(Request::Query(Query {
                spec: spec::parse(&input)?,
            })))
        }
        Sub::Q { selection } => Ok(Invocation::Request(Request::Query(Query {
            spec: selection.specification(BareWord::Root, stdin_is_terminal, stdin)?,
        }))),
        Sub::Find { json } => {
            let input = operand(json.as_deref(), stdin_is_terminal, stdin)?;

            Ok(Invocation::Request(Request::Find(Find::new(spec::parse(
                &input,
            )?)?)))
        }
        Sub::F { selection } => Ok(Invocation::Request(Request::Find(Find::new(
            selection.specification(BareWord::Search, stdin_is_terminal, stdin)?,
        )?))),
        Sub::Render { json, display } => {
            // The flags are validated before the operand is read, so a refusal
            // never waits on stdin (DEC-008).
            let format = display.format()?;

            let input = operand(json.as_deref(), stdin_is_terminal, stdin)?;

            Ok(Invocation::Request(Request::Render(Render {
                spec: spec::parse(&input)?,
                format,
            })))
        }
        Sub::R { selection, display } => {
            // As `render`: the display flags first, so a refusal never waits on
            // stdin (DEC-008); then the line, before any store (DEC-004).
            let format = display.format()?;

            Ok(Invocation::Request(Request::Render(Render {
                spec: selection.specification(BareWord::Root, stdin_is_terminal, stdin)?,
                format,
            })))
        }
        Sub::Get { ids, field: None } => {
            Ok(Invocation::Request(Request::Get(Get { ids: ids_of(ids)? })))
        }
        Sub::Get {
            ids,
            field: Some(field),
        } => {
            let [id] = <[Id; 1]>::try_from(ids_of(ids)?).map_err(|_| Reject::FieldOfSeveral)?;

            Ok(Invocation::Request(Request::GetField(GetField {
                id,
                field,
            })))
        }
        Sub::Census => Ok(Invocation::Request(Request::Census(Census))),
        Sub::Delete { ids } => Ok(Invocation::Request(Request::Delete(Delete {
            ids: ids_of(ids)?,
        }))),
    }
}

impl SelectionArgs {
    /// The line compiled and parsed, or `-j`'s specification: the short form's
    /// contribution to step 1, on `q`, `r` and `f` alike. `-j` is the whole
    /// specification, so anything beside it is refused before an operand is read
    /// (DEC-044).
    fn specification(
        self,
        bare: BareWord,
        stdin_is_terminal: bool,
        stdin: &mut dyn Read,
    ) -> Result<Spec, Error> {
        let value = match self.json {
            Some(_) if !self.tokens.is_empty() || self.flags != Flags::default() => {
                return Err(Reject::JsonBesideSelection.into());
            }
            Some(json) => operand(Some(&json), stdin_is_terminal, stdin)?,
            None => dsl::compile(&Line {
                tokens: &self.tokens,
                bare,
                flags: self.flags,
            })?,
        };

        Ok(spec::parse(&value)?)
    }
}

impl DisplayArgs {
    /// The format asked for, every flag validated before any operand is read.
    fn format(self) -> Result<Format, Reject> {
        match self.format.as_deref() {
            None | Some("markdown") => self.options().map(Format::Markdown),
            Some("tsv") => match self.markdown_only_flag() {
                Some(flag) => Err(Reject::MarkdownOnlyFlag { flag }),
                None => Ok(Format::Tsv),
            },
            Some("mermaid") => Err(Reject::FutureFormat {
                format: "mermaid".to_owned(),
            }),
            Some(other) => Err(Reject::UnknownFormat {
                format: other.to_owned(),
            }),
        }
    }

    /// The first flag given that only Markdown reads.
    fn markdown_only_flag(&self) -> Option<&'static str> {
        [
            (self.heading_field.is_some(), "--heading-field"),
            (self.heading_level.is_some(), "--heading-level"),
            (self.show_ids, "--show-ids"),
            (self.show_fields, "--show-fields"),
        ]
        .into_iter()
        .find_map(|(given, flag)| given.then_some(flag))
    }

    /// The Markdown options.
    fn options(self) -> Result<Options, Reject> {
        let defaults = Options::default();

        Ok(Options {
            heading_field: self.heading_field.unwrap_or(defaults.heading_field),
            heading_level: match self.heading_level.as_deref() {
                Some(found) => heading_level_of(found)?,
                None => defaults.heading_level,
            },
            show_fields: self.show_fields,
            show_ids: self.show_ids,
        })
    }
}

/// The usage text `--help` prints, for the one diagnostic that needs it.
pub fn usage() -> String {
    Cli::command().render_help().to_string()
}

/// Clap's answer to a command line it would not parse.
///
/// `--help` and `--version` are answers, not failures: they are the two cases
/// that need no store and exit 0.
fn answer(error: clap::Error) -> Result<Invocation, Error> {
    match error.kind() {
        ErrorKind::DisplayHelp => Ok(Invocation::Help(error.render().to_string())),
        ErrorKind::DisplayVersion => Ok(Invocation::Version(error.render().to_string())),
        ErrorKind::InvalidSubcommand => match named_subcommand(&error) {
            // clap reads every word after `help` as a command's name.
            flag if flag == "--help" || flag == "-h" => Ok(Invocation::Help(usage())),
            unknown => Err(Reject::UnknownCommand(unknown).into()),
        },
        _ => Err(Reject::InvalidUsage {
            message: error.render().to_string(),
        }
        .into()),
    }
}

/// The subcommand clap did not recognise, for the rejection's message.
fn named_subcommand(error: &clap::Error) -> String {
    error
        .context()
        .find_map(|(kind, value)| match (kind, value) {
            (ContextKind::InvalidSubcommand, ContextValue::String(name)) => Some(name.clone()),
            _ => None,
        })
        .unwrap_or_else(|| error.render().to_string())
}

/// One command's JSON input: the operand, or stdin, or the usage refusal.
fn operand(
    value: Option<&str>,
    stdin_is_terminal: bool,
    stdin: &mut dyn Read,
) -> Result<Value, Error> {
    Ok(input::parse(&text_operand(
        value,
        stdin_is_terminal,
        stdin,
    )?)?)
}

/// One command's input as text: the operand, or stdin, or the usage refusal.
fn text_operand(
    value: Option<&str>,
    stdin_is_terminal: bool,
    stdin: &mut dyn Read,
) -> Result<String, Error> {
    match input::decide(value, stdin_is_terminal) {
        Action::Operand(text) => Ok(text.to_owned()),
        Action::Stdin => input::read_stdin(stdin),
        Action::Refuse => Err(Reject::MissingInput.into()),
    }
}

/// `--heading-level`: 1 to 6, and the range check is the shell's own.
fn heading_level_of(found: &str) -> Result<u8, Reject> {
    match found.parse::<u8>() {
        Ok(level @ 1..=6) => Ok(level),
        _ => Err(Reject::InvalidHeadingLevel {
            found: found.to_owned(),
        }),
    }
}

/// Ids stay in the order and the multiplicity they were given: deduplication is
/// the core's, and first-occurrence order is part of the delete contract.
fn ids_of(ids: Vec<String>) -> Result<Vec<Id>, Reject> {
    ids.into_iter().map(Id::parse).collect()
}

/// The canonical stdout bytes of a response: one compact line, ending in exactly
/// one newline, which the shell writes verbatim.
fn serialise(value: &Value) -> String {
    crate::entity::serialise(value, Form::Stdout)
}

/// The length of a generated id: short enough to read and to say aloud, wide enough
/// that a collision stays a curiosity with the symbols in [`HYPHEN_FREE`]
/// (63^8 ≈ 2.5 × 10^14). Tests, fixtures and examples are the only callers that see
/// this; ids are opaque and nothing validates a declared one against it.
const ID_LENGTH: usize = 8;

/// The most ids one `mint` prints: far more than one declaration links, and few
/// enough that a mistyped count is refused rather than run (DEC-061).
const MINT_LIMIT: i64 = 1000;

/// `mint`: `count` different ids, checked against no store (DEC-061).
pub fn mint(count: u16) -> String {
    let mut drawn = Occupied::new();
    let ids: Vec<String> = (0..count)
        .map(|_| drawn.generate(&mut Generated).to_string())
        .collect();

    serialise(&json!({ "generated": ids }))
}

/// The shell's only entropy: a NanoID candidate for `mint`, or for a declaration
/// that omits an id, drawn at [`ID_LENGTH`] from [`HYPHEN_FREE`]. The core draws
/// until the candidate is unoccupied, within [`crate::id::MAX_CANDIDATES`]
/// (DEC-001 rule 3).
struct Generated;

impl IdSource for Generated {
    fn candidate(&mut self) -> String {
        nanoid::nanoid!(ID_LENGTH, &HYPHEN_FREE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_of(arguments: &[&str]) -> Result<Invocation, Error> {
        let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
        let mut stdin: &[u8] = b"";

        parse(&arguments, false, &mut stdin).map(|line| line.invocation)
    }

    fn parse_with(arguments: &[&str], piped: &str, terminal: bool) -> Result<Invocation, Error> {
        let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
        let mut stdin: &[u8] = piped.as_bytes();

        parse(&arguments, terminal, &mut stdin).map(|line| line.invocation)
    }

    fn request(invocation: Invocation) -> Request {
        match invocation {
            Invocation::Request(request) => request,
            _ => panic!("the fixture asks for a request"),
        }
    }

    fn rejection(invocation: Result<Invocation, Error>) -> Reject {
        match invocation {
            Err(Error::Reject(reject)) => reject,
            Err(other) => panic!("a store failure, not a rejection: {other}"),
            Ok(_) => panic!("the fixture is refused"),
        }
    }

    #[test]
    fn a_declaration_operand_is_parsed_before_the_store_is_touched() {
        let Request::Declare(command) =
            request(parse_of(&["declare", "{\"rec_id\":\"a\"}"]).expect("a valid declaration"))
        else {
            panic!("declare is a declaration");
        };

        assert_eq!(command.input, json!({"rec_id": "a"}));
        assert!(!command.compact);
    }

    #[test]
    fn compact_is_a_flag_on_declare() {
        let Request::Declare(command) =
            request(parse_of(&["declare", "{}", "--compact"]).expect("a valid declaration"))
        else {
            panic!("declare is a declaration");
        };

        assert!(command.compact);
    }

    #[test]
    fn declare_reads_stdin_when_the_operand_is_a_dash() {
        let Request::Declare(command) =
            request(parse_with(&["declare", "-"], "{\"rec_id\":\"a\"}", true).expect("stdin"))
        else {
            panic!("declare is a declaration");
        };

        assert_eq!(command.input, json!({"rec_id": "a"}));
    }

    #[test]
    fn declare_reads_stdin_when_the_operand_is_absent_and_stdin_is_a_pipe() {
        let Request::Declare(command) =
            request(parse_with(&["declare"], "{\"rec_id\":\"a\"}", false).expect("stdin"))
        else {
            panic!("declare is a declaration");
        };

        assert_eq!(command.input, json!({"rec_id": "a"}));
    }

    #[test]
    fn a_missing_operand_on_a_terminal_is_refused() {
        assert_eq!(
            rejection(parse_with(&["declare"], "{\"rec_id\":\"a\"}", true)),
            Reject::MissingInput
        );
    }

    #[test]
    fn r_with_no_words_on_a_terminal_is_the_empty_specification() {
        // EX-5 (VT-5): the one place the two verbs part on the empty line. A bare
        // `render` on a terminal has nothing to render and is refused; `r` with no
        // words is the empty specification, because a line of no words denotes
        // `{}` and there is nothing to decide from stdin.
        assert_eq!(
            rejection(parse_with(&["render"], "{\"from\":\"a\"}", true)),
            Reject::MissingInput
        );

        assert_eq!(
            shape(parse_with(&["r"], "{\"from\":\"a\"}", true)),
            shape(parse_of(&["render", "{}"])),
            "r with no words is `{{}}`, and it never reads the piped specification"
        );
    }

    #[test]
    fn help_is_answered_as_text_that_advertises_the_grammar() {
        let Invocation::Help(text) = parse_of(&["--help"]).expect("help") else {
            panic!("help is help");
        };

        // A doc comment on a flattened `clap::Args` struct can replace the
        // `about` line; this pins it whole.
        assert_eq!(
            text.lines().next(),
            Some("A permissive notebook for an agent's mutable entity graph"),
            "{text}"
        );

        for named in [
            "declare",
            "mint",
            "append",
            "get",
            "census",
            "delete",
            "query",
            "render",
            "learn",
            "conventions",
        ] {
            assert!(text.contains(named), "{text}");
        }

        // EX-6: the verb list names `r`, on a line of its own. `text.contains("r")`
        // would be satisfied by almost every word in the help, so the assertion is
        // that some line *starts* with it. `f` and `find` are held to the same.
        for verb in ["r", "find", "f"] {
            assert!(
                text.lines()
                    .any(|line| line.split_whitespace().next() == Some(verb)),
                "the verb list names {verb} on a line of its own: {text}"
            );
        }
    }

    /// The specification a `find` or `f` line selects with, defaults applied.
    fn find_spec(invocation: Result<Invocation, Error>) -> Spec {
        let Request::Find(command) = request(invocation.expect("the line is valid")) else {
            panic!("the fixture is a search");
        };

        command.spec
    }

    #[test]
    fn f_with_json_is_find() {
        let specification = r#"{"search":"a","from":"r","limit":3}"#;
        let found = find_spec(parse_of(&["find", specification]));

        assert_eq!(find_spec(parse_of(&["f", "-j", specification])), found);
        assert_eq!(
            find_spec(parse_of(&["f", "a", "--from", "r", "--limit", "3"])),
            found
        );
        assert_eq!(
            find_spec(parse_with(&["f", "-j", "-"], specification, true)),
            found
        );
    }

    #[test]
    fn find_reads_stdin_as_query_does() {
        let piped = r#"{"search":"a"}"#;
        let operand = find_spec(parse_of(&["find", piped]));

        assert_eq!(find_spec(parse_with(&["find", "-"], piped, true)), operand);
        assert_eq!(find_spec(parse_with(&["find"], piped, false)), operand);
        assert_eq!(
            rejection(parse_with(&["find"], piped, true)),
            Reject::MissingInput
        );
    }

    #[test]
    fn an_unexpected_flag_is_a_usage_rejection_carrying_the_diagnostic() {
        let Reject::InvalidUsage { message } = rejection(parse_of(&["declare", "{}", "--nope"]))
        else {
            panic!("clap's own diagnostic is the rejection");
        };

        assert!(message.contains("--nope"), "{message}");
    }

    #[test]
    fn get_and_delete_require_at_least_one_id() {
        for command in ["get", "delete"] {
            assert!(
                matches!(rejection(parse_of(&[command])), Reject::InvalidUsage { .. }),
                "{command}"
            );
        }
    }

    #[test]
    fn a_second_json_operand_is_a_usage_rejection() {
        for command in ["declare", "query", "render"] {
            assert!(
                matches!(
                    rejection(parse_of(&[command, "{}", "{}"])),
                    Reject::InvalidUsage { .. }
                ),
                "{command} takes exactly one operand"
            );
        }
    }

    #[test]
    fn get_keeps_the_order_and_the_repeats_it_is_given() {
        let Request::Get(command) = request(parse_of(&["get", "b", "a", "b"]).expect("two ids"))
        else {
            panic!("get is a retrieval");
        };

        assert_eq!(
            command.ids.iter().map(Id::as_str).collect::<Vec<_>>(),
            ["b", "a", "b"]
        );
    }

    #[test]
    fn a_query_specification_is_parsed_before_the_store_is_touched() {
        let Request::Query(command) =
            request(parse_of(&["query", "{\"limit\":5}"]).expect("a valid specification"))
        else {
            panic!("query is a selection");
        };

        let other = spec::parse(&json!({"limit": 5})).expect("the fixture is valid");
        assert_eq!(command.spec, other);
    }

    #[test]
    fn a_query_specification_that_is_not_an_object_is_rejected_in_step_one() {
        assert_eq!(
            rejection(parse_of(&["query", "[]"])),
            Reject::NotASpecification
        );
    }

    /// The specification one line compiles to, so a `q` line can be compared with
    /// the JSON spelling of the same request (EX-6).
    fn line_spec(arguments: &[&str]) -> Spec {
        let Request::Query(command) = request(parse_of(arguments).expect("the line is valid"))
        else {
            panic!("the fixture is a selection");
        };

        command.spec
    }

    #[test]
    fn q_flags_interleave_with_its_tokens() {
        // DEC-037: flags parse on either side of a token, and the bare positional
        // keeps the order the caller typed.
        assert_eq!(
            line_spec(&["q", "a", "--follow", "x", "b"]),
            line_spec(&["query", r#"{"from":["a","b"],"follow":["x"]}"#]),
            "a flag between two roots keeps both, in order"
        );
    }

    #[test]
    fn a_double_dash_delivers_a_hyphen_leading_root_to_q() {
        // DEC-037: `--` ends flags, so an id the grammar cannot carry bare reaches
        // `q` as a root.
        assert_eq!(
            line_spec(&["q", "--", "-weird"]),
            line_spec(&["query", r#"{"from":["-weird"]}"#])
        );
    }

    #[test]
    fn a_double_dash_ends_qs_flags() {
        // DEC-037: after `--` nothing is a flag, so `--follow` is a root here.
        assert_eq!(
            line_spec(&["q", "a", "--", "--follow"]),
            line_spec(&["query", r#"{"from":["a","--follow"]}"#])
        );
    }

    #[test]
    fn a_double_dash_reaches_a_j_led_root() {
        // `-j` narrows DEC-037's `-weird-id` error to `-j`-led words, so `--`
        // remains the rescue and keeps its own row.
        assert_eq!(
            line_spec(&["q", "--", "-junk"]),
            line_spec(&["query", r#"{"from":["-junk"]}"#])
        );
    }

    #[test]
    fn render_collects_its_flags_into_the_renderer_options() {
        let Request::Render(command) = request(
            parse_of(&[
                "render",
                "{}",
                "--format",
                "markdown",
                "--heading-field",
                "name",
                "--heading-level",
                "3",
                "--show-ids",
                "--show-fields",
            ])
            .expect("the flags are valid"),
        ) else {
            panic!("render is a rendering");
        };

        assert_eq!(
            command.format,
            Format::Markdown(Options {
                heading_field: "name".to_owned(),
                heading_level: 3,
                show_fields: true,
                show_ids: true,
            })
        );
    }

    #[test]
    fn render_defaults_to_title_level_two_and_no_optional_fields() {
        let Request::Render(command) =
            request(parse_of(&["render", "{}"]).expect("a valid rendering"))
        else {
            panic!("render is a rendering");
        };

        assert_eq!(command.format, Format::Markdown(Options::default()));
    }

    #[test]
    fn markdown_is_the_default_and_the_only_accepted_format() {
        for arguments in [
            vec!["render", "{}"],
            vec!["render", "{}", "--format", "markdown"],
        ] {
            assert!(parse_of(&arguments).is_ok(), "{arguments:?}");
        }
    }

    #[test]
    fn an_unknown_format_is_refused_as_unknown() {
        assert_eq!(
            rejection(parse_of(&["render", "{}", "--format", "dot"])),
            Reject::UnknownFormat {
                format: "dot".to_owned()
            }
        );
    }

    #[test]
    fn a_format_refusal_happens_before_the_operand_is_read() {
        // On a terminal with no operand the operand step would be a usage
        // refusal, and `{` alone would be a parse failure: the flag is checked
        // first, so a refusal never waits on stdin.
        assert_eq!(
            rejection(parse_with(&["render", "--format", "mermaid"], "{", true)),
            Reject::FutureFormat {
                format: "mermaid".to_owned()
            }
        );
    }

    #[test]
    fn a_query_envelope_is_one_compact_line_with_exactly_one_trailing_newline() {
        let rendered = serialise(&json!({"objects": [], "missing": [], "truncated": false}));

        assert!(rendered.ends_with('\n'), "{rendered:?}");
        assert!(!rendered.ends_with("\n\n"), "{rendered:?}");
        assert_eq!(rendered.matches('\n').count(), 1, "{rendered:?}");
    }

    /// The shape of a generated id is a human-surface fact, so it is pinned by
    /// drawing real candidates rather than by reading the constants back.
    #[test]
    fn a_generated_candidate_is_short_and_never_begins_with_a_hyphen() {
        let mut source = Generated;

        for _ in 0..200 {
            let candidate = IdSource::candidate(&mut source);

            assert_eq!(candidate.chars().count(), ID_LENGTH, "{candidate}");
            assert!(
                candidate
                    .chars()
                    .all(|symbol| HYPHEN_FREE.contains(&symbol)),
                "{candidate} is drawn outside the symbol set"
            );
            assert!(
                !candidate.starts_with('-'),
                "{candidate} would need `--` to reach at the shell"
            );
        }
    }

    /// The renderer options one `render` argument line produces.
    fn render_options(arguments: &[&str]) -> Options {
        let Request::Render(command) = request(parse_of(arguments).expect("the flags are valid"))
        else {
            panic!("render is a rendering");
        };

        let Format::Markdown(options) = command.format else {
            panic!("the line asks for Markdown");
        };

        options
    }

    #[test]
    fn every_short_flag_reaches_exactly_the_state_its_long_form_reaches() {
        // IMP-007: a short flag is a second spelling and nothing else, so the
        // assertion is equivalence of the whole rendered request — not "the
        // short form parses". A letter that reached a different field, or dropped
        // a value, is invisible to a bare `is_ok`.
        let pairs: [(&[&str], &[&str]); 12] = [
            (
                &["render", "{}", "-f", "markdown"],
                &["render", "{}", "--format", "markdown"],
            ),
            (&["render", "{}", "-i"], &["render", "{}", "--show-ids"]),
            (&["render", "{}", "-s"], &["render", "{}", "--show-fields"]),
            (
                &["render", "{}", "-t", "type"],
                &["render", "{}", "--heading-field", "type"],
            ),
            (
                &["render", "{}", "-l", "3"],
                &["render", "{}", "--heading-level", "3"],
            ),
            // The invocation IMP-007 quotes, in full, because the letters have to
            // read as one line rather than one flag at a time.
            (
                &[
                    "render", "{}", "-i", "-s", "-t", "type", "-l", "3", "-f", "markdown",
                ],
                &[
                    "render",
                    "{}",
                    "--show-ids",
                    "--show-fields",
                    "--heading-field",
                    "type",
                    "--heading-level",
                    "3",
                    "--format",
                    "markdown",
                ],
            ),
            // The other two long-only flags in the CLI, for the same reason.
            (&["declare", "{}", "-c"], &["declare", "{}", "--compact"]),
            // r's five display pairs, on `-j`'s specification rather than on `{}`
            // as a token: a token beginning with `{` is r's JsonOperand refusal,
            // and a pair that reddened for *that* would prove nothing about the
            // letters. The specification is `{}`, so no store is needed.
            (
                &["r", "-j", "{}", "-f", "markdown"],
                &["r", "-j", "{}", "--format", "markdown"],
            ),
            (&["r", "-j", "{}", "-i"], &["r", "-j", "{}", "--show-ids"]),
            (
                &["r", "-j", "{}", "-s"],
                &["r", "-j", "{}", "--show-fields"],
            ),
            (
                &["r", "-j", "{}", "-t", "type"],
                &["r", "-j", "{}", "--heading-field", "type"],
            ),
            (
                &["r", "-j", "{}", "-l", "3"],
                &["r", "-j", "{}", "--heading-level", "3"],
            ),
        ];

        for (short, long) in pairs {
            assert_eq!(
                render_or_request(short),
                render_or_request(long),
                "{short:?} and {long:?} are the same request"
            );
        }

        assert_eq!(
            render_options(&["render", "{}", "-i", "-s"]),
            Options {
                show_ids: true,
                show_fields: true,
                ..Options::default()
            }
        );
    }

    /// A short/long pair may spell either a rendering or a declaration, so the
    /// comparison is over the parts that differ between them.
    fn render_or_request(arguments: &[&str]) -> (String, String) {
        shape(parse_of(arguments))
    }

    /// What one parse denotes, whole enough to tell two requests apart: the verb
    /// and the state its flags reached, so words and a piped line can be compared.
    fn shape(invocation: Result<Invocation, Error>) -> (String, String) {
        match request(invocation.expect("the flags are valid")) {
            Request::Render(command) => (
                "render".to_owned(),
                format!("{:?}|{:?}", command.spec, command.format),
            ),
            Request::Declare(command) => (
                "declare".to_owned(),
                format!("{:?}|{}", command.input, command.compact),
            ),
            _ => panic!("the fixture asks for a render or a declare"),
        }
    }

    #[test]
    fn a_short_flag_cannot_be_smuggled_past_the_end_of_flags() {
        // DEC-008: `--` terminates flag parsing, so an opaque id that begins with
        // a hyphen stays reachable. Short flags must not weaken that — the id is
        // read as an id, not as a flag and a leftover.
        let Request::Get(command) = request(parse_of(&["get", "--", "-i", "-s"]).expect("two ids"))
        else {
            panic!("get is a fetch");
        };

        assert_eq!(command.ids, vec![Id::new("-i"), Id::new("-s")]);
    }

    #[test]
    fn conventions_takes_the_same_format_letter_as_render() {
        // One letter means one thing across the CLI: `-f` is `--format` wherever
        // a format is a flag.
        assert!(parse_of(&["conventions", "hygiene", "-f", "json"]).is_ok());
        assert_eq!(
            rejection(parse_of(&["conventions", "hygiene", "-f", "bogus"])),
            rejection(parse_of(&["conventions", "hygiene", "--format", "bogus"]))
        );
    }

    /// ISS-012: a walk with no root looks as if it narrows the answer, and does not.
    #[test]
    fn each_direction_flag_says_where_a_walk_without_a_root_starts() {
        let cli = Cli::command();

        for verb in ["q", "r", "f"] {
            let command = cli.find_subcommand(verb).expect("a short-form verb");
            for flag in ["follow", "backlinks"] {
                let help = command
                    .get_arguments()
                    .find(|argument| argument.get_long() == Some(flag))
                    .and_then(clap::Arg::get_help)
                    .expect("a line of help")
                    .to_string();
                assert!(
                    help.contains(
                        "without a root, every entity is one and the result is not narrowed"
                    ),
                    "{verb} --{flag}: {help}"
                );
            }
        }
    }

    /// A command's `--help`, whole.
    fn help_of(command: &str) -> String {
        let Invocation::Help(text) = parse_of(&[command, "--help"]).expect("help") else {
            panic!("help is help");
        };
        text
    }

    /// IMP-034. `learn` lists the sections instead of naming one.
    #[test]
    fn each_commands_help_names_its_guide_section() {
        for command in Cli::command()
            .get_subcommands()
            .map(clap::Command::get_name)
        {
            if command != "learn" {
                let text = help_of(command);
                let pointer = format!("\nGuide: receptacle learn {command}\n");
                assert!(text.ends_with(&pointer), "{text}");
            }
        }
    }

    #[test]
    fn query_help_lists_every_specification_key() {
        let text = help_of("query");
        let (_, keys) = text
            .split_once("\nKeys, all optional:\n")
            .expect("the keys");
        let listed: Vec<&str> = keys
            .lines()
            .take_while(|line| !line.is_empty())
            .filter(|line| !line.starts_with("   "))
            .filter_map(|line| line.split_whitespace().next())
            .collect();

        assert_eq!(listed, spec::KEYS);
    }

    #[test]
    fn the_guide_lists_every_command_with_a_section_and_every_short_form_flag() {
        let commands = learn::section("commands").expect("a section");
        let short_form = learn::section("short form").expect("a section");
        let cli = Cli::command();

        for command in cli.get_subcommands() {
            let listed = format!("\n  receptacle {}", command.get_name());
            assert!(commands.contains(&listed), "{listed}");

            let name = command.get_name();
            let section = learn::section(name).unwrap_or_else(|_| panic!("learn {name}"));
            assert!(
                section
                    .split(|c: char| !c.is_ascii_alphabetic())
                    .any(|word| word == name),
                "the section learn {name} selects does not mention it"
            );
        }

        let q = cli.find_subcommand("q").expect("the short form");
        for flag in q.get_arguments().filter_map(clap::Arg::get_long) {
            let listed = |section: &str| {
                section
                    .split(|c: char| c != '-' && !c.is_ascii_lowercase())
                    .any(|word| word == format!("--{flag}"))
            };
            assert!(listed(commands) || listed(short_form), "--{flag}");
        }
    }
}
